//! Pure Draft 0.3 zero-config source formatter and `E-FMT-AST-DRIFT` roundtrip
//! verifier (`design/formatter.md`).

use crate::ast::{Decl, ExportItem, Import, ImportMember, Module, ModuleArg};
use crate::fmt::doc::Doc;
use crate::lexer::{self, Tok, Token};
use crate::parser;
use std::collections::{BTreeSet, HashMap};

/// Formatting failure reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FmtError {
    /// Input file failed to lex or parse.
    ParseError(String),
    /// Formatted output altered the span-erased AST or dropped/mutated comments.
    AstDrift(String),
}

impl std::fmt::Display for FmtError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FmtError::ParseError(msg) => write!(f, "parse error: {msg}"),
            FmtError::AstDrift(msg) => write!(f, "[E-FMT-AST-DRIFT] {msg}"),
        }
    }
}

/// Format a Cinch Draft 0.3 source buffer in zero-config canonical style,
/// verifying lexical-tightness, span-erased AST roundtrip, and comment
/// preservation (`E-FMT-AST-DRIFT`) before returning.
pub fn format_source(path: &str, raw_src: &str) -> Result<String, FmtError> {
    let normalized_lf = if raw_src.contains("\r\n") {
        std::borrow::Cow::Owned(raw_src.replace("\r\n", "\n"))
    } else {
        std::borrow::Cow::Borrowed(raw_src)
    };
    let src = normalized_lf.as_ref();
    if src.trim().is_empty() {
        return Ok(String::new());
    }

    let orig_parsed = parse_for_fmt(path, src)?;
    let orig_comments = extract_comments(src);

    let formatted = format_buffer(src, &orig_parsed)?;

    // Mandatory `E-FMT-AST-DRIFT` gate: re-lex, re-parse, compare canonical AST + comments.
    let new_parsed = parse_for_fmt(path, &formatted).map_err(|e| {
        FmtError::AstDrift(format!(
            "formatted output for `{path}` failed to re-parse: {e}"
        ))
    })?;
    let new_comments = extract_comments(&formatted);
    if orig_comments != new_comments {
        return Err(FmtError::AstDrift(format!(
            "comment stream changed in `{path}` (before: {} comment(s), after: {} comment(s))",
            orig_comments.len(),
            new_comments.len()
        )));
    }
    verify_ast_equivalence(path, &orig_parsed, &new_parsed)?;

    Ok(formatted)
}

fn parse_for_fmt(_path: &str, src: &str) -> Result<Vec<Module>, FmtError> {
    let raw_tokens = lexer::lex(src).map_err(|e| FmtError::ParseError(e.to_string()))?;
    let laid_out = crate::layout::layout(raw_tokens).map_err(|e| FmtError::ParseError(e.to_string()))?;
    let headers = parser::fixity_headers_with_root(&laid_out, "Main")
        .map_err(|e| FmtError::ParseError(e.to_string()))?;
    Ok(headers.into_iter().map(|(m, _)| m).collect())
}

// ------------------------------------------------------------ Comment & Verbatim Scanner

