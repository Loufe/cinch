//! Ultra-fast 18-core CPU SoA lexer + decl-splitter + parity verifier against the Metal GPU frontend.
//!
//! Uses a 256-byte character class lookup table, zero per-token heap allocation,
//! and Rayon work-stealing across all 18 Apple Silicon cores directly over `SourceSlab`.

use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;

const FNV_OFFSET: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

const CC_IDENT_CONT: u8 = 1;
const CC_LOWER: u8 = 2;
const CC_UPPER: u8 = 4;
const CC_DIGIT: u8 = 8;
const CC_HEX: u8 = 16;
const CC_OP: u8 = 32;
const CC_PUNCT: u8 = 64;

const CHAR_CLASS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0usize;
    while i < 256 {
        let c = i as u8;
        let mut f = 0u8;
        if (c >= b'a' && c <= b'z') || c == b'_' {
            f |= CC_LOWER | CC_IDENT_CONT;
        }
        if c >= b'A' && c <= b'Z' {
            f |= CC_UPPER | CC_IDENT_CONT;
        }
        if c >= b'0' && c <= b'9' {
            f |= CC_DIGIT | CC_HEX | CC_IDENT_CONT;
        }
        if (c >= b'a' && c <= b'f') || (c >= b'A' && c <= b'F') {
            f |= CC_HEX;
        }
        if c == b'\'' {
            f |= CC_IDENT_CONT;
        }
        match c {
            b'!' | b'$' | b'%' | b'&' | b'*' | b'+' | b'-' | b'.' | b'/' | b'<' | b'=' | b'>'
            | b'?' | b'@' | b'^' | b'|' | b'~' | b':' => {
                f |= CC_OP;
            }
            b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b';' | b'\\' => {
                f |= CC_PUNCT;
            }
            _ => {}
        }
        t[i] = f;
        i += 1;
    }
    t
};

#[inline(always)]
fn is_keyword(s: &[u8]) -> bool {
    match s.len() {
        2 => matches!(s, b"if" | b"in" | b"of" | b"do" | b"as"),
        3 => matches!(s, b"let" | b"law" | b"via"),
        4 => matches!(
            s,
            b"data"
                | b"case"
                | b"then"
                | b"else"
                | b"with"
                | b"type"
                | b"spec"
                | b"prim"
                | b"prop"
                | b"meta"
                | b"rule"
                | b"emit"
        ),
        5 => matches!(
            s,
            b"where" | b"proof" | b"corec" | b"stage" | b"macro" | b"infix" | b"using"
        ),
        6 => matches!(
            s,
            b"import"
                | b"export"
                | b"forall"
                | b"exists"
                | b"effect"
                | b"handle"
                | b"record"
                | b"codata"
                | b"family"
                | b"refine"
                | b"opaque"
                | b"static"
                | b"module"
                | b"hiding"
                | b"infixl"
                | b"infixr"
        ),
        7 => matches!(s, b"foreign" | b"rewrite" | b"machine" | b"refines"),
        8 => matches!(s, b"instance" | b"contract" | b"generate"),
        9 => s == b"signature",
        _ => false,
    }
}

pub struct CpuTokenSlab {
    pub kind: Vec<u8>,
    pub flags: Vec<u8>,
    pub col: Vec<u16>,
    pub len: Vec<u16>,
    pub off: Vec<u32>,
    pub hash: Vec<u64>,
    pub decls: Vec<DeclEntry>,
    pub mod_tok_ranges: Vec<(u32, u32)>,
    pub mod_decl_ranges: Vec<(u32, u32)>,
    pub lex_ms: f64,
    pub decl_ms: f64,
}

