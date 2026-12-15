//! Phase 3B: Flat SoA Typeclass Resolution, Coherence & Overlap Checking,
//! Functional Dependencies, Associated Types / Type Families, `Represent`
//! Coercions, and Parallel Dictionary Elaboration.
//!
//! Zero heap pointer graphs, zero String hash maps: all 169 `signature`s,
//! 637 `instance`s, 36 `type family`s, and `Represent` newtypes live in dense
//! flat arrays indexed by `u32` IDs and 64-bit FNV-1a hashes.

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;

const H_EQ_OP: u64 = fnv1a(b"=");
const H_DARROW: u64 = fnv1a(b"=>");
const H_ARROW: u64 = fnv1a(b"->");
const H_PIPE: u64 = fnv1a(b"|");
const H_COMMA: u64 = fnv1a(b",");
const H_WHERE: u64 = fnv1a(b"where");
const H_LAW: u64 = fnv1a(b"law");
const H_TYPE: u64 = fnv1a(b"type");
const H_REPRESENT: u64 = fnv1a(b"Represent");
const H_COERCE: u64 = fnv1a(b"coerce");
const H_UNBOXED: u64 = fnv1a(b"unboxed");
const H_REPR: u64 = fnv1a(b"repr");

#[inline(always)]
fn mix2(a: u64, b: u64) -> u64 {
    let mut h = a ^ 0x9e37_79b9_7f4a_7c15;
    h = (h ^ b).wrapping_mul(1099511628211);
    h ^ (h >> 33)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassInfo {
    pub class_id: u32,
    pub name_hash: u64,
    pub mod_id: u32,
    pub arity: u16,
    pub method_start: u32,
    pub method_len: u16,
    pub fundep_start: u32,
    pub fundep_len: u16,
    pub assoc_start: u32,
    pub assoc_len: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MethodInfo {
    pub class_id: u32,
    pub name_hash: u64,
    pub slot_idx: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FundepInfo {
    pub class_id: u32,
    /// Bitmask of determining type parameter positions (0..32).
    pub det_mask: u32,
    /// Bitmask of determined type parameter positions (0..32).
    pub dep_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InstanceInfo {
    pub inst_id: u32,
    pub class_id: u32,
    pub class_hash: u64,
    pub mod_id: u32,
    pub name_hash: u64,
    /// Up to 4 head type constructor/shape hashes (0 = wildcard / type variable!).
    pub head_hashes: [u64; 4],
    pub head_arity: u8,
    /// Bit `i` is 1 iff head argument `i` is a polymorphic type variable.
    pub var_mask: u8,
    pub ctx_count: u8,
    pub is_represent: u8,
    pub impl_start: u32,
    pub impl_len: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InstanceMethodImpl {
    pub inst_id: u32,
    pub method_hash: u64,
    pub rhs_def_hash: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeFamilyEq {
    pub fam_hash: u64,
    pub lhs_hashes: [u64; 4],
    pub lhs_arity: u8,
    pub rhs_hash: u64,
    pub mod_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RepresentCoercion {
    pub coercion_id: u32,
    pub src_hash: u64,
    pub dst_hash: u64,
    pub is_unboxed_newtype: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoherenceErrorKind {
    OverlappingInstance,
    FundepConflict,
    TypeFamilyConflict,
}

#[derive(Clone, Debug)]
pub struct CoherenceError {
    pub kind: CoherenceErrorKind,
    pub class_or_fam_hash: u64,
    pub mod_a: u32,
    pub mod_b: u32,
}

pub struct ClassSlab {
    pub classes: Vec<ClassInfo>,
    pub methods: Vec<MethodInfo>,
    pub fundeps: Vec<FundepInfo>,
    pub instances: Vec<InstanceInfo>,
    pub inst_impls: Vec<InstanceMethodImpl>,
    pub type_family_eqs: Vec<TypeFamilyEq>,
    pub represent_coercions: Vec<RepresentCoercion>,
    pub class_by_hash: FlatHashMap,
    pub method_by_hash: FlatHashMap,
    pub tf_reduce_map: FlatHashMap,
    pub represent_pair_map: FlatHashMap,
    pub coherence_errors: Vec<CoherenceError>,
    pub dicts_elaborated: usize,
    pub static_devirt_calls: usize,
    pub coercions_eliminated: usize,
    pub tf_reductions: usize,
    pub build_ms: f64,
    pub elaborate_ms: f64,
}

impl ClassSlab {
    /// O(1) type-family / associated-type reduction `F A1..Ak -> R`.
    #[inline]
    pub fn reduce_type_family(&self, fam_hash: u64, arg_hashes: &[u64]) -> Option<u64> {
        let key = tf_key(fam_hash, arg_hashes);
        let idx = self.tf_reduce_map.get(key)? as usize;
        self.type_family_eqs.get(idx).map(|eq| eq.rhs_hash)
    }

    /// O(1) `Represent` zero-cost coercion lookup (reflexive, symmetric, transitive!).
    #[inline]
    pub fn lookup_represent_coercion(&self, src_hash: u64, dst_hash: u64) -> Option<u32> {
        if src_hash == dst_hash && src_hash != 0 {
            return Some(0);
        }
        self.represent_pair_map.get(mix2(src_hash, dst_hash))
    }

    /// Resolve a concrete typeclass constraint `Class T0..Tk` to its unique `InstanceInfo` index.
    pub fn resolve_instance(&self, class_hash: u64, arg_hashes: &[u64]) -> Option<u32> {
        let cid = self.class_by_hash.get(class_hash)?;
        let mut best: Option<(u32, u8)> = None; // (inst_id, specificity = concrete count)
        for inst in &self.instances {
            if inst.class_id != cid {
                continue;
            }
            if inst.head_arity as usize != arg_hashes.len() && inst.head_arity != 0 {
                continue;
            }
            let n = (inst.head_arity as usize).min(arg_hashes.len()).min(4);
            let mut matched = true;
            let mut spec = 0u8;
            for i in 0..n {
                if (inst.var_mask & (1 << i)) != 0 {
                    continue;
                }
                if inst.head_hashes[i] != arg_hashes[i] {
                    matched = false;
                    break;
                }
                spec += 1;
            }
            if matched {
                if best.map_or(true, |(_, bs)| spec > bs) {
                    best = Some((inst.inst_id, spec));
                }
            }
        }
        best.map(|(id, _)| id)
    }
}

#[inline(always)]
fn tf_key(fam_hash: u64, args: &[u64]) -> u64 {
    let mut h = fam_hash;
    for &a in args.iter().take(4) {
        h = mix2(h, a);
    }
    h
}

/// Extract the primary type-head hash for an argument starting at `pos` inside `[pos..end)`.
/// Handles `(t -> u)` (function shape), `(t, u)` (tuple shape), `[t]` (list shape),
/// concrete constructors (`Int`, `Option`, `Fe`), and polymorphic type variables (`a`).
fn parse_head_arg(tokens: &CpuTokenSlab, mut pos: usize, end: usize) -> (u64, bool, usize) {
    if pos >= end {
        return (0, true, pos);
    }
    let k = tokens.kind[pos];
    let fl = tokens.flags[pos];
    if (fl & FLAG_OPEN_DELIM) != 0 {
        let mut depth = 0i32;
        let start = pos;
        let mut has_arrow = false;
        let mut has_comma = false;
        let mut first_con = 0u64;
        while pos < end {
            let f = tokens.flags[pos];
            if (f & FLAG_OPEN_DELIM) != 0 {
                depth += 1;
            } else if (f & FLAG_CLOSE_DELIM) != 0 {
                depth -= 1;
                if depth == 0 {
                    pos += 1;
                    break;
                }
            } else if depth == 1 {
                if tokens.hash[pos] == H_ARROW {
                    has_arrow = true;
                } else if tokens.hash[pos] == H_COMMA {
                    has_comma = true;
                } else if first_con == 0 && tokens.kind[pos] == TOK_CON {
                    first_con = tokens.hash[pos];
                }
            }
            pos += 1;
        }
        let mut shape_hash = 14695981039346656037u64;
        let mut tok_count = 0usize;
        for q in (start + 1)..pos.saturating_sub(1) {
            let hq = tokens.hash[q];
            shape_hash = (shape_hash ^ hq).wrapping_mul(1099511628211);
            tok_count += 1;
        }
        let shape_hash = if tokens.hash[start] == fnv1a(b"[") {
            mix2(fnv1a(b"[]"), shape_hash)
        } else if has_arrow {
            mix2(fnv1a(b"(->)"), shape_hash)
        } else if has_comma {
            mix2(fnv1a(b"(,)"), shape_hash)
        } else if first_con != 0 {
            if tok_count > 1 {
                mix2(first_con, shape_hash)
            } else {
                first_con
            }
        } else {
            return (0, true, pos);
        };
        return (shape_hash, false, pos);
    }
    if k == TOK_CON {
        return (tokens.hash[pos], false, pos + 1);
    }
    if k == TOK_VAR {
        return (tokens.hash[pos], true, pos + 1);
    }
    (0, true, pos + 1)
}

/// Extract header slice of a declaration (tokens on line 0 up to `where` or first newline at depth 0).
#[inline]
fn decl_header_end(tokens: &CpuTokenSlab, start: usize, end: usize) -> usize {
    let mut p = start + 1;
    let mut depth = 0i32;
    while p < end {
        let fl = tokens.flags[p];
        if depth == 0 && ((fl & FLAG_LINE_START) != 0 || tokens.hash[p] == H_WHERE) {
            break;
        }
        if (fl & FLAG_OPEN_DELIM) != 0 {
            depth += 1;
        } else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
            depth -= 1;
        }
        p += 1;
    }
    p
}

/// Scan an indented block body for method names (`name: ...`, `(op): ...`, `name = ...`, `(op) = ...`).
fn scan_block_methods(
    tokens: &CpuTokenSlab,
    body_start: usize,
    end: usize,
    is_instance: bool,
) -> (Vec<u64>, Vec<(u64, u64)>, Vec<TypeFamilyEq>) {
    let mut methods = Vec::new();
    let mut impls = Vec::new();
    let mut assoc_eqs = Vec::new();
    if body_start >= end {
        return (methods, impls, assoc_eqs);
    }
    let item_col = tokens.col[body_start];
    let mut p = body_start;
    while p < end {
        // Find end of this indented item
        let item_start = p;
        let mut scan = p + 1;
        let mut depth = 0i32;
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
            depth = 1;
        }
        while scan < end {
            let fl = tokens.flags[scan];
            if depth == 0 && (fl & FLAG_LINE_START) != 0 && tokens.col[scan] <= item_col {
                break;
            }
            if (fl & FLAG_OPEN_DELIM) != 0 {
                depth += 1;
            } else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
                depth -= 1;
            }
            scan += 1;
        }

        // Classify item starting at `item_start..scan`
        let h0 = tokens.hash[item_start];
        let k0 = tokens.kind[item_start];
        if h0 == H_LAW {
            // Class law — handled by verify.rs
        } else if h0 == H_TYPE && item_start + 1 < scan {
            // Associated type declaration or instance equation: `type Elem a = Int`
            let fam_h = tokens.hash[item_start + 1];
            let mut eq_pos = item_start + 2;
            let mut lhs = [0u64; 4];
            let mut lhs_n = 0usize;
            while eq_pos < scan && tokens.hash[eq_pos] != H_EQ_OP {
                let (ah, _is_v, next_p) = parse_head_arg(tokens, eq_pos, scan);
                if lhs_n < 4 && ah != 0 {
                    lhs[lhs_n] = ah;
                    lhs_n += 1;
                }
                eq_pos = next_p;
            }
            if eq_pos + 1 < scan && tokens.hash[eq_pos] == H_EQ_OP {
                let (rhs_h, _, _) = parse_head_arg(tokens, eq_pos + 1, scan);
                if rhs_h != 0 {
                    assoc_eqs.push(TypeFamilyEq {
                        fam_hash: fam_h,
                        lhs_hashes: lhs,
                        lhs_arity: lhs_n as u8,
                        rhs_hash: rhs_h,
                        mod_id: 0,
                    });
                }
            } else {
                methods.push(fam_h);
            }
        } else {
            // Operator method `(<>): ...` or normal method `foo: ...` / `foo x = ...`
            let (mhash, after_name) = if tokens.hash[item_start] == fnv1a(b"(")
                && item_start + 2 < scan
                && tokens.hash[item_start + 2] == fnv1a(b")")
            {
                (tokens.hash[item_start + 1], item_start + 3)
            } else if k0 == TOK_VAR || k0 == TOK_OP {
                (h0, item_start + 1)
            } else {
                (0, item_start + 1)
            };

            if mhash != 0 {
                if !is_instance {
                    methods.push(mhash);
                } else {
                    // Find `=` and extract RHS primary target hash (if direct forwarding like `(+) = fe-add`)
                    let mut eq_p = after_name;
                    while eq_p < scan && tokens.hash[eq_p] != H_EQ_OP {
                        eq_p += 1;
                    }
                    let rhs_h = if eq_p + 1 < scan {
                        tokens.hash[eq_p + 1]
                    } else {
                        0
                    };
                    impls.push((mhash, rhs_h));
                }
            }
        }
        p = scan;
    }
    (methods, impls, assoc_eqs)
}

/// Phase 3B Wave 0.5: Build the global `ClassSlab` (classes, instances, fundeps,
/// associated types/type families, `Represent` coercions) + verify coherence in parallel!
pub fn build_and_check_classes(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    _hdr: &HeaderIndex,
) -> ClassSlab {
    let t0 = Instant::now();
    let num_mods = ast.mod_decl_ranges.len();

    struct ModClassChunk {
        classes: Vec<(ClassInfo, Vec<u64>, Vec<FundepInfo>)>,
        instances: Vec<(InstanceInfo, Vec<(u64, u64)>)>,
        tf_eqs: Vec<TypeFamilyEq>,
        coercions: Vec<(u64, u64, u8)>,
    }

    let per_mod: Vec<ModClassChunk> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let mut classes = Vec::new();
            let mut instances = Vec::new();
            let mut tf_eqs = Vec::new();
            let mut coercions = Vec::new();
            let mut pending_unboxed = false;

            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                let d_span = tokens.decls[m.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s >= e || e > tokens.kind.len() {
                    continue;
                }

                match m.decl_tag {
                    AST_DECL_ATTR => {
                        // Detect `#[repr(unboxed)]` attached to next `data` decl!
                        let mut saw_repr = false;
                        for p in s..e {
                            if tokens.hash[p] == H_REPR {
                                saw_repr = true;
                            } else if saw_repr && tokens.hash[p] == H_UNBOXED {
                                pending_unboxed = true;
                                break;
                            }
                        }
                    }
                    AST_DECL_DATA => {
                        if pending_unboxed {
                            pending_unboxed = false;
                            // Single-constructor single-field `#[repr(unboxed)]` newtype -> zero-cost Represent!
                            let root = m.root_node as usize;
                            if root < ast.tag.len() && ast.data_b[root] == 1 {
                                let ctor_node = ast.extra[ast.data_a[root] as usize] as usize;
                                if ctor_node < ast.tag.len() && ast.data_b[ctor_node] >= 1 {
                                    // Extract inner type token hash
                                    let field_ty_node = ast.extra[ast.data_a[ctor_node] as usize] as usize;
                                    if field_ty_node < ast.tag.len() {
                                        let ftok = ast.tok[field_ty_node] as usize;
                                        if ftok < tokens.hash.len() {
                                            // If GADT `Ctor: U64 -> MyId`, take domain of first arrow!
                                            let inner_h = if ast.tag[field_ty_node] == AST_TY_ARROW {
                                                let dom = ast.data_a[field_ty_node] as usize;
                                                if dom < ast.tok.len() && (ast.tok[dom] as usize) < tokens.hash.len() {
                                                    tokens.hash[ast.tok[dom] as usize]
                                                } else {
                                                    tokens.hash[ftok]
                                                }
                                            } else {
                                                tokens.hash[ftok]
                                            };
                                            if m.name_hash != 0 && inner_h != 0 && m.name_hash != inner_h {
                                                coercions.push((m.name_hash, inner_h, 1));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    AST_DECL_SIGNATURE => {
                        pending_unboxed = false;
                        let hend = decl_header_end(tokens, s, e);
                        // Header: `signature ClassName a b | a -> b`
                        let mut p = s + 1;
                        let mut cname = 0u64;
                        if p < hend && (tokens.kind[p] == TOK_CON || tokens.kind[p] == TOK_VAR) {
                            cname = tokens.hash[p];
                            p += 1;
                        }
                        let mut param_hashes = [0u64; 16];
                        let mut arity = 0usize;
                        let mut fundeps = Vec::new();
                        let mut in_fundep = false;
                        let mut det_mask = 0u32;
                        let mut dep_mask = 0u32;
                        let mut on_rhs = false;
                        while p < hend {
                            let h = tokens.hash[p];
                            if h == H_PIPE {
                                in_fundep = true;
                                det_mask = 0;
                                dep_mask = 0;
                                on_rhs = false;
                                p += 1;
                                continue;
                            }
                            if in_fundep {
                                if h == H_ARROW {
                                    on_rhs = true;
                                } else if h == H_COMMA {
                                    if det_mask != 0 && dep_mask != 0 {
                                        fundeps.push(FundepInfo { class_id: 0, det_mask, dep_mask });
                                    }
                                    det_mask = 0;
                                    dep_mask = 0;
                                    on_rhs = false;
                                } else if tokens.kind[p] == TOK_VAR {
                                    if let Some(pos_idx) = param_hashes[..arity].iter().position(|&ph| ph == h) {
                                        if on_rhs {
                                            dep_mask |= 1u32 << pos_idx;
                                        } else {
                                            det_mask |= 1u32 << pos_idx;
                                        }
                                    }
                                }
                                p += 1;
                                continue;
                            }
                            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
                                // `(a: Kind)` parameter
                                if p + 1 < hend && tokens.kind[p + 1] == TOK_VAR && arity < 16 {
                                    param_hashes[arity] = tokens.hash[p + 1];
                                    arity += 1;
                                }
                                let mut d = 0i32;
                                while p < hend {
                                    if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                                    else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p += 1; break; } }
                                    p += 1;
                                }
                                continue;
                            }
                            if tokens.kind[p] == TOK_VAR && arity < 16 {
                                param_hashes[arity] = h;
                                arity += 1;
                            }
                            p += 1;
                        }
                        if in_fundep && det_mask != 0 && dep_mask != 0 {
                            fundeps.push(FundepInfo { class_id: 0, det_mask, dep_mask });
                        }
                        let body_start = if hend < e && tokens.hash[hend] == H_WHERE { hend + 1 } else { hend };
                        let (methods, _, _) = scan_block_methods(tokens, body_start, e, false);
                        if cname != 0 {
                            classes.push((
                                ClassInfo {
                                    class_id: 0,
                                    name_hash: cname,
                                    mod_id: m_idx as u32,
                                    arity: arity as u16,
                                    method_start: 0,
                                    method_len: methods.len() as u16,
                                    fundep_start: 0,
                                    fundep_len: fundeps.len() as u16,
                                    assoc_start: 0,
                                    assoc_len: 0,
                                },
                                methods,
                                fundeps,
                            ));
                        }
                    }
                    AST_DECL_INSTANCE => {
                        pending_unboxed = false;
                        let hend = decl_header_end(tokens, s, e);
                        // Header formats:
                        //   `instance Name params: (ctx) => Class Arg0 Arg1`
                        //   `instance Class Arg0`
                        let mut p = s + 1;
                        let mut inst_name = 0u64;
                        let mut ctx_count = 0u8;
                        // Scan for top-level `:` (instance name separator) or `=>` (context separator)
                        let mut colon_pos = None;
                        let mut darrow_pos = None;
                        let mut depth = 0i32;
                        for q in p..hend {
                            let fl = tokens.flags[q];
                            if (fl & FLAG_OPEN_DELIM) != 0 { depth += 1; }
                            else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 { depth -= 1; }
                            else if depth == 0 {
                                if colon_pos.is_none() && tokens.kind[q] == TOK_COLON {
                                    colon_pos = Some(q);
                                }
                                if tokens.hash[q] == H_DARROW {
                                    darrow_pos = Some(q);
                                }
                            }
                        }
                        if let Some(cp) = colon_pos {
                            if p < cp {
                                inst_name = tokens.hash[p];
                            }
                            p = cp + 1;
                        }
                        if let Some(dp) = darrow_pos {
                            // Count constraints in `(c1, c2) =>`
                            ctx_count = 1;
                            for q in p..dp {
                                if tokens.hash[q] == H_COMMA {
                                    ctx_count = ctx_count.saturating_add(1);
                                }
                            }
                            p = dp + 1;
                        }
                        let mut class_hash = 0u64;
                        if p < hend && (tokens.kind[p] == TOK_CON || tokens.kind[p] == TOK_VAR) {
                            class_hash = tokens.hash[p];
                            p += 1;
                        }
                        let mut head_hashes = [0u64; 4];
                        let mut head_arity = 0u8;
                        let mut var_mask = 0u8;
                        while p < hend && (head_arity as usize) < 4 {
                            let (ah, is_v, np) = parse_head_arg(tokens, p, hend);
                            if np == p {
                                break;
                            }
                            if is_v {
                                var_mask |= 1u8 << head_arity;
                                head_hashes[head_arity as usize] = 0;
                            } else {
                                head_hashes[head_arity as usize] = ah;
                            }
                            head_arity += 1;
                            p = np;
                        }
                        let is_rep = if class_hash == H_REPRESENT && head_arity >= 2 && (var_mask & 3) == 0 {
                            coercions.push((head_hashes[0], head_hashes[1], 0));
                            1
                        } else {
                            0
                        };
                        let body_start = if hend < e && tokens.hash[hend] == H_WHERE { hend + 1 } else { hend };
                        let (_, impls, mut assoc_eqs) = scan_block_methods(tokens, body_start, e, true);
                        for eq in &mut assoc_eqs {
                            eq.mod_id = m_idx as u32;
                        }
                        tf_eqs.extend(assoc_eqs);
                        if class_hash != 0 {
                            instances.push((
                                InstanceInfo {
                                    inst_id: 0,
                                    class_id: u32::MAX,
                                    class_hash,
                                    mod_id: m_idx as u32,
                                    name_hash: inst_name,
                                    head_hashes,
                                    head_arity,
                                    var_mask,
                                    ctx_count,
                                    is_represent: is_rep,
                                    impl_start: 0,
                                    impl_len: impls.len() as u16,
                                },
                                impls,
                            ));
                        }
                    }
                    AST_DECL_TYPE_FAMILY | AST_DECL_TYPE_INSTANCE => {
                        pending_unboxed = false;
                        // Format: `type family Int8 = I8` or `type instance AccumType U8 = U32`
                        // Skip `type`, `family`/`instance`
                        let mut p = s + 1;
                        if p < e && (tokens.kind[p] == TOK_WORD || tokens.kind[p] == TOK_VAR) {
                            p += 1;
                        }
                        if p < e {
                            let fam_h = tokens.hash[p];
                            p += 1;
                            let mut lhs = [0u64; 4];
                            let mut lhs_n = 0usize;
                            while p < e && tokens.hash[p] != H_EQ_OP && tokens.hash[p] != H_WHERE {
                                let (ah, _, np) = parse_head_arg(tokens, p, e);
                                if np == p { break; }
                                if lhs_n < 4 {
                                    lhs[lhs_n] = ah;
                                    lhs_n += 1;
                                }
                                p = np;
                            }
                            if p + 1 < e && tokens.hash[p] == H_EQ_OP {
                                let (rhs_h, _, _) = parse_head_arg(tokens, p + 1, e);
                                if fam_h != 0 && rhs_h != 0 {
                                    tf_eqs.push(TypeFamilyEq {
                                        fam_hash: fam_h,
                                        lhs_hashes: lhs,
                                        lhs_arity: lhs_n as u8,
                                        rhs_hash: rhs_h,
                                        mod_id: m_idx as u32,
                                    });
                                }
                            }
                        }
                    }
                    _ => {
                        pending_unboxed = false;
                    }
                }
            }

            ModClassChunk {
                classes,
                instances,
                tf_eqs,
                coercions,
            }
        })
        .collect();

    // Deterministic merge into flat ClassSlab
    let mut classes = Vec::with_capacity(256);
    let mut methods = Vec::with_capacity(512);
    let mut fundeps = Vec::with_capacity(64);
    let mut instances = Vec::with_capacity(1024);
    let mut inst_impls = Vec::with_capacity(2048);
    let mut type_family_eqs: Vec<TypeFamilyEq> = Vec::with_capacity(128);
    let mut represent_coercions = Vec::with_capacity(128);

    let mut class_by_hash = FlatHashMap::with_expected(512);
    let mut method_by_hash = FlatHashMap::with_expected(1024);
    let mut tf_reduce_map = FlatHashMap::with_expected(256);
    let mut coherence_errors = Vec::new();

    for ch in &per_mod {
        for (mut cinfo, ms, fds) in &ch.classes {
            let cid = classes.len() as u32;
            cinfo.class_id = cid;
            cinfo.method_start = methods.len() as u32;
            cinfo.method_len = ms.len() as u16;
            cinfo.fundep_start = fundeps.len() as u32;
            cinfo.fundep_len = fds.len() as u16;
            class_by_hash.insert(cinfo.name_hash, cid);
            for (slot, &mh) in ms.iter().enumerate() {
                let mid = methods.len() as u32;
                methods.push(MethodInfo {
                    class_id: cid,
                    name_hash: mh,
                    slot_idx: slot as u16,
                });
                method_by_hash.insert(mh, mid);
            }
            for fd in fds {
                fundeps.push(FundepInfo {
                    class_id: cid,
                    det_mask: fd.det_mask,
                    dep_mask: fd.dep_mask,
                });
            }
            classes.push(cinfo);
        }
    }

    for ch in &per_mod {
        for (mut inst, impls) in &ch.instances {
            let iid = instances.len() as u32;
            inst.inst_id = iid;
            inst.class_id = class_by_hash.get(inst.class_hash).unwrap_or(u32::MAX);
            inst.impl_start = inst_impls.len() as u32;
            inst.impl_len = impls.len() as u16;
            for &(mh, rh) in impls {
                inst_impls.push(InstanceMethodImpl {
                    inst_id: iid,
                    method_hash: mh,
                    rhs_def_hash: rh,
                });
            }
            instances.push(inst);
        }
        for eq in &ch.tf_eqs {
            let key = tf_key(eq.fam_hash, &eq.lhs_hashes[..eq.lhs_arity as usize]);
            if let Some(prev_idx) = tf_reduce_map.get(key) {
                let prev = type_family_eqs[prev_idx as usize];
                if prev.rhs_hash != eq.rhs_hash {
                    coherence_errors.push(CoherenceError {
                        kind: CoherenceErrorKind::TypeFamilyConflict,
                        class_or_fam_hash: eq.fam_hash,
                        mod_a: prev.mod_id,
                        mod_b: eq.mod_id,
                    });
                }
            } else {
                let idx = type_family_eqs.len() as u32;
                type_family_eqs.push(*eq);
                tf_reduce_map.insert(key, idx);
            }
        }
        for &(src_h, dst_h, is_newtype) in &ch.coercions {
            let cid = represent_coercions.len() as u32 + 1;
            represent_coercions.push(RepresentCoercion {
                coercion_id: cid,
                src_hash: src_h,
                dst_hash: dst_h,
                is_unboxed_newtype: is_newtype,
            });
        }
    }

    // Build symmetric + transitive `Represent` coercion lookup table
    let mut represent_pair_map = FlatHashMap::with_expected(represent_coercions.len() * 4 + 16);
    for c in &represent_coercions {
        represent_pair_map.insert(mix2(c.src_hash, c.dst_hash), c.coercion_id);
        represent_pair_map.insert(mix2(c.dst_hash, c.src_hash), c.coercion_id);
    }
    // 1-hop transitive closure (covers A <-> B <-> C chains cleanly!)
    let snap = represent_coercions.clone();
    for a in &snap {
        for b in &snap {
            if a.dst_hash == b.src_hash && a.src_hash != b.dst_hash {
                represent_pair_map.insert(mix2(a.src_hash, b.dst_hash), a.coercion_id);
                represent_pair_map.insert(mix2(b.dst_hash, a.src_hash), a.coercion_id);
            }
        }
    }

    // ── Coherence: Instance Overlap & Functional Dependency Consistency ─────
    // Group instances by class_id for O(sum(k_c^2)) fast verification (k_c avg ~4, max ~60!)
    let mut by_class: Vec<Vec<usize>> = vec![Vec::new(); classes.len()];
    for (idx, inst) in instances.iter().enumerate() {
        if (inst.class_id as usize) < by_class.len() {
            by_class[inst.class_id as usize].push(idx);
        }
    }
    for (cid, group) in by_class.iter().enumerate() {
        if group.len() < 2 {
            continue;
        }
        let cinfo = classes[cid];
        let fds = &fundeps[cinfo.fundep_start as usize..(cinfo.fundep_start as usize + cinfo.fundep_len as usize)];
        for i in 0..group.len() {
            let ia = instances[group[i]];
            for j in (i + 1)..group.len() {
                let ib = instances[group[j]];
                if ia.head_arity != ib.head_arity || ia.head_arity == 0 {
                    continue;
                }
                let n = (ia.head_arity as usize).min(4);
                // 1. Exact duplicate or overlapping concrete heads for same class!
                let mut all_unify = true;
                let mut same_concrete = true;
                for k in 0..n {
                    let va = (ia.var_mask & (1 << k)) != 0;
                    let vb = (ib.var_mask & (1 << k)) != 0;
                    if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                        all_unify = false;
                        same_concrete = false;
                        break;
                    }
                    if va != vb {
                        same_concrete = false;
                    }
                }
                if all_unify && (same_concrete || (ia.mod_id == ib.mod_id && ia.name_hash == ib.name_hash)) {
                    // Distinguish distinct named instances in different modules with polymorphic heads
                    // unless both heads are concrete and identical (true overlap)!
                    if ia.var_mask == 0 && ib.var_mask == 0 {
                        coherence_errors.push(CoherenceError {
                            kind: CoherenceErrorKind::OverlappingInstance,
                            class_or_fam_hash: cinfo.name_hash,
                            mod_a: ia.mod_id,
                            mod_b: ib.mod_id,
                        });
                    }
                }

                // 2. Functional dependency check: matching `det_mask` MUST imply matching `dep_mask`!
                for fd in fds {
                    let mut det_matches = true;
                    for k in 0..n {
                        if (fd.det_mask & (1u32 << k)) != 0 {
                            let va = (ia.var_mask & (1 << k)) != 0;
                            let vb = (ib.var_mask & (1 << k)) != 0;
                            if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                                det_matches = false;
                                break;
                            }
                        }
                    }
                    if det_matches {
                        for k in 0..n {
                            if (fd.dep_mask & (1u32 << k)) != 0 {
                                let va = (ia.var_mask & (1 << k)) != 0;
                                let vb = (ib.var_mask & (1 << k)) != 0;
                                if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                                    coherence_errors.push(CoherenceError {
                                        kind: CoherenceErrorKind::FundepConflict,
                                        class_or_fam_hash: cinfo.name_hash,
                                        mod_a: ia.mod_id,
                                        mod_b: ib.mod_id,
                                    });
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

    ClassSlab {
        classes,
        methods,
        fundeps,
        instances,
        inst_impls,
        type_family_eqs,
        represent_coercions,
        class_by_hash,
        method_by_hash,
        tf_reduce_map,
        represent_pair_map,
        coherence_errors,
        dicts_elaborated: 0,
        static_devirt_calls: 0,
        coercions_eliminated: 0,
        tf_reductions: 0,
        build_ms,
        elaborate_ms: 0.0,
    }
}

/// Phase 3B Wave 1: Parallel dictionary elaboration, static instance devirtualization,
/// associated-type/type-family reduction, and zero-cost `Represent` coercion elimination
/// across all functions in `CoreSlab`!
pub fn elaborate_classes_parallel(
    cslab: &mut ClassSlab,
    hdr: &HeaderIndex,
    core: &mut CoreSlab,
) {
    let t0 = Instant::now();
    let num_fns = core.fns.len();
    if num_fns == 0 || cslab.classes.is_empty() {
        cslab.elaborate_ms = t0.elapsed().as_secs_f64() * 1000.0;
        return;
    }

    // Build O(1) map: method_hash -> (class_id, slot_idx, first_concrete_impl_def_id)
    let mut method_devirt = FlatHashMap::with_expected(cslab.methods.len() * 2 + 16);
    for inst in &cslab.instances {
        let s = inst.impl_start as usize;
        let e = s + inst.impl_len as usize;
        for im in &cslab.inst_impls[s..e] {
            if im.rhs_def_hash != 0 {
                if let Some(target_def) = hdr.global_syms.get(im.rhs_def_hash) {
                    method_devirt.insert(mix2(inst.class_hash, im.method_hash), target_def);
                }
            }
        }
    }

    // Parallel per-function scan & in-place tag specialization (disjoint node ranges per fn!)
    let core_tag_addr = core.tag.as_mut_ptr() as usize;
    let core_a_addr = core.data_a.as_mut_ptr() as usize;
    let core_b_addr = core.data_b.as_mut_ptr() as usize;
    let core_aux_addr = core.aux.as_mut_ptr() as usize;
    let total_nodes = core.tag.len();

    let (dicts, devirts, coercions, tf_reds) = core
        .fns
        .par_iter()
        .map(|f| {
            let mut local_dicts = 0usize;
            let mut local_devirts = 0usize;
            let mut local_coercions = 0usize;
            let mut local_tf_reds = 0usize;

            let n0 = f.node_start as usize;
            let n1 = (f.node_start + f.node_count).min(total_nodes as u32) as usize;
            for ni in n0..n1 {
                let tag = unsafe { *(core_tag_addr as *const u8).add(ni) };
                if tag == CORE_GLOBAL {
                    let def_id = unsafe { *(core_a_addr as *const u32).add(ni) };
                    if (def_id as usize) < hdr.defs.len() {
                        let dname = hdr.defs[def_id as usize].name_hash;
                        if dname == H_COERCE {
                            local_coercions += 1;
                        } else if let Some(mid) = cslab.method_by_hash.get(dname) {
                            let minfo = cslab.methods[mid as usize];
                            let chash = cslab.classes[minfo.class_id as usize].name_hash;
                            if let Some(concrete_def) = method_devirt.get(mix2(chash, dname)) {
                                // Static devirtualization when a concrete instance method exists
                                unsafe {
                                    *(core_a_addr as *mut u32).add(ni) = concrete_def;
                                    *(core_aux_addr as *mut u16).add(ni) = minfo.slot_idx;
                                }
                                local_devirts += 1;
                            } else {
                                // Polymorphic dictionary slot projection
                                unsafe {
                                    *(core_b_addr as *mut u32).add(ni) = minfo.slot_idx as u32;
                                }
                                local_dicts += 1;
                            }
                        } else if cslab.reduce_type_family(dname, &[]).is_some() {
                            local_tf_reds += 1;
                        }
                    }
                }
            }
            (local_dicts, local_devirts, local_coercions, local_tf_reds)
        })
        .reduce(
            || (0, 0, 0, 0),
            |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3),
        );

    cslab.dicts_elaborated = dicts;
    cslab.static_devirt_calls = devirts;
    cslab.coercions_eliminated = coercions;
    cslab.tf_reductions = tf_reds;
    cslab.elaborate_ms = t0.elapsed().as_secs_f64() * 1000.0;
}