/// Extract all line (`-- ...`) and block (`{- ... -}`) comments in source order,
/// trimming trailing horizontal spaces on each line so harmless trailing-space
/// cleanup never registers as comment drift.
pub fn extract_comments(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    let mut out = Vec::new();

    while i < n {
        let b = bytes[i];
        // Line comment: `--` not part of a longer operator run? Wait: in Cinch Draft 0.3,
        // comment recognition wins over symbol identifiers (`lexer.rs:4`: "comment recognition wins over symbol identifiers"),
        // EXCEPT `--` inside an operator like `<--` where `--` was preceded by a symbol char!
        if b == b'-' && i + 1 < n && bytes[i + 1] == b'-' && !prev_is_symbol(bytes, i) {
            let start = i;
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            let comment = src[start..i].trim_end_matches([' ', '\t']);
            out.push(comment.to_string());
            continue;
        }
        // Nested block comment `{- ... -}`
        if b == b'{' && i + 1 < n && bytes[i + 1] == b'-' {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if bytes[i] == b'{' && i + 1 < n && bytes[i + 1] == b'-' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'-' && i + 1 < n && bytes[i + 1] == b'}' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let norm: Vec<&str> = src[start..i]
                .lines()
                .map(|l| l.trim_end_matches([' ', '\t']))
                .collect();
            out.push(norm.join("\n"));
            continue;
        }
        // String literal `"..."`
        if b == b'"' {
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        // Backtick raw island `` `...` ``
        if b == b'`' {
            i += 1;
            while i < n && bytes[i] != b'`' {
                i += 1;
            }
            i = (i + 1).min(n);
            continue;
        }
        // Char literal `'c'` vs identifier prime `x'` or tick `'sym`
        if b == b'\'' && !prev_is_ident(bytes, i) {
            if let Some(end_quote) = scan_char_literal(bytes, i) {
                i = end_quote;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn prev_is_symbol(bytes: &[u8], i: usize) -> bool {
    if i == 0 {
        return false;
    }
    matches!(
        bytes[i - 1],
        b'!' | b'#' | b'%' | b'&' | b'*' | b'+' | b'/' | b'<' | b'=' | b'>' | b'?' | b'@' | b'^' | b'|' | b'~' | b':' | b'-'
    )
}

fn prev_is_ident(bytes: &[u8], i: usize) -> bool {
    if i == 0 {
        return false;
    }
    let p = bytes[i - 1];
    p.is_ascii_alphanumeric() || p == b'_' || p == b'\''
}

fn scan_char_literal(bytes: &[u8], start: usize) -> Option<usize> {
    let n = bytes.len();
    if start + 2 >= n || bytes[start] != b'\'' {
        return None;
    }
    let mut i = start + 1;
    if bytes[i] == b'\'' || bytes[i] == b'\n' {
        return None;
    }
    if bytes[i] == b'\\' {
        i += 1;
        while i < n && bytes[i] != b'\'' && bytes[i] != b'\n' {
            i += 1;
        }
        if i < n && bytes[i] == b'\'' {
            return Some(i + 1);
        }
        return None;
    }
    // Advance one UTF-8 scalar
    let ch = std::str::from_utf8(&bytes[i..]).ok()?.chars().next()?;
    i += ch.len_utf8();
    if i < n && bytes[i] == b'\'' {
        Some(i + 1)
    } else {
        None
    }
}

// ------------------------------------------------------------ Span-Erased AST Equivalence

fn strip_debug_spans(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let needle = b"Span { line: ";
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i..].starts_with(needle) {
            let mut j = i + needle.len();
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            if bytes[j..].starts_with(b", col: ") {
                j += b", col: ".len();
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                if bytes[j..].starts_with(b" }") {
                    out.push_str("Span");
                    i = j + 2;
                    continue;
                }
            }
        }
        let ch = raw[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn canonical_import_sig(imp: &Import) -> String {
    let path = imp.path.parts().join("/");
    let alias = imp
        .alias
        .as_ref()
        .map(|n| n.text.as_str())
        .unwrap_or("");
    let args: Vec<String> = imp
        .args
        .iter()
        .map(|a: &ModuleArg| strip_debug_spans(&format!("{a:?}")))
        .collect();
    let mut members: Vec<String> = imp
        .members
        .iter()
        .map(|m: &ImportMember| match &m.as_name {
            Some(a) => format!("{} as {}", m.name.text, a.text),
            None => m.name.text.clone(),
        })
        .collect();
    members.sort();
    members.dedup();
    let mut hidden: Vec<String> = imp.hidden.iter().map(|n| n.text.clone()).collect();
    hidden.sort();
    hidden.dedup();
    format!(
        "import path={path}|alias={alias}|args={args:?}|members={members:?}|hidden={hidden:?}"
    )
}

fn collect_module_canonical(m: &Module) -> (String, BTreeSet<String>, Vec<String>) {
    let mut import_set: BTreeSet<String> = m.imports.iter().map(canonical_import_sig).collect();
    let mut decl_sigs: Vec<String> = Vec::new();
    for d in &m.decls {
        match d {
            Decl::Import(imp) => {
                import_set.insert(canonical_import_sig(imp));
            }
            Decl::Module(sub) => {
                let (sub_hdr, sub_imps, sub_decls) = collect_module_canonical(sub);
                decl_sigs.push(format!("SubModule({sub_hdr}, {sub_imps:?}, {sub_decls:?})"));
            }
            other => {
                decl_sigs.push(strip_debug_spans(&format!("{other:?}")));
            }
        }
    }
    let hdr = format!(
        "mod={}#explicit={}#parent={:?}#inner={}#attrs={}#params={}",
        m.name.text,
        m.explicit_name,
        m.parent_module,
        strip_debug_spans(&format!("{:?}", m.inner_attrs)),
        strip_debug_spans(&format!("{:?}", m.attrs)),
        strip_debug_spans(&format!("{:?}", m.params)),
    );
    (hdr, import_set, decl_sigs)
}

fn verify_ast_equivalence(
    path: &str,
    orig: &[Module],
    formatted: &[Module],
) -> Result<(), FmtError> {
    if orig.len() != formatted.len() {
        return Err(FmtError::AstDrift(format!(
            "`{path}`: module count changed ({} -> {})",
            orig.len(),
            formatted.len()
        )));
    }
    for (idx, (om, nm)) in orig.iter().zip(formatted.iter()).enumerate() {
        let (oh, oi, od) = collect_module_canonical(om);
        let (nh, ni, nd) = collect_module_canonical(nm);
        if oh != nh {
            return Err(FmtError::AstDrift(format!(
                "`{path}` module #{idx} header changed:\n  before: {oh}\n   after: {nh}"
            )));
        }
        if oi != ni {
            return Err(FmtError::AstDrift(format!(
                "`{path}` module `{}` import set changed:\n  before: {oi:?}\n   after: {ni:?}",
                om.name.text
            )));
        }
        if od.len() != nd.len() {
            return Err(FmtError::AstDrift(format!(
                "`{path}` module `{}` declaration count changed ({} -> {})",
                om.name.text,
                od.len(),
                nd.len()
            )));
        }
        for (d_idx, (a, b)) in od.iter().zip(nd.iter()).enumerate() {
            if a != b {
                return Err(FmtError::AstDrift(format!(
                    "`{path}` module `{}` declaration #{d_idx} AST drifted",
                    om.name.text
                )));
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------ Draft 0.3 Formatter

#[derive(Clone, Debug)]
struct TopChunk {
    kind: ChunkKind,
    blank_lines_before: usize,
}

#[derive(Clone, Debug)]
enum ChunkKind {
    Verbatim(String),
    InnerAttr(String),
    StandaloneComment { text: String, is_banner: bool },
    ImportItem(FormattedImport),
    ExportDecl { leading: Vec<String>, formatted: String },
    RecordDecl { leading: Vec<String>, formatted: String },
    DeclBlock {
        leading: Vec<String>,
        sig_name: Option<String>,
        fun_name: Option<String>,
        body: String,
    },
}

#[derive(Clone, Debug)]
struct FormattedImport {
    sort_key: (String, String, u8, String),
    leading: Vec<String>,
    rendered: String,
}

fn format_buffer(src: &str, parsed_modules: &[Module]) -> Result<String, FmtError> {
    let raw_tokens = lexer::lex(src).map_err(|e| FmtError::ParseError(e.to_string()))?;
    let lines: Vec<&str> = src.split('\n').collect();
    let line_starts = compute_line_starts(src);

    // Index parsed top-level `Import` and `Export` declarations by 1-based start line
    // when single-module (the standard Draft 0.3 case) for exact AST-driven rendering.
    let mut import_by_line: HashMap<u32, &Import> = HashMap::new();
    let mut export_by_line: HashMap<u32, &crate::ast::ExportDecl> = HashMap::new();
    for m in parsed_modules {
        for imp in &m.imports {
            import_by_line.entry(imp.span.line()).or_insert(imp);
        }
        for d in &m.decls {
            match d {
                Decl::Import(imp) => {
                    import_by_line.entry(imp.span.line()).or_insert(imp);
                }
                Decl::Export(exp) => {
                    export_by_line.entry(exp.span.line()).or_insert(exp);
                }
                _ => {}
            }
        }
    }

    // Group tokens by 1-based line number for fast intra-line canonical spacing.
    let mut tokens_by_line: HashMap<u32, Vec<&Token>> = HashMap::new();
    let mut protected_lines: BTreeSet<u32> = BTreeSet::new();
    for (idx, tok) in raw_tokens.iter().enumerate() {
        if matches!(tok.tok, Tok::Eof) {
            continue;
        }
        let ln = tok.span.line();
        tokens_by_line.entry(ln).or_default().push(tok);
        // Protect lines overlapped by multi-line literals, raw syntax islands, or `prim` IR fragments.
        if matches!(
            tok.tok,
            Tok::Fragment(_) | Tok::Island(_) | Tok::StrLit(_) | Tok::Attr { .. } | Tok::InnerAttr { .. }
        ) {
            let end_line = raw_tokens
                .get(idx + 1)
                .map(|next| next.span.line())
                .unwrap_or(lines.len() as u32);
            if end_line > ln || matches!(tok.tok, Tok::Fragment(_) | Tok::Island(_)) {
                for p_ln in ln..=end_line {
                    protected_lines.insert(p_ln);
                }
            }
        }
    }
    // Also protect lines covered by multi-line block comments `{- ... -}`.
    mark_multiline_block_comment_lines(src, &line_starts, &mut protected_lines);

    let chunks = segment_top_level(
        src,
        &lines,
        &tokens_by_line,
        &protected_lines,
        &import_by_line,
        &export_by_line,
    );

    Ok(assemble_chunks(&chunks))
}

fn compute_line_starts(src: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (idx, b) in src.bytes().enumerate() {
        if b == b'\n' {
            starts.push(idx + 1);
        }
    }
    starts
}

fn line_of_offset(line_starts: &[usize], offset: usize) -> u32 {
    match line_starts.binary_search(&offset) {
        Ok(idx) => (idx + 1) as u32,
        Err(idx) => idx as u32,
    }
}

fn mark_multiline_block_comment_lines(
    src: &str,
    line_starts: &[usize],
    protected: &mut BTreeSet<u32>,
) {
    let bytes = src.as_bytes();
    let n = bytes.len();
    let mut i = 0usize;
    while i < n {
        if bytes[i] == b'"' {
            i += 1;
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] == b'-' && i + 1 < n && bytes[i + 1] == b'-' && !prev_is_symbol(bytes, i) {
            while i < n && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'{' && i + 1 < n && bytes[i + 1] == b'-' {
            let start_ln = line_of_offset(line_starts, i);
            i += 2;
            let mut depth = 1usize;
            while i < n && depth > 0 {
                if bytes[i] == b'{' && i + 1 < n && bytes[i + 1] == b'-' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'-' && i + 1 < n && bytes[i + 1] == b'}' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            let end_ln = line_of_offset(line_starts, i.saturating_sub(1));
            if end_ln > start_ln {
                for ln in start_ln..=end_ln {
                    protected.insert(ln);
                }
            }
            continue;
        }
        i += 1;
    }
}

fn is_comment_only_line(trimmed: &str) -> bool {
    trimmed.starts_with("--") || (trimmed.starts_with("{-") && trimmed.ends_with("-}"))
}

fn is_fmt_off_directive(trimmed: &str) -> bool {
    trimmed == "-- cinch-fmt: off" || trimmed.starts_with("-- cinch-fmt: off ")
}

fn is_fmt_on_directive(trimmed: &str) -> bool {
    trimmed == "-- cinch-fmt: on" || trimmed.starts_with("-- cinch-fmt: on ")
}

fn is_fmt_skip_attr(trimmed: &str) -> bool {
    trimmed == "#[fmt-skip]" || trimmed == "#[fmt_skip]"
}

fn segment_top_level(
    _src: &str,
    lines: &[&str],
    tokens_by_line: &HashMap<u32, Vec<&Token>>,
    protected_lines: &BTreeSet<u32>,
    import_by_line: &HashMap<u32, &Import>,
    export_by_line: &HashMap<u32, &crate::ast::ExportDecl>,
) -> Vec<TopChunk> {
    let total_lines = lines.len();
    let mut chunks: Vec<TopChunk> = Vec::new();
    let mut idx = 0usize;
    let mut pending_blanks = 0usize;
    let mut attached_leading: Vec<String> = Vec::new();
    let mut attached_blanks_before = 0usize;
    let mut skip_next_decl = false;

    while idx < total_lines {
        let ln_no = (idx + 1) as u32;
        let raw_line = lines[idx];
        let trimmed_end = raw_line.trim_end_matches([' ', '\t']);
        let trimmed = trimmed_end.trim_start_matches([' ', '\t']);

        // 1. Blank line outside protected multi-line literals/comments
        if trimmed.is_empty() && !protected_lines.contains(&ln_no) {
            if !attached_leading.is_empty() {
                let text = attached_leading.join("\n");
                let is_banner = attached_leading
                    .first()
                    .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="));
                chunks.push(TopChunk {
                    kind: ChunkKind::StandaloneComment { text, is_banner },
                    blank_lines_before: attached_blanks_before,
                });
                attached_leading.clear();
                pending_blanks = 1;
            } else {
                pending_blanks += 1;
            }
            idx += 1;
            continue;
        }

        // 2. `-- cinch-fmt: off` ... `-- cinch-fmt: on` verbatim block
        if is_fmt_off_directive(trimmed) && !protected_lines.contains(&ln_no) {
            let mut verbatim_lines: Vec<&str> = Vec::new();
            let blanks = if attached_leading.is_empty() {
                pending_blanks
            } else {
                attached_blanks_before
            };
            let mut prefix = std::mem::take(&mut attached_leading);
            while idx < total_lines {
                let cur = lines[idx];
                verbatim_lines.push(cur);
                let cur_trim = cur.trim();
                idx += 1;
                if is_fmt_on_directive(cur_trim) {
                    break;
                }
            }
            prefix.extend(verbatim_lines.into_iter().map(str::to_string));
            chunks.push(TopChunk {
                kind: ChunkKind::Verbatim(prefix.join("\n")),
                blank_lines_before: blanks,
            });
            pending_blanks = 0;
            skip_next_decl = false;
            continue;
        }

        // 3. Column-1 inner attribute `#![...]`
        if raw_line.starts_with("#![") && !protected_lines.contains(&ln_no) {
            if !attached_leading.is_empty() {
                let text = attached_leading.join("\n");
                let is_banner = attached_leading
                    .first()
                    .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="));
                chunks.push(TopChunk {
                    kind: ChunkKind::StandaloneComment { text, is_banner },
                    blank_lines_before: attached_blanks_before,
                });
                attached_leading.clear();
            }
            chunks.push(TopChunk {
                kind: ChunkKind::InnerAttr(trimmed_end.to_string()),
                blank_lines_before: pending_blanks,
            });
            pending_blanks = 0;
            idx += 1;
            continue;
        }

        // 4. Column-1 comment or outer attribute `#[...]` attaching to the next declaration
        if (raw_line.starts_with("--")
            || (raw_line.starts_with("{-") && !protected_lines.contains(&ln_no) && trimmed_end.ends_with("-}"))
            || raw_line.starts_with("#["))
            && !protected_lines.contains(&ln_no)
        {
            if attached_leading.is_empty() {
                attached_blanks_before = pending_blanks;
            }
            if is_fmt_skip_attr(trimmed) {
                skip_next_decl = true;
            }
            attached_leading.push(trimmed_end.to_string());
            pending_blanks = 0;
            idx += 1;
            continue;
        }

        // 5. Multi-line top-level block comment `{- ... -}`
        if raw_line.starts_with("{-") && protected_lines.contains(&ln_no) {
            if attached_leading.is_empty() {
                attached_blanks_before = pending_blanks;
            }
            while idx < total_lines {
                let cur_ln = (idx + 1) as u32;
                let cur_end = lines[idx].trim_end_matches([' ', '\t']);
                attached_leading.push(cur_end.to_string());
                idx += 1;
                if cur_end.contains("-}") && !protected_lines.contains(&(cur_ln + 1)) {
                    break;
                }
            }
            pending_blanks = 0;
            continue;
        }

        // 6. Top-level declaration starting at `idx`: collect all continuation lines
        // until the next column-1 item or blank line followed by a column-1 item.
        let start_idx = idx;
        let start_ln = (start_idx + 1) as u32;
        let decl_blanks = if attached_leading.is_empty() {
            pending_blanks
        } else {
            attached_blanks_before
        };
        let leading = std::mem::take(&mut attached_leading);
        pending_blanks = 0;

        idx += 1;
        let mut brace_balance = line_brace_delta(tokens_by_line.get(&start_ln));
        while idx < total_lines {
            let cur_ln = (idx + 1) as u32;
            let cur_raw = lines[idx];
            let cur_trim = cur_raw.trim_end_matches([' ', '\t']);
            if protected_lines.contains(&cur_ln) {
                brace_balance += line_brace_delta(tokens_by_line.get(&cur_ln));
                idx += 1;
                continue;
            }
            if cur_trim.is_empty() {
                // If braces/parens are still open (e.g. `data Foo = {\n  ...\n\n}`),
                // or the next non-blank line is indented (`starts_with(' ')`), keep scanning!
                if brace_balance > 0 || next_nonblank_is_indented(lines, idx + 1) {
                    idx += 1;
                    continue;
                }
                break;
            }
            let is_col1 = !cur_raw.starts_with(' ') && !cur_raw.starts_with('\t');
            if is_col1 && brace_balance <= 0 {
                break;
            }
            brace_balance += line_brace_delta(tokens_by_line.get(&cur_ln));
            idx += 1;
        }

        let decl_lines = &lines[start_idx..idx];
        if skip_next_decl {
            skip_next_decl = false;
            let mut raw_all = leading;
            raw_all.extend(decl_lines.iter().map(|s| (*s).to_string()));
            chunks.push(TopChunk {
                kind: ChunkKind::Verbatim(raw_all.join("\n")),
                blank_lines_before: decl_blanks,
            });
            continue;
        }

        // Dispatch by declaration kind:
        // (a) `import ...`
        if let Some(imp) = import_by_line.get(&start_ln) {
            if !decl_has_interior_comments(decl_lines) && !raw_line_has_when_or_mods(decl_lines) {
                let opening_nl = import_has_opening_newline(decl_lines);
                let fi = format_import_decl(imp, leading, opening_nl);
                chunks.push(TopChunk {
                    kind: ChunkKind::ImportItem(fi),
                    blank_lines_before: decl_blanks,
                });
                continue;
            }
        }

        // (b) `export ...`
        if let Some(exp) = export_by_line.get(&start_ln) {
            if !decl_has_interior_comments(decl_lines) {
                let opening_nl = decl_lines.len() > 1
                    && decl_lines[0].trim_end_matches([' ', '\t']) == "export";
                let rendered = format_export_decl(exp, opening_nl);
                chunks.push(TopChunk {
                    kind: ChunkKind::ExportDecl {
                        leading,
                        formatted: rendered,
                    },
                    blank_lines_before: decl_blanks,
                });
                continue;
            }
        }

        // (c) `data Name params = { ... }` record type declaration
        if let Some(rec_rendered) =
            try_format_record_data_decl(start_idx, decl_lines, tokens_by_line, protected_lines)
        {
            chunks.push(TopChunk {
                kind: ChunkKind::RecordDecl {
                    leading,
                    formatted: rec_rendered,
                },
                blank_lines_before: decl_blanks,
            });
            continue;
        }

        // (d) General Draft 0.3 declaration (signature, function, sum `data`, `class`, `instance`, `meta`, `prim`, etc.)
        let (sig_name, fun_name) = classify_sig_or_fun(tokens_by_line.get(&start_ln));
        let formatted_body =
            format_general_decl(start_idx, decl_lines, tokens_by_line, protected_lines);
        chunks.push(TopChunk {
            kind: ChunkKind::DeclBlock {
                leading,
                sig_name,
                fun_name,
                body: formatted_body,
            },
            blank_lines_before: decl_blanks,
        });
    }

    if !attached_leading.is_empty() {
        let text = attached_leading.join("\n");
        let is_banner = attached_leading
            .first()
            .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="));
        chunks.push(TopChunk {
            kind: ChunkKind::StandaloneComment { text, is_banner },
            blank_lines_before: attached_blanks_before,
        });
    }

    chunks
}

fn line_brace_delta(toks: Option<&Vec<&Token>>) -> isize {
    let Some(ts) = toks else {
        return 0;
    };
    let mut delta = 0isize;
    for t in ts {
        match t.tok {
            Tok::LParen | Tok::LBracket | Tok::LBrace | Tok::LQuote => delta += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace | Tok::RQuote => delta -= 1,
            _ => {}
        }
    }
    delta
}

fn next_nonblank_is_indented(lines: &[&str], mut k: usize) -> bool {
    while k < lines.len() {
        let trimmed = lines[k].trim_end_matches([' ', '\t']);
        if trimmed.is_empty() {
            k += 1;
            continue;
        }
        return lines[k].starts_with(' ') || lines[k].starts_with('\t');
    }
    false
}

fn decl_has_interior_comments(decl_lines: &[&str]) -> bool {
    for line in decl_lines {
        if !extract_comments(line).is_empty() {
            return true;
        }
    }
    false
}

fn raw_line_has_when_or_mods(decl_lines: &[&str]) -> bool {
    let joined = decl_lines.join(" ");
    joined.contains(" when ")
        || joined.starts_with("import stage ")
        || joined.starts_with("import replaceable ")
        || joined.starts_with("import specialized ")
}

fn import_has_opening_newline(decl_lines: &[&str]) -> bool {
    decl_lines.len() > 1 && decl_lines[0].trim_end_matches([' ', '\t']).ends_with('(')
}

// ------------------------------------------------------------ Import & Export Wadler-Lindig

fn member_category_rank(item: &str) -> u8 {
    if item.starts_with('(') {
        1 // Operator in parens: `(<>)`
    } else if item.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
        0 // Type / Class / Constructor: `Option (..)`
    } else {
        2 // Value / function: `map`, `foo as bar`
    }
}

fn render_ident_or_op(name: &str) -> String {
    if name.is_empty() {
        return String::new();
    }
    let first = name.chars().next().unwrap();
    if first.is_ascii_alphanumeric() || first == '_' || name.starts_with('(') {
        name.to_string()
    } else {
        format!("({name})")
    }
}

fn format_import_decl(imp: &Import, leading: Vec<String>, force_multiline: bool) -> FormattedImport {
    let path = imp.path.parts().join("/");
    let alias = imp.alias.as_ref().map(|a| a.text.clone());

    // Parameterized module import: `import path (arg1, arg2) as alias`
    if !imp.args.is_empty() {
        let arg_texts: Vec<String> = imp
            .args
            .iter()
            .map(|a| match a {
                ModuleArg::Name { quals, name } => {
                    if quals.is_empty() {
                        name.text.clone()
                    } else {
                        let q: Vec<&str> = quals.iter().map(|n| n.text.as_str()).collect();
                        format!("{}/{}", q.join("/"), name.text)
                    }
                }
                ModuleArg::Int(v, _) | ModuleArg::Char(v, _) => v.clone(),
                ModuleArg::Unit(_) => "()".to_string(),
            })
            .collect();
        let head = match &alias {
            Some(a) => format!("import {path} ({}) as {a}", arg_texts.join(", ")),
            None => format!("import {path} ({})", arg_texts.join(", ")),
        };
        return FormattedImport {
            sort_key: (path, alias.unwrap_or_default(), 0, head.clone()),
            leading,
            rendered: head,
        };
    }

    // `import path hiding (...) [as alias]`
    if !imp.hidden.is_empty() {
        let mut items: Vec<String> = imp
            .hidden
            .iter()
            .map(|n| render_ident_or_op(&n.text))
            .collect();
        items.sort_by(|a, b| {
            (member_category_rank(a), a.as_str()).cmp(&(member_category_rank(b), b.as_str()))
        });
        items.dedup();
        let suffix = alias
            .as_ref()
            .map(|a| format!(" as {a}"))
            .unwrap_or_default();
        let prefix = format!("import {path} hiding (");
        let rendered = render_paren_list_doc(&prefix, &items, &format!("){suffix}"), force_multiline);
        return FormattedImport {
            sort_key: (path, alias.unwrap_or_default(), 2, rendered.clone()),
            leading,
            rendered,
        };
    }

    // Selective `import path (m1, m2, ...)`
    if !imp.members.is_empty() {
        // Check if both `Type` and `Type (..)` appear; collapse to `Type (..)`.
        let full_types: BTreeSet<String> = imp
            .members
            .iter()
            .filter_map(|m| m.name.text.strip_suffix(" (..)").map(str::to_string))
            .collect();
        let mut items: Vec<String> = imp
            .members
            .iter()
            .filter_map(|m| {
                if m.as_name.is_none() && full_types.contains(&m.name.text) {
                    return None;
                }
                let base = if m.name.text.ends_with(" (..)") {
                    m.name.text.clone()
                } else {
                    render_ident_or_op(&m.name.text)
                };
                Some(match &m.as_name {
                    Some(a) => format!("{base} as {}", a.text),
                    None => base,
                })
            })
            .collect();
        items.sort_by(|a, b| {
            (member_category_rank(a), a.as_str()).cmp(&(member_category_rank(b), b.as_str()))
        });
        items.dedup();
        let prefix = format!("import {path} (");
        let rendered = render_paren_list_doc(&prefix, &items, ")", force_multiline);
        return FormattedImport {
            sort_key: (path, String::new(), 1, rendered.clone()),
            leading,
            rendered,
        };
    }

    // Open or aliased `import path` / `import path as alias`
    let rendered = match &alias {
        Some(a) => format!("import {path} as {a}"),
        None => format!("import {path}"),
    };
    let kind_rank = if alias.is_some() { 0 } else { 1 };
    FormattedImport {
        sort_key: (path, alias.unwrap_or_default(), kind_rank, rendered.clone()),
        leading,
        rendered,
    }
}

fn render_paren_list_doc(
    open_prefix: &str,
    items: &[String],
    close_suffix: &str,
    force_multiline: bool,
) -> String {
    let item_docs: Vec<Doc> = items.iter().map(|s| Doc::text(s.as_str())).collect();
    if force_multiline && items.len() > 1 {
        let body = Doc::join_with(Doc::text(",").append(Doc::hardline()), item_docs);
        return Doc::text(open_prefix)
            .append(Doc::nest(2, Doc::hardline().append(body)))
            .append(Doc::hardline())
            .append(Doc::text(close_suffix))
            .render();
    }
    let body = Doc::join_with(Doc::text(",").append(Doc::line()), item_docs);
    Doc::group(
        Doc::text(open_prefix)
            .append(Doc::nest(2, Doc::softline().append(body)))
            .append(Doc::softline())
            .append(Doc::text(close_suffix)),
    )
    .render()
}

fn format_export_decl(exp: &crate::ast::ExportDecl, force_multiline: bool) -> String {
    let items: Vec<String> = exp
        .items
        .iter()
        .map(|it| match it {
            ExportItem::Name(n) => render_ident_or_op(&n.text),
            ExportItem::Member(cp) => {
                let parts = cp.parts();
                if let Some((last, prefix)) = parts.split_last() {
                    if prefix.is_empty() {
                        render_ident_or_op(last)
                    } else {
                        format!("{}/{}", prefix.join("/"), render_ident_or_op(last))
                    }
                } else {
                    String::new()
                }
            }
            ExportItem::Module(mp) => format!("module {}", mp.parts().join("/")),
            ExportItem::Full(cp) => format!("{} (..)", cp.parts().join("/")),
        })
        .collect();

    if items.is_empty() {
        return "export".to_string();
    }

    if !force_multiline {
        let single = format!("export {}", items.join(", "));
        if single.chars().count() <= 100 {
            return single;
        }
    }

    // Wrap across `+2`-indented continuation lines at `<= 100` columns.
    let mut out_lines: Vec<String> = Vec::new();
    let mut current = String::from("export");
    for (i, item) in items.iter().enumerate() {
        let sep = if i + 1 < items.len() { "," } else { "" };
        let piece = format!("{item}{sep}");
        let candidate_len = current.chars().count() + 1 + piece.chars().count();
        if current == "export" {
            if force_multiline {
                out_lines.push(current);
                current = format!("  {piece}");
            } else {
                current.push(' ');
                current.push_str(&piece);
            }
        } else if candidate_len <= 100 && !force_multiline {
            current.push(' ');
            current.push_str(&piece);
        } else {
            out_lines.push(current);
            current = format!("  {piece}");
        }
    }
    out_lines.push(current);
    out_lines.join("\n")
}

// ------------------------------------------------------------ Record `data Name = { ... }`

fn try_format_record_data_decl(
    start_idx: usize,
    decl_lines: &[&str],
    tokens_by_line: &HashMap<u32, Vec<&Token>>,
    protected_lines: &BTreeSet<u32>,
) -> Option<String> {
    if decl_lines.is_empty() {
        return None;
    }
    let first_ln = (start_idx + 1) as u32;
    if protected_lines.contains(&first_ln) {
        return None;
    }
    let first_toks = tokens_by_line.get(&first_ln)?;
    if !matches!(first_toks.first().map(|t| &t.tok), Some(Tok::Data)) {
        return None;
    }
    // Check that the first line ends with `= {` (the standard multiline record declaration).
    let n = first_toks.len();
    if n < 4
        || !matches!(first_toks[n - 2].tok, Tok::Equals)
        || !matches!(first_toks[n - 1].tok, Tok::LBrace)
    {
        return None;
    }
    // Last non-blank line must be solely `}`.
    let last_nonblank_pos = decl_lines
        .iter()
        .rposition(|l| !l.trim().is_empty())?;
    if last_nonblank_pos == 0 || decl_lines[last_nonblank_pos].trim() != "}" {
        return None;
    }

    // Check every interior line: either blank (stripped!), `--` comment, or a single `field: Type[,]` line!
    let head = format_line_tokens(decl_lines[0], first_toks, 0);
    let mut interior_out: Vec<String> = Vec::new();
    for rel in 1..last_nonblank_pos {
        let ln_no = (start_idx + rel + 1) as u32;
        if protected_lines.contains(&ln_no) {
            return None;
        }
        let raw = decl_lines[rel];
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if is_comment_only_line(trimmed) {
            interior_out.push(format!("  {trimmed}"));
            continue;
        }
        let line_toks = tokens_by_line.get(&ln_no)?;
        // Must begin with `field:` (`VarId` + `Colon`) and have balanced brackets on this line.
        if line_toks.len() < 3
            || !matches!(line_toks[0].tok, Tok::VarId(_))
            || !matches!(line_toks[1].tok, Tok::Colon)
            || line_brace_delta(Some(line_toks)) != 0
        {
            return None;
        }
        let mut formatted_field = format_line_tokens(raw, line_toks, 2);
        // Ensure trailing comma before any end-of-line `--` comment (if no comment, append `,`).
        if extract_comments(raw).is_empty() {
            if formatted_field.ends_with(';') {
                formatted_field.pop();
                formatted_field.push(',');
            } else if !formatted_field.ends_with(',') {
                formatted_field.push(',');
            }
        }
        interior_out.push(formatted_field);
    }

    if interior_out.is_empty() {
        let head_without_brace = head.strip_suffix('{').unwrap_or(&head).trim_end();
        return Some(format!("{head_without_brace} {{}}"));
    }

    let mut all = Vec::with_capacity(interior_out.len() + 2);
    all.push(head);
    all.extend(interior_out);
    all.push("}".to_string());
    Some(all.join("\n"))
}

// ------------------------------------------------------------ General Declaration & Token Spacing

fn classify_sig_or_fun(toks: Option<&Vec<&Token>>) -> (Option<String>, Option<String>) {
    let Some(ts) = toks else {
        return (None, None);
    };
    let (first, second) = match (ts.first(), ts.get(1)) {
        (Some(a), Some(b)) => (a, b),
        _ => return (None, None),
    };
    // `(op): Type` or `(op) a b = ...`
    if matches!(first.tok, Tok::LParen) {
        if let (Some(op_tok), Some(close_tok), Some(after)) = (ts.get(1), ts.get(2), ts.get(3)) {
            if matches!(close_tok.tok, Tok::RParen) {
                if let Tok::Op(op) = &op_tok.tok {
                    if matches!(after.tok, Tok::Colon) {
                        return (Some(op.clone()), None);
                    } else {
                        return (None, Some(op.clone()));
                    }
                }
            }
        }
        return (None, None);
    }
    if let Tok::VarId(name) = &first.tok {
        if matches!(second.tok, Tok::Colon) {
            return (Some(name.clone()), None);
        }
        if ts.iter().any(|t| matches!(t.tok, Tok::Equals | Tok::Pipe)) {
            return (None, Some(name.clone()));
        }
    }
    (None, None)
}

fn format_general_decl(
    start_idx: usize,
    decl_lines: &[&str],
    tokens_by_line: &HashMap<u32, Vec<&Token>>,
    protected_lines: &BTreeSet<u32>,
) -> String {
    let first_ln = (start_idx + 1) as u32;
    let is_sum_data = tokens_by_line
        .get(&first_ln)
        .and_then(|ts| ts.first())
        .is_some_and(|t| matches!(t.tok, Tok::Data));

    // Trim trailing blank lines at the end of `decl_lines`.
    let end_nonblank = decl_lines
        .iter()
        .rposition(|l| !l.trim().is_empty())
        .map(|p| p + 1)
        .unwrap_or(0);
    let active_lines = &decl_lines[..end_nonblank];

    let mut out: Vec<String> = Vec::with_capacity(active_lines.len());
    let mut prev_was_blank = false;

    for (rel, raw_line) in active_lines.iter().enumerate() {
        let ln_no = (start_idx + rel + 1) as u32;
        if protected_lines.contains(&ln_no) {
            out.push((*raw_line).to_string());
            prev_was_blank = false;
            continue;
        }
        let trimmed_end = raw_line.trim_end_matches([' ', '\t']);
        let trimmed = trimmed_end.trim_start_matches([' ', '\t']);
        if trimmed.is_empty() {
            if !prev_was_blank {
                out.push(String::new());
                prev_was_blank = true;
            }
            continue;
        }
        prev_was_blank = false;

        let orig_indent = trimmed_end.len() - trimmed.len();
        if is_comment_only_line(trimmed) {
            out.push(format!("{}{}", " ".repeat(orig_indent), trimmed));
            continue;
        }

        let Some(line_toks) = tokens_by_line.get(&ln_no) else {
            out.push(trimmed_end.to_string());
            continue;
        };

        let target_indent = if rel == 0 {
            0
        } else if is_sum_data
            && line_toks
                .first()
                .is_some_and(|t| matches!(t.tok, Tok::Pipe))
        {
            2
        } else {
            orig_indent
        };

        out.push(format_line_tokens(trimmed_end, line_toks, target_indent));
    }

    out.join("\n")
}

/// Format a single unprotected line using its exact lexed `Token` sequence,
/// preserving exact literal spellings, end-of-line/inline comments, and all
/// Draft 0.3 lexical tightness distinctions (`Colon` vs `Op(":")`, `QualSlash`
/// vs `Op("/")`, `ProjDot` vs `OpticDot`).
fn format_line_tokens(raw_line: &str, toks: &[&Token], target_indent: usize) -> String {
    if toks.is_empty() {
        return raw_line.trim_end_matches([' ', '\t']).to_string();
    }

    // Map 1-based char column -> byte offset in `raw_line`.
    let mut char_to_byte: Vec<usize> = Vec::with_capacity(raw_line.len() + 2);
    char_to_byte.push(0); // dummy index 0 so 1-based col indexes directly!
    for (byte_idx, _) in raw_line.char_indices() {
        char_to_byte.push(byte_idx);
    }
    char_to_byte.push(raw_line.len());

    let col_byte = |col_1based: u32| -> usize {
        let idx = col_1based as usize;
        char_to_byte
            .get(idx)
            .copied()
            .unwrap_or(raw_line.len())
            .min(raw_line.len())
    };

    let mut out = String::with_capacity(raw_line.len() + 8);
    for _ in 0..target_indent {
        out.push(' ');
    }

    let mut brace_depth = 0isize;
    for (i, tok) in toks.iter().enumerate() {
        let start_b = col_byte(tok.span.col());
        let next_start_b = toks
            .get(i + 1)
            .map(|nt| col_byte(nt.span.col()))
            .unwrap_or(raw_line.len());
        let slice = &raw_line[start_b..next_start_b];
        let (tok_text, gap_after) = split_token_and_gap(slice, &tok.tok);

        if matches!(tok.tok, Tok::LBrace) {
            brace_depth += 1;
        } else if matches!(tok.tok, Tok::RBrace) {
            brace_depth = (brace_depth - 1).max(0);
        }

        out.push_str(tok_text);

        let gap_trimmed = gap_after.trim_matches([' ', '\t']);
        if !gap_trimmed.is_empty() {
            // An inline `{- ... -}` or trailing `-- ...` comment sits in `gap_after`!
            out.push(' ');
            out.push_str(gap_trimmed);
            if i + 1 < toks.len() {
                out.push(' ');
            }
        } else if let Some(next_tok) = toks.get(i + 1) {
            let was_adjacent = gap_after.is_empty();
            if needs_space_between(
                toks.get(i.wrapping_sub(1)).copied(),
                tok,
                next_tok,
                toks.get(i + 2).copied(),
                was_adjacent,
                brace_depth,
            ) {
                out.push(' ');
            }
        }
    }

    out
}

/// Separate the token's own verbatim source slice from any trailing whitespace
/// or comment before the next token on the same line.
fn split_token_and_gap<'a>(slice: &'a str, tok: &Tok) -> (&'a str, &'a str) {
    let bytes = slice.as_bytes();
    let n = bytes.len();
    let len = match tok {
        Tok::StrLit(_) => {
            let mut i = 1usize.min(n);
            while i < n {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(n);
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            i
        }
        Tok::CharLit(_) => scan_char_literal(bytes, 0).unwrap_or_else(|| first_non_ws_len(slice)),
        Tok::Attr { .. } | Tok::InnerAttr { .. } => {
            let mut i = 0usize;
            let mut depth = 0usize;
            while i < n {
                if bytes[i] == b'"' {
                    i += 1;
                    while i < n {
                        if bytes[i] == b'\\' {
                            i = (i + 2).min(n);
                        } else if bytes[i] == b'"' {
                            i += 1;
                            break;
                        } else {
                            i += 1;
                        }
                    }
                    continue;
                }
                if bytes[i] == b'[' {
                    depth += 1;
                } else if bytes[i] == b']' {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        i += 1;
                        break;
                    }
                }
                i += 1;
            }
            i
        }
        Tok::LParen
        | Tok::RParen
        | Tok::LBracket
        | Tok::RBracket
        | Tok::LBrace
        | Tok::RBrace
        | Tok::Comma
        | Tok::Semicolon
        | Tok::Colon
        | Tok::QualSlash
        | Tok::ProjDot
        | Tok::OpticDot
        | Tok::Dot
        | Tok::Bang
        | Tok::At
        | Tok::Equals
        | Tok::Pipe
        | Tok::Dollar
        | Tok::Backslash
        | Tok::Tilde
        | Tok::Underscore => 1.min(n),
        Tok::Arrow | Tok::LArrow | Tok::Darrow | Tok::LQuote | Tok::RQuote | Tok::DotDot
        | Tok::MultZero | Tok::MultOne => 2.min(n),
        Tok::LArrowOpt => 3.min(n),
        Tok::MultAff => 4.min(n),
        Tok::MultMany => 5.min(n),
        Tok::Op(op) => op.len().min(n),
        Tok::VarId(w) | Tok::ConId(w) => w.len().min(n),
        Tok::SymLit(w) => (1 + w.len()).min(n),
        Tok::TypeNameLit(w) => (2 + w.len()).min(n),
        _ => first_non_ws_len(slice),
    };
    (&slice[..len], &slice[len..])
}

fn first_non_ws_len(slice: &str) -> usize {
    let bytes = slice.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b' ' || b == b'\t' {
            break;
        }
        if b == b'-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' && !prev_is_symbol(bytes, i) {
            break;
        }
        if b == b'{' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            break;
        }
        i += 1;
    }
    i
}

fn needs_space_between(
    prev_opt: Option<&Token>,
    curr: &Token,
    next: &Token,
    after_next: Option<&Token>,
    was_adjacent: bool,
    brace_depth: isize,
) -> bool {
    use Tok::*;

    // 1. Lexical tightness primitives: NEVER insert spaces where tightness changes token class!
    if matches!(curr.tok, QualSlash | ProjDot | OpticDot)
        || matches!(next.tok, QualSlash | ProjDot | Dot | Colon | Comma | Semicolon)
    {
        return false;
    }

    // 2. Macro invocation `name!(...)`, visible type application `@Type`, tight indexing `a[i]`
    if was_adjacent && matches!(next.tok, Bang) {
        return false;
    }
    if was_adjacent && matches!(curr.tok, Bang | At | Tilde | DotDot) {
        return false;
    }
    if was_adjacent && matches!(curr.tok, Backslash) {
        // `\x -> x` lambda binder is tight after `\`!
        return false;
    }
    if matches!(curr.tok, Backslash) {
        return false;
    }

    // 3. Parenthesized operator or keyword name `(<>)`, `($)`, `(in)`: tight inside `(...)`!
    if matches!(curr.tok, LParen)
        && matches!(next.tok, Op(_) | Dollar)
        && after_next.is_some_and(|t| matches!(t.tok, RParen))
    {
        return false;
    }
    if matches!(next.tok, RParen)
        && matches!(curr.tok, Op(_) | Dollar)
        && prev_opt.is_some_and(|t| matches!(t.tok, LParen))
    {
        return false;
    }

    // 4. Opening / closing brackets & parens & quotes
    if matches!(curr.tok, LParen | LBracket) {
        return false;
    }
    if matches!(next.tok, RParen | RBracket) {
        return false;
    }
    if was_adjacent && matches!(next.tok, LParen | LBracket) && matches!(curr.tok, OpticDot | ProjDot) {
        return false;
    }
    // `$ (` splice `$(e)` when lexed as Dollar + LParen or tight `[| e |]`
    if was_adjacent && matches!(curr.tok, Dollar) && matches!(next.tok, LParen) {
        return false;
    }
    if matches!(curr.tok, LBrace) && matches!(next.tok, RBrace) {
        return false; // `{}`
    }
    if matches!(curr.tok, LQuote) {
        return !matches!(next.tok, RQuote);
    }
    if matches!(next.tok, RQuote) {
        return true;
    }

    // 5. Braces `{ a = 1, b = 2 }` / `{ x: T | P }`: single space inside non-empty braces,
    // EXCEPT implicit-type parameter braces `{a}` / `{a: Type}` in `forall` / type binders if originally tight!
    if matches!(curr.tok, LBrace) {
        if was_adjacent && brace_depth >= 1 && is_tight_implicit_brace(next, after_next) {
            return false;
        }
        return true;
    }
    if matches!(next.tok, RBrace) {
        if was_adjacent {
            return false;
        }
        return true;
    }

    // 6. Prefix unary minus `-x` or `-1` when originally adjacent and in prefix position
    if was_adjacent
        && matches!(&curr.tok, Op(s) if s == "-")
        && is_prefix_position(prev_opt)
    {
        return false;
    }

    // 7. Everything else (`=`, `->`, `=>`, `<-`, `:`, binary ops, args, after `:`, after `,`) gets 1 space!
    let _ = brace_depth;
    true
}

fn is_tight_implicit_brace(next: &Token, after_next: Option<&Token>) -> bool {
    matches!(next.tok, Tok::VarId(_))
        && after_next.is_some_and(|t| matches!(t.tok, Tok::RBrace | Tok::Colon))
}

fn is_prefix_position(prev_opt: Option<&Token>) -> bool {
    let Some(prev) = prev_opt else {
        return true;
    };
    matches!(
        prev.tok,
        Tok::LParen
            | Tok::LBracket
            | Tok::LBrace
            | Tok::Comma
            | Tok::Semicolon
            | Tok::Equals
            | Tok::Arrow
            | Tok::LArrow
            | Tok::LArrowOpt
            | Tok::Darrow
            | Tok::Colon
            | Tok::Pipe
            | Tok::Dollar
            | Tok::Op(_)
            | Tok::Return
            | Tok::If
            | Tok::Then
            | Tok::Else
            | Tok::Of
            | Tok::In
    )
}

// ------------------------------------------------------------ Chunk Assembly

fn assemble_chunks(chunks: &[TopChunk]) -> String {
    if chunks.is_empty() {
        return String::new();
    }

    // First, coalesce contiguous `ImportItem`s (where intermediate `blank_lines_before == 0`)
    // into sorted, deduplicated import paragraphs!
    #[derive(Debug)]
    enum Block {
        Verbatim { text: String, blanks: usize },
        InnerAttr { text: String },
        Comment { text: String, is_banner: bool, blanks: usize },
        ImportParagraph { lines: Vec<String> },
        Export { text: String, banner_blanks: usize },
        Record { text: String, banner_blanks: usize },
        Decl {
            sig_name: Option<String>,
            fun_name: Option<String>,
            has_leading_meta: bool,
            banner_blanks: usize,
            text: String,
        },
    }

    let mut blocks: Vec<Block> = Vec::new();
    let mut idx = 0usize;
    while idx < chunks.len() {
        if let ChunkKind::ImportItem(_) = &chunks[idx].kind {
            let mut para: Vec<FormattedImport> = Vec::new();
            while idx < chunks.len() {
                if let ChunkKind::ImportItem(fi) = &chunks[idx].kind {
                    if !para.is_empty() && chunks[idx].blank_lines_before > 0 {
                        break;
                    }
                    para.push(fi.clone());
                    idx += 1;
                } else {
                    break;
                }
            }
            para.sort_by(|a, b| a.sort_key.cmp(&b.sort_key));
            let mut seen_rendered: BTreeSet<String> = BTreeSet::new();
            let mut lines: Vec<String> = Vec::new();
            for item in para {
                if item.leading.is_empty() && !seen_rendered.insert(item.rendered.clone()) {
                    continue;
                }
                seen_rendered.insert(item.rendered.clone());
                lines.extend(item.leading);
                lines.push(item.rendered);
            }
            blocks.push(Block::ImportParagraph { lines });
            continue;
        }

        let ch = &chunks[idx];
        match &ch.kind {
            ChunkKind::Verbatim(t) => blocks.push(Block::Verbatim {
                text: t.clone(),
                blanks: ch.blank_lines_before,
            }),
            ChunkKind::InnerAttr(t) => blocks.push(Block::InnerAttr { text: t.clone() }),
            ChunkKind::StandaloneComment { text, is_banner } => blocks.push(Block::Comment {
                text: text.clone(),
                is_banner: *is_banner,
                blanks: ch.blank_lines_before,
            }),
            ChunkKind::ExportDecl { leading, formatted } => {
                let banner_blanks = if leading
                    .first()
                    .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="))
                {
                    ch.blank_lines_before
                } else {
                    0
                };
                let mut parts = leading.clone();
                parts.push(formatted.clone());
                blocks.push(Block::Export {
                    text: parts.join("\n"),
                    banner_blanks,
                });
            }
            ChunkKind::RecordDecl { leading, formatted } => {
                let banner_blanks = if leading
                    .first()
                    .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="))
                {
                    ch.blank_lines_before
                } else {
                    0
                };
                let mut parts = leading.clone();
                parts.push(formatted.clone());
                blocks.push(Block::Record {
                    text: parts.join("\n"),
                    banner_blanks,
                });
            }
            ChunkKind::DeclBlock {
                leading,
                sig_name,
                fun_name,
                body,
            } => {
                let has_leading_meta = !leading.is_empty();
                let banner_blanks = if leading
                    .first()
                    .is_some_and(|l| l.starts_with("-- ---") || l.starts_with("-- ==="))
                {
                    ch.blank_lines_before
                } else {
                    0
                };
                let mut parts = leading.clone();
                parts.push(body.clone());
                blocks.push(Block::Decl {
                    sig_name: sig_name.clone(),
                    fun_name: fun_name.clone(),
                    has_leading_meta,
                    banner_blanks,
                    text: parts.join("\n"),
                });
            }
            ChunkKind::ImportItem(_) => unreachable!(),
        }
        idx += 1;
    }

    let mut out = String::new();
    for (i, blk) in blocks.iter().enumerate() {
        if i > 0 {
            let prev = &blocks[i - 1];
            let blank_count = match (prev, blk) {
                // Consecutive `#![...]` inner attributes stay adjacent.
                (Block::InnerAttr { .. }, Block::InnerAttr { .. }) => 0,
                // Signature directly followed by its own equation(s) (`foo: T` + `foo x = ...`),
                // or multiple consecutive clauses of the same function (`foo 0 = ...` + `foo n = ...`).
                (
                    Block::Decl {
                        sig_name: Some(sn), ..
                    },
                    Block::Decl {
                        fun_name: Some(fnm),
                        has_leading_meta: false,
                        ..
                    },
                ) if sn == fnm => 0,
                (
                    Block::Decl {
                        fun_name: Some(f1), ..
                    },
                    Block::Decl {
                        fun_name: Some(f2),
                        has_leading_meta: false,
                        ..
                    },
                ) if f1 == f2 => 0,
                // Preserve 2 blank lines before `-- ---` section banners when originally `>= 2`.
                (
                    _,
                    Block::Comment {
                        is_banner: true,
                        blanks,
                        ..
                    },
                ) if *blanks >= 2 => 2,
                (_, Block::Export { banner_blanks, .. }) if *banner_blanks >= 2 => 2,
                (_, Block::Record { banner_blanks, .. }) if *banner_blanks >= 2 => 2,
                (_, Block::Decl { banner_blanks, .. }) if *banner_blanks >= 2 => 2,
                // Verbatim block immediately attached (0 blanks) stays attached if 0 blanks, else 1.
                (_, Block::Verbatim { blanks: 0, .. }) => 0,
                // Default canonical Draft 0.3 top-level rhythm: 1 blank line!
                _ => 1,
            };
            for _ in 0..=blank_count {
                out.push('\n');
            }
        }

        match blk {
            Block::Verbatim { text, .. }
            | Block::InnerAttr { text }
            | Block::Comment { text, .. }
            | Block::Export { text, .. }
            | Block::Record { text, .. }
            | Block::Decl { text, .. } => out.push_str(text),
            Block::ImportParagraph { lines } => out.push_str(&lines.join("\n")),
        }
    }

    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}