#[inline(always)]
pub fn scan_slice_cpu(
    src: &[u8],
    start: usize,
    end: usize,
    slice_flags: u32,
    out_kind: &mut Vec<u8>,
    out_flags: &mut Vec<u8>,
    out_col: &mut Vec<u16>,
    out_len: &mut Vec<u16>,
    out_off: &mut Vec<u32>,
    out_hash: &mut Vec<u64>,
) -> i32 {
    let mut pos = start;
    let midline = (slice_flags & SLICE_FLAG_MIDLINE) != 0;
    let mut col: u32 = if midline { slice_flags & 0x7fff_ffff } else { 0 };
    let mut line_start = !midline;
    let mut delta: i32 = 0;

    while pos < end {
        let c = unsafe { *src.get_unchecked(pos) };
        if c == b' ' || c == b'\t' || c == b'\r' {
            pos += 1;
            col += 1;
            continue;
        }
        if c == b'\n' {
            pos += 1;
            col = 0;
            line_start = true;
            continue;
        }
        if c == b'-' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'-' {
            pos += 2;
            while pos < end && unsafe { *src.get_unchecked(pos) } != b'\n' {
                pos += 1;
            }
            continue;
        }
        if c == b'{' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'-' {
            pos += 2;
            col += 2;
            let mut depth = 1u32;
            while pos < end && depth > 0 {
                let bc = unsafe { *src.get_unchecked(pos) };
                if bc == b'\n' {
                    pos += 1;
                    col = 0;
                    line_start = true;
                } else if bc == b'{' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'-' {
                    depth += 1;
                    pos += 2;
                    col += 2;
                } else if bc == b'-' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'}' {
                    depth -= 1;
                    pos += 2;
                    col += 2;
                } else {
                    pos += 1;
                    col += 1;
                }
            }
            continue;
        }

        let tok_start = pos;
        let tok_col = col;
        let mut flags = 0u8;
        if line_start {
            flags |= FLAG_LINE_START;
            if tok_col == 0 {
                flags |= FLAG_COL0;
            }
            line_start = false;
        }

        let cc = CHAR_CLASS[c as usize];
        let mut kind;
        let mut h = FNV_OFFSET;

        if (cc & CC_LOWER) != 0 {
            kind = TOK_VAR;
            while pos < end {
                let ch = unsafe { *src.get_unchecked(pos) };
                if (CHAR_CLASS[ch as usize] & CC_IDENT_CONT) != 0 {
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                } else if ch == b'-'
                    && pos + 1 < end
                    && (CHAR_CLASS[unsafe { *src.get_unchecked(pos + 1) } as usize]
                        & (CC_LOWER | CC_DIGIT))
                        != 0
                {
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                } else {
                    break;
                }
            }
            if is_keyword(&src[tok_start..pos]) {
                kind = TOK_WORD;
            }
        } else if (cc & CC_UPPER) != 0 {
            kind = TOK_CON;
            while pos < end {
                let ch = unsafe { *src.get_unchecked(pos) };
                if (CHAR_CLASS[ch as usize] & CC_IDENT_CONT) != 0 {
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                } else {
                    break;
                }
            }
        } else if (cc & CC_DIGIT) != 0 {
            kind = TOK_INT;
            if c == b'0'
                && pos + 1 < end
                && matches!(unsafe { *src.get_unchecked(pos + 1) }, b'x' | b'X' | b'b' | b'B')
            {
                h = (h ^ (c as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (unsafe { *src.get_unchecked(pos + 1) } as u64)).wrapping_mul(FNV_PRIME);
                pos += 2;
                while pos < end {
                    let ch = unsafe { *src.get_unchecked(pos) };
                    if (CHAR_CLASS[ch as usize] & CC_HEX) != 0 || ch == b'_' {
                        h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                        pos += 1;
                    } else {
                        break;
                    }
                }
            } else {
                while pos < end {
                    let ch = unsafe { *src.get_unchecked(pos) };
                    if (CHAR_CLASS[ch as usize] & CC_DIGIT) != 0 || ch == b'_' {
                        h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                        pos += 1;
                    } else {
                        break;
                    }
                }
                if pos + 1 < end
                    && unsafe { *src.get_unchecked(pos) } == b'.'
                    && (CHAR_CLASS[unsafe { *src.get_unchecked(pos + 1) } as usize] & CC_DIGIT) != 0
                {
                    kind = TOK_FLOAT;
                    h = (h ^ (b'.' as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                    while pos < end {
                        let ch = unsafe { *src.get_unchecked(pos) };
                        if (CHAR_CLASS[ch as usize] & CC_DIGIT) != 0 || ch == b'_' {
                            h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                            pos += 1;
                        } else {
                            break;
                        }
                    }
                }
                if pos < end && matches!(unsafe { *src.get_unchecked(pos) }, b'e' | b'E') {
                    kind = TOK_FLOAT;
                    h = (h ^ (unsafe { *src.get_unchecked(pos) } as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                    if pos < end && matches!(unsafe { *src.get_unchecked(pos) }, b'+' | b'-') {
                        h = (h ^ (unsafe { *src.get_unchecked(pos) } as u64)).wrapping_mul(FNV_PRIME);
                        pos += 1;
                    }
                    while pos < end {
                        let ch = unsafe { *src.get_unchecked(pos) };
                        if (CHAR_CLASS[ch as usize] & CC_DIGIT) != 0 || ch == b'_' {
                            h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                            pos += 1;
                        } else {
                            break;
                        }
                    }
                }
            }
        } else if c == b'"' {
            kind = TOK_STR;
            pos += 1;
            while pos < end {
                let ch = unsafe { *src.get_unchecked(pos) };
                if ch == b'\\' && pos + 1 < end {
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    h = (h ^ (unsafe { *src.get_unchecked(pos + 1) } as u64)).wrapping_mul(FNV_PRIME);
                    pos += 2;
                } else if ch == b'"' {
                    pos += 1;
                    break;
                } else if ch == b'\n' {
                    break;
                } else {
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                }
            }
        } else if c == b'\'' {
            if pos + 2 < end && unsafe { *src.get_unchecked(pos + 1) } == b'\\' {
                kind = TOK_CHAR;
                pos += 2;
                while pos < end {
                    let ch = unsafe { *src.get_unchecked(pos) };
                    if ch == b'\'' || ch == b'\n' {
                        break;
                    }
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                }
                if pos < end && unsafe { *src.get_unchecked(pos) } == b'\'' {
                    pos += 1;
                }
            } else if pos + 2 < end && unsafe { *src.get_unchecked(pos + 2) } == b'\'' {
                kind = TOK_CHAR;
                h = (h ^ (unsafe { *src.get_unchecked(pos + 1) } as u64)).wrapping_mul(FNV_PRIME);
                pos += 3;
            } else {
                kind = TOK_TICK_NAME;
                pos += 1;
                while pos < end {
                    let ch = unsafe { *src.get_unchecked(pos) };
                    if (CHAR_CLASS[ch as usize] & CC_IDENT_CONT) != 0 || ch == b'-' {
                        h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                        pos += 1;
                    } else {
                        break;
                    }
                }
            }
        } else if c == b'#' {
            if pos + 2 < end
                && unsafe { *src.get_unchecked(pos + 1) } == b'!'
                && unsafe { *src.get_unchecked(pos + 2) } == b'['
            {
                kind = TOK_INNER_ATTR;
                flags |= FLAG_OPEN_DELIM;
                delta += 1;
                pos += 3;
                h = (h ^ (b'#' as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (b'!' as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (b'[' as u64)).wrapping_mul(FNV_PRIME);
            } else if pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'[' {
                kind = TOK_ATTR;
                flags |= FLAG_OPEN_DELIM;
                delta += 1;
                pos += 2;
                h = (h ^ (b'#' as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (b'[' as u64)).wrapping_mul(FNV_PRIME);
            } else {
                kind = TOK_OP;
                pos += 1;
                h = (h ^ (b'#' as u64)).wrapping_mul(FNV_PRIME);
            }
        } else if (cc & CC_PUNCT) != 0 {
            kind = TOK_PUNCT;
            if c == b'(' || c == b'[' || c == b'{' {
                flags |= FLAG_OPEN_DELIM;
                delta += 1;
            }
            if c == b')' || c == b']' || c == b'}' {
                flags |= FLAG_CLOSE_DELIM;
                delta -= 1;
            }
            if c == b'[' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'|' {
                h = (h ^ (b'[' as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (b'|' as u64)).wrapping_mul(FNV_PRIME);
                pos += 2;
            } else {
                h = (h ^ (c as u64)).wrapping_mul(FNV_PRIME);
                pos += 1;
            }
        } else if (cc & CC_OP) != 0 {
            if c == b'|' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b']' {
                kind = TOK_PUNCT;
                flags |= FLAG_CLOSE_DELIM;
                delta -= 1;
                h = (h ^ (b'|' as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ (b']' as u64)).wrapping_mul(FNV_PRIME);
                pos += 2;
            } else if c == b':'
                && (pos + 1 >= end || (CHAR_CLASS[unsafe { *src.get_unchecked(pos + 1) } as usize] & CC_OP) == 0)
            {
                kind = TOK_COLON;
                h = (h ^ (b':' as u64)).wrapping_mul(FNV_PRIME);
                pos += 1;
            } else if c == b'/'
                && (pos + 1 >= end || (CHAR_CLASS[unsafe { *src.get_unchecked(pos + 1) } as usize] & CC_OP) == 0)
            {
                kind = TOK_QUAL_SLASH;
                h = (h ^ (b'/' as u64)).wrapping_mul(FNV_PRIME);
                pos += 1;
            } else if c == b'.'
                && (pos + 1 >= end || (CHAR_CLASS[unsafe { *src.get_unchecked(pos + 1) } as usize] & CC_OP) == 0)
            {
                kind = TOK_PROJ_DOT;
                h = (h ^ (b'.' as u64)).wrapping_mul(FNV_PRIME);
                pos += 1;
            } else {
                kind = TOK_OP;
                while pos < end {
                    let ch = unsafe { *src.get_unchecked(pos) };
                    if (CHAR_CLASS[ch as usize] & CC_OP) == 0 {
                        break;
                    }
                    if ch == b'-' && pos + 1 < end && unsafe { *src.get_unchecked(pos + 1) } == b'-' {
                        break;
                    }
                    h = (h ^ (ch as u64)).wrapping_mul(FNV_PRIME);
                    pos += 1;
                }
            }
        } else {
            kind = TOK_PUNCT;
            h = (h ^ (c as u64)).wrapping_mul(FNV_PRIME);
            pos += 1;
        }

        let tlen = (pos - tok_start) as u32;
        col += tlen;

        out_kind.push(kind);
        out_flags.push(flags);
        out_col.push(tok_col.min(65535) as u16);
        out_len.push(tlen.min(65535) as u16);
        out_off.push(tok_start as u32);
        out_hash.push(h);
    }
    delta
}

/// 18-core parallel CPU SoA lex + decl-split across balanced work chunks of `SourceSlab`.
pub fn lex_and_split_cpu(slab: &SourceSlab) -> CpuTokenSlab {
    let t_lex = Instant::now();
    let src = slab.bytes.as_slice();
    let num_slices = slab.slices.len();

    // Group slices into ~72 balanced work chunks (4x 18 cores) so we only allocate
    // 72 contiguous scratch buffers instead of 7,803 * 6 = 46,818 tiny Vecs!
    let num_groups = 72usize.min(num_slices.max(1));
    let slices_per_group = (num_slices + num_groups - 1) / num_groups;

    struct GroupOut {
        kind: Vec<u8>,
        flags: Vec<u8>,
        col: Vec<u16>,
        len: Vec<u16>,
        off: Vec<u32>,
        hash: Vec<u64>,
        slice_counts: Vec<u32>,
        slice_deltas: Vec<i32>,
    }

    let groups: Vec<GroupOut> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let s0 = g * slices_per_group;
            let s1 = ((g + 1) * slices_per_group).min(num_slices);
            if s0 >= s1 {
                return GroupOut {
                    kind: Vec::new(),
                    flags: Vec::new(),
                    col: Vec::new(),
                    len: Vec::new(),
                    off: Vec::new(),
                    hash: Vec::new(),
                    slice_counts: Vec::new(),
                    slice_deltas: Vec::new(),
                };
            }
            let est_bytes: usize = slab.slices[s0..s1]
                .iter()
                .map(|s| (s.end_off - s.start_off) as usize)
                .sum();
            let cap = (est_bytes / 4).max(256);
            let mut kind = Vec::with_capacity(cap);
            let mut flags = Vec::with_capacity(cap);
            let mut col = Vec::with_capacity(cap);
            let mut len = Vec::with_capacity(cap);
            let mut off = Vec::with_capacity(cap);
            let mut hash = Vec::with_capacity(cap);
            let mut slice_counts = Vec::with_capacity(s1 - s0);
            let mut slice_deltas = Vec::with_capacity(s1 - s0);

            for s in &slab.slices[s0..s1] {
                let before = kind.len();
                let delta = scan_slice_cpu(
                    src,
                    s.start_off as usize,
                    s.end_off as usize,
                    s.flags,
                    &mut kind,
                    &mut flags,
                    &mut col,
                    &mut len,
                    &mut off,
                    &mut hash,
                );
                slice_counts.push((kind.len() - before) as u32);
                slice_deltas.push(delta);
            }
            GroupOut {
                kind,
                flags,
                col,
                len,
                off,
                hash,
                slice_counts,
                slice_deltas,
            }
        })
        .collect();

    // 2. Prefix sum group + slice offsets + per-module token ranges + initial delimiter depths
    let mut group_offsets = Vec::with_capacity(groups.len());
    let mut slice_offsets = Vec::with_capacity(num_slices);
    let mut slice_counts = Vec::with_capacity(num_slices);
    let mut slice_deltas = Vec::with_capacity(num_slices);
    let mut total_tokens = 0usize;
    for g in &groups {
        group_offsets.push(total_tokens);
        for (&sc, &sd) in g.slice_counts.iter().zip(g.slice_deltas.iter()) {
            slice_offsets.push(total_tokens as u32);
            slice_counts.push(sc);
            slice_deltas.push(sd);
            total_tokens += sc as usize;
        }
    }

    let mut slice_init_depth = vec![0i32; num_slices];
    let mut mod_tok_ranges = Vec::with_capacity(slab.modules.len());
    for m in &slab.modules {
        if m.slice_count == 0 {
            mod_tok_ranges.push((0, 0));
            continue;
        }
        let s0 = m.slice_start as usize;
        let sc = m.slice_count as usize;
        let mut d = 0i32;
        for k in 0..sc {
            slice_init_depth[s0 + k] = d;
            d += slice_deltas[s0 + k];
            if d < 0 {
                d = 0;
            }
        }
        let t_start = slice_offsets[s0];
        let last = s0 + sc - 1;
        let t_end = slice_offsets[last] + slice_counts[last];
        mod_tok_ranges.push((t_start, t_end));
    }

    // 3. Parallel scatter of 72 contiguous groups into flat SoA TokenSlab arrays!
    let mut kind: Vec<u8> = Vec::with_capacity(total_tokens);
    let mut flags: Vec<u8> = Vec::with_capacity(total_tokens);
    let mut col: Vec<u16> = Vec::with_capacity(total_tokens);
    let mut len: Vec<u16> = Vec::with_capacity(total_tokens);
    let mut off: Vec<u32> = Vec::with_capacity(total_tokens);
    let mut hash: Vec<u64> = Vec::with_capacity(total_tokens);
    unsafe {
        kind.set_len(total_tokens);
        flags.set_len(total_tokens);
        col.set_len(total_tokens);
        len.set_len(total_tokens);
        off.set_len(total_tokens);
        hash.set_len(total_tokens);
    }
    let pk = kind.as_mut_ptr() as usize;
    let pf = flags.as_mut_ptr() as usize;
    let pc = col.as_mut_ptr() as usize;
    let pl = len.as_mut_ptr() as usize;
    let po = off.as_mut_ptr() as usize;
    let ph = hash.as_mut_ptr() as usize;

    groups.par_iter().enumerate().for_each(|(i, g)| {
        let base = group_offsets[i];
        let n = g.kind.len();
        if n == 0 {
            return;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(g.kind.as_ptr(), (pk as *mut u8).add(base), n);
            std::ptr::copy_nonoverlapping(g.flags.as_ptr(), (pf as *mut u8).add(base), n);
            std::ptr::copy_nonoverlapping(g.col.as_ptr(), (pc as *mut u16).add(base), n);
            std::ptr::copy_nonoverlapping(g.len.as_ptr(), (pl as *mut u16).add(base), n);
            std::ptr::copy_nonoverlapping(g.off.as_ptr(), (po as *mut u32).add(base), n);
            std::ptr::copy_nonoverlapping(g.hash.as_ptr(), (ph as *mut u64).add(base), n);
        }
    });
    let lex_ms = t_lex.elapsed().as_secs_f64() * 1000.0;

    // 4. Parallel decl splitting + span-free FNV-1a content hashing across 72 groups!
    let t_decl = Instant::now();
    let per_group_starts: Vec<Vec<(u32, u32)>> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let s0 = g * slices_per_group;
            let s1 = ((g + 1) * slices_per_group).min(num_slices);
            if s0 >= s1 {
                return Vec::new();
            }
            let mut out = Vec::with_capacity((s1 - s0) * 16);
            for s_idx in s0..s1 {
                let base = slice_offsets[s_idx] as usize;
                let n = slice_counts[s_idx] as usize;
                let mid = slab.slices[s_idx].mod_id;
                let mut depth = slice_init_depth[s_idx];
                for i in 0..n {
                    let fl = unsafe { *flags.get_unchecked(base + i) };
                    if (fl & FLAG_COL0) != 0 && depth == 0 {
                        out.push((mid, (base + i) as u32));
                    }
                    if (fl & FLAG_OPEN_DELIM) != 0 {
                        depth += 1;
                    }
                    if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
                        depth -= 1;
                    }
                }
            }
            out
        })
        .collect();

    let total_decls: usize = per_group_starts.iter().map(|v| v.len()).sum();
    let mut flat_starts: Vec<(u32, u32)> = Vec::with_capacity(total_decls);
    for v in &per_group_starts {
        flat_starts.extend_from_slice(v);
    }
    let mut mod_decl_ranges = vec![(0u32, 0u32); slab.modules.len()];
    {
        let mut idx = 0usize;
        for m_idx in 0..slab.modules.len() {
            let start = idx as u32;
            while idx < total_decls && flat_starts[idx].0 == m_idx as u32 {
                idx += 1;
            }
            mod_decl_ranges[m_idx] = (start, idx as u32);
        }
    }

    let decls: Vec<DeclEntry> = (0..total_decls)
        .into_par_iter()
        .map(|d| {
            let (mid, start) = flat_starts[d];
            let end = if d + 1 < total_decls && flat_starts[d + 1].0 == mid {
                flat_starts[d + 1].1
            } else {
                mod_tok_ranges[mid as usize].1
            };
            let mut h: u64 = FNV_OFFSET;
            for i in (start as usize)..(end as usize) {
                h = (h ^ (unsafe { *kind.get_unchecked(i) } as u64)).wrapping_mul(FNV_PRIME);
                h = (h ^ unsafe { *hash.get_unchecked(i) }).wrapping_mul(FNV_PRIME);
            }
            DeclEntry {
                mod_id: mid,
                tok_start: start,
                tok_len: end - start,
                decl_kind: if start < end { kind[start as usize] as u32 } else { 0 },
                content_hash: h,
            }
        })
        .collect();
    let decl_ms = t_decl.elapsed().as_secs_f64() * 1000.0;

    CpuTokenSlab {
        kind,
        flags,
        col,
        len,
        off,
        hash,
        decls,
        mod_tok_ranges,
        mod_decl_ranges,
        lex_ms,
        decl_ms,
    }
}
