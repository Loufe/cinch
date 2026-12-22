//! Pillar 3 (`idiom/*`): Wholesale upstream HLint 19 AST passes + algebraic/stdlib
//! & Mercury MWB rules adapted to Cinch's strict, effectful, `%1`-linear, and
//! `NaN`-aware semantics (`design/hlint-catalog.md`).
//!
//! Explicitly honors `[lints.style]` (`application_chains`, `point_free`,
//! `prefer_explicit_case`, `allow_single_line_do`) and excludes deferred
//! `Hint.Stutter` (`type-qualifier-stutter`) and `acronym-casing`.

use crate::ast;
use crate::lexer::Span;
use crate::lint::perf::visit_terms;
use crate::lint::{term_var_spelling, walk_term_calls_and_max_line, LintContext, LintFinding, LintFix, LintUnit};
use crate::lint_baseline::{AppChainStyle, LintSeverity, PointFreeStyle, StyleConfig};
use crate::picture::FixPolicy;
use std::collections::{BTreeSet, HashMap};

pub fn check_hlint(ctx: &LintContext) -> Vec<LintFinding> {
    let mut out = Vec::new();
    for u in &ctx.units {
        check_imports_and_exports(u, &mut out);
        check_newtypes(ctx, u, &mut out);
        check_module_decls_hlint(ctx, u, &u.ast.decls, &mut out);
    }
    out
}

/// `Hint.Import` + `Hint.Export`: duplicate imports, redundant `import a/b as b`,
/// unused explicit imported items, and duplicate export items.
fn check_imports_and_exports(u: &LintUnit, out: &mut Vec<LintFinding>) {
    let mut used_tokens = BTreeSet::new();
    collect_used_identifiers_in_module(u, &mut used_tokens);

    let mut seen_unfiltered_imports: HashMap<String, Span> = HashMap::new();
    for imp in &u.ast.imports {
        let path_str = imp.path.parts().join("/");
        if imp.members.is_empty() && imp.hidden.is_empty() && imp.alias.is_none() && imp.args.is_empty() {
            if seen_unfiltered_imports.insert(path_str.clone(), imp.span).is_some() {
                out.push(LintFinding {
                    code: "idiom/duplicate-import".to_string(),
                    pack: "idiom".to_string(),
                    severity: LintSeverity::Warning,
                    policy: FixPolicy::SafeAuto,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: imp.span,
                    key: format!("{}::dup-import({path_str})", u.module_name),
                    message: format!("duplicate `import {path_str}`"),
                    guidance: "merge or remove the duplicate import line".to_string(),
                    picture: None,
                    fix: None,
                });
            }
        }
        for mem in &imp.members {
            let bound = mem.as_name.as_ref().unwrap_or(&mem.name);
            let clean = bound.text.trim_matches(|c| c == '(' || c == ')');
            // Skip uppercase types (whose constructors may be used implicitly) and operators
            // unless clearly unreferenced in token text.
            let is_val = clean.chars().next().is_some_and(|c| c.is_ascii_lowercase());
            if is_val && !used_tokens.contains(clean) && !u.source.contains(&format!("export {}", clean)) {
                out.push(LintFinding {
                    code: "idiom/unused-import".to_string(),
                    pack: "idiom".to_string(),
                    severity: LintSeverity::Warning,
                    policy: FixPolicy::Suggested,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: bound.span,
                    key: format!("{}::unused-import({path_str}::{clean})", u.module_name),
                    message: format!("imported binding `{clean}` from `{path_str}` is never used"),
                    guidance: "remove unused import item (`cinch fix imports`)".to_string(),
                    picture: None,
                    fix: None,
                });
            }
        }
    }

    // `Hint.Export`: duplicate export items.
    let mut seen_exports = BTreeSet::new();
    for d in &u.ast.decls {
        if let ast::Decl::Export(exp) = d {
            for item in &exp.items {
                let (label, sp) = match item {
                    ast::ExportItem::Name(n) => (n.text.clone(), n.span),
                    ast::ExportItem::Member(cp) => (cp.parts().join("/"), cp.span()),
                    ast::ExportItem::Full(cp) => (format!("{} (..)", cp.parts().join("/")), cp.span()),
                    ast::ExportItem::Module(mp) => (format!("module {}", mp.parts().join("/")), mp.span()),
                };
                if !seen_exports.insert(label.clone()) {
                    out.push(LintFinding {
                        code: "idiom/duplicate-export".to_string(),
                        pack: "idiom".to_string(),
                        severity: LintSeverity::Warning,
                        policy: FixPolicy::SafeAuto,
                        file: u.display_file.clone(),
                        module: u.module_name.clone(),
                        span: sp,
                        key: format!("{}::dup-export({label})", u.module_name),
                        message: format!("duplicate export item `{label}`"),
                        guidance: "list each exported item once".to_string(),
                        picture: None,
                        fix: None,
                    });
                }
            }
        }
    }
}

fn collect_used_identifiers_in_module(u: &LintUnit, used: &mut BTreeSet<String>) {
    let mut max_ln = 0;
    fn walk_decls(decls: &[ast::Decl], used: &mut BTreeSet<String>, max_ln: &mut u32) {
        for d in decls {
            match d {
                ast::Decl::Attributed { attrs, inner } => {
                    for a in attrs {
                        used.insert(a.name());
                    }
                    walk_decls(std::slice::from_ref(inner), used, max_ln);
                }
                ast::Decl::Equation { eq, .. } => {
                    walk_term_calls_and_max_line(&eq.body, used, max_ln);
                    for ld in &eq.locals {
                        if let ast::LocalDecl::Eq { body, .. }
                        | ast::LocalDecl::Bind { body, .. }
                        | ast::LocalDecl::Lazy { body, .. } = ld
                        {
                            walk_term_calls_and_max_line(body, used, max_ln);
                        }
                    }
                }
                ast::Decl::Instance(inst) => {
                    for eq in &inst.methods {
                        walk_term_calls_and_max_line(&eq.body, used, max_ln);
                    }
                }
                ast::Decl::Meta(md) => {
                    let dbg = format!("{md:?}");
                    for word in dbg.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_') {
                        if !word.is_empty() {
                            used.insert(word.to_string());
                        }
                    }
                }
                ast::Decl::Export(exp) => {
                    for item in &exp.items {
                        if let ast::ExportItem::Name(n) = item {
                            used.insert(n.text.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    walk_decls(&u.ast.decls, used, &mut max_ln);
}

/// `Hint.NewType`: single-field record without `#[repr(transparent)]` or DTO derivation.
fn check_newtypes(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    for rec in ctx.records.values() {
        if rec.owner_module == u.module_name && rec.is_single_field_unannotated {
            out.push(LintFinding {
                code: "idiom/single-field-record".to_string(),
                pack: "idiom".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Suggested,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: rec.span,
                key: format!("{}::{}", u.module_name, rec.type_name),
                message: format!(
                    "single-field wrapper record `{}` carries boxed record layout unless marked transparent",
                    rec.type_name
                ),
                guidance: "add `#[repr(transparent)]` (zero-overhead unboxed newtype representation)"
                    .to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

fn check_module_decls_hlint(
    ctx: &LintContext,
    u: &LintUnit,
    decls: &[ast::Decl],
    out: &mut Vec<LintFinding>,
) {
    let mod_tail = u.module_name.rsplit('/').next().unwrap_or(&u.module_name);
    for d in decls {
        match d {
            ast::Decl::Attributed { inner, .. } => {
                check_module_decls_hlint(ctx, u, std::slice::from_ref(inner), out);
            }
            ast::Decl::Foreign(f) => {
                let _ = f; // FFI bindings may mirror C symbol conventions
            }
            ast::Decl::Data(data) => {
                check_type_naming(u, &data.name.text, data.span, out);
            }
            ast::Decl::Equation { eq, .. } => {
                let fname = &eq.name.text;
                let qual = format!("{}::{fname}", u.module_name);
                let fn_sum = ctx.functions.get(&qual);
                let has_float = fn_sum.is_some_and(|s| s.has_float_sig);
                let has_linear = fn_sum.is_some_and(|s| s.has_linear_param);
                let is_test = u.module_name.contains("test") || u.display_file.contains("tests/");

                check_value_naming(u, mod_tail, fname, eq.span, out);
                check_list_rec_pattern(u, fname, &eq.pats, &eq.body, eq.span, out);
                check_nesting_smell(u, fname, &eq.body, 0, out);

                visit_terms(&eq.body, &mut |term| {
                    check_expr_hlint(
                        u,
                        fname,
                        term,
                        &ctx.config.style,
                        has_float,
                        has_linear,
                        is_test,
                        out,
                    );
                });
            }
            _ => {}
        }
    }
}

/// `Hint.Naming`: `kebab-case` values vs `snake_case`/`camelCase`, `PascalCase` types,
/// and `idiom/type-prefixed-name` (e.g. `option-map` in `data/option`, retiring `naming_audit.py`).
/// Explicitly excludes `type-qualifier-stutter` and `acronym-casing`!
fn check_value_naming(
    u: &LintUnit,
    mod_tail: &str,
    fname: &str,
    span: Span,
    out: &mut Vec<LintFinding>,
) {
    if fname.starts_with('_') || !fname.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        return;
    }
    if fname.contains('_') {
        let suggested = fname.replace('_', "-");
        out.push(LintFinding {
            code: "idiom/naming-convention".to_string(),
            pack: "idiom".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Suggested,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span,
            key: format!("{}::{fname}", u.module_name),
            message: format!("function `{fname}` uses `snake_case`; Cinch values use `kebab-case`"),
            guidance: format!("rename `{fname}` to `{suggested}` (`cinch fix rename`)"),
            picture: None,
            fix: None,
        });
    } else if fname.chars().any(|c| c.is_ascii_uppercase()) && !fname.contains('-') {
        out.push(LintFinding {
            code: "idiom/naming-convention".to_string(),
            pack: "idiom".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Suggested,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span,
            key: format!("{}::{fname}", u.module_name),
            message: format!("function `{fname}` uses `camelCase`; Cinch values use `kebab-case`"),
            guidance: "use lowercase `kebab-case` for value bindings".to_string(),
            picture: None,
            fix: None,
        });
    }

    // `idiom/type-prefixed-name`: in `data/option` (mod_tail = `option`), defining
    // `option-map` instead of `map` (callers write `option/map`).
    if mod_tail.len() >= 3
        && !matches!(mod_tail, "main" | "Main" | "cli" | "test" | "tests")
        && fname.starts_with(&format!("{mod_tail}-"))
    {
        let stripped = &fname[mod_tail.len() + 1..];
        if !stripped.is_empty() && stripped.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
            out.push(LintFinding {
                code: "idiom/type-prefixed-name".to_string(),
                pack: "idiom".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Suggested,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span,
                key: format!("{}::{fname}", u.module_name),
                message: format!(
                    "`{fname}` stutters its owning module `{}` (callers qualify as `{mod_tail}/{stripped}`)",
                    u.module_name
                ),
                guidance: format!(
                    "prefer unprefixed `{stripped}` inside `{}` and rely on qualified imports",
                    u.module_name
                ),
                picture: None,
                fix: None,
            });
        }
    }
}

fn check_type_naming(u: &LintUnit, tname: &str, span: Span, out: &mut Vec<LintFinding>) {
    if tname.contains('-') || tname.contains('_') {
        out.push(LintFinding {
            code: "idiom/naming-convention".to_string(),
            pack: "idiom".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Suggested,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span,
            key: format!("{}::type({tname})", u.module_name),
            message: format!("type `{tname}` should use `PascalCase` without hyphens or underscores"),
            guidance: "use `PascalCase` for types, constructors, signatures, and effects".to_string(),
            picture: None,
            fix: None,
        });
    }
}

/// `Hint.ListRec`: detects direct `case xs of [] -> []; x : rest -> f x : fname rest` -> `map`.
fn check_list_rec_pattern(
    u: &LintUnit,
    fname: &str,
    _pats: &[ast::Pat],
    body: &ast::Term,
    span: Span,
    out: &mut Vec<LintFinding>,
) {
    let ast::Term::Case(_, alts, _) = body else {
        return;
    };
    if alts.len() != 2 {
        return;
    }
    let (Some(a0), Some(a1)) = (alts[0].as_arm(), alts[1].as_arm()) else {
        return;
    };
    let is_nil_to_nil = matches!(&a0.pat, ast::Pat::List(v, _) if v.is_empty())
        && matches!(&a0.body, ast::Term::List(v, _) if v.is_empty());
    if !is_nil_to_nil {
        return;
    }
    if let ast::Pat::Cons(_, tail_pat, _) = &a1.pat {
        if let ast::Pat::Var(tail_var, _) = tail_pat.as_ref() {
            if let ast::Term::Infix(terms, ops, _) = &a1.body {
                if terms.len() == 2 && ops.len() == 1 && ops[0].text == ":" {
                    if let ast::Term::App(rec_fn, rec_args, _) = &terms[1] {
                        if term_var_spelling(rec_fn).as_deref() == Some(fname)
                            && rec_args
                                .last()
                                .and_then(term_var_spelling)
                                .as_deref()
                                == Some(tail_var.text.as_str())
                        {
                            out.push(LintFinding {
                                code: "idiom/use-map".to_string(),
                                pack: "idiom".to_string(),
                                severity: LintSeverity::Hint,
                                policy: FixPolicy::Suggested,
                                file: u.display_file.clone(),
                                module: u.module_name.clone(),
                                span,
                                key: format!("{}::{fname}::list-rec-map", u.module_name),
                                message: format!(
                                    "explicit recursive list traversal `{fname}` can be expressed via `list/map`"
                                ),
                                guidance: "replace manual `[]` / `x : xs` recursion with `list/map`"
                                    .to_string(),
                                picture: None,
                                fix: None,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// `Hint.Smell`: deeply nested control flow (`> 4` nested `case` / `if` levels).
fn check_nesting_smell(
    u: &LintUnit,
    fname: &str,
    term: &ast::Term,
    depth: usize,
    out: &mut Vec<LintFinding>,
) {
    match term {
        ast::Term::Case(s, alts, sp) => {
            let next = depth + 1;
            if next == 5 {
                out.push(LintFinding {
                    code: "idiom/deeply-nested-control".to_string(),
                    pack: "idiom".to_string(),
                    severity: LintSeverity::Hint,
                    policy: FixPolicy::Architectural,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: *sp,
                    key: format!("{}::{fname}::deep-nesting", u.module_name),
                    message: format!(
                        "`{fname}` nests `case`/`if` branches 5+ levels deep"
                    ),
                    guidance: "flatten with `do` (`OptionSequencing`/`ResultSequencing`), pattern guards, or named helper functions".to_string(),
                    picture: None,
                    fix: None,
                });
                return;
            }
            check_nesting_smell(u, fname, s, depth, out);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    check_nesting_smell(u, fname, &arm.body, next, out);
                }
            }
        }
        ast::Term::If { cond, then, els, span, .. } => {
            let next = depth + 1;
            if next == 5 {
                out.push(LintFinding {
                    code: "idiom/deeply-nested-control".to_string(),
                    pack: "idiom".to_string(),
                    severity: LintSeverity::Hint,
                    policy: FixPolicy::Architectural,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: *span,
                    key: format!("{}::{fname}::deep-nesting", u.module_name),
                    message: format!("`{fname}` nests `if`/`case` branches 5+ levels deep"),
                    guidance: "use `case` with guards or `do` sequencing instead of sprawling `if-else` ladders".to_string(),
                    picture: None,
                    fix: None,
                });
                return;
            }
            check_nesting_smell(u, fname, cond, depth, out);
            check_nesting_smell(u, fname, then, next, out);
            check_nesting_smell(u, fname, els, next, out);
        }
        ast::Term::Lam(_, b, _) => check_nesting_smell(u, fname, b, depth, out),
        ast::Term::Let(decls, body, _) | ast::Term::Letrec(decls, body, _) => {
            for ld in decls {
                match ld {
                    ast::LocalDecl::Eq { body: b, .. }
                    | ast::LocalDecl::Bind { body: b, .. }
                    | ast::LocalDecl::Lazy { body: b, .. } => {
                        check_nesting_smell(u, fname, b, depth, out);
                    }
                    ast::LocalDecl::Sig { .. } => {}
                }
            }
            check_nesting_smell(u, fname, body, depth, out);
        }
        _ => {}
    }
}

/// Core expression-level HLint passes (`Lambda`, `Monad`, `Match`, `List`, `Monoid`,
/// `Duplicate`, `Pattern`, `Tuple`, `Unsafe`, `Foldable`, `Bool`, `Ord`, `Option`, `Style`).
#[allow(clippy::too_many_arguments)]
fn check_expr_hlint(
    u: &LintUnit,
    fname: &str,
    term: &ast::Term,
    style: &StyleConfig,
    has_float: bool,
    has_linear: bool,
    is_test: bool,
    out: &mut Vec<LintFinding>,
) {
    match term {
        // --- `Hint.Lambda`: `\x -> x` -> `id`, `\x -> f x` -> `f`, `\_ -> c` -> `const c` (pure!)
        ast::Term::Lam(pats, body, sp) if pats.len() == 1 && !has_linear => {
            match &pats[0] {
                ast::Pat::Var(v, _) => {
                    if term_var_spelling(body).as_deref() == Some(v.text.as_str()) {
                        emit_idiom(
                            u,
                            fname,
                            "idiom/identity-lambda",
                            FixPolicy::SafeAuto,
                            *sp,
                            format!("`\\{} -> {}` is `id`", v.text, v.text),
                            "replace with `id`",
                            line_snippet_fix(u, *sp, "id", "replace identity lambda with `id`"),
                            out,
                        );
                    } else if style.point_free != PointFreeStyle::Off {
                        if let ast::Term::App(fn_head, args, _) = body.as_ref() {
                            if let Some((last_arg, prefix)) = args.split_last() {
                                if term_var_spelling(last_arg).as_deref() == Some(v.text.as_str())
                                    && is_syntactically_pure(fn_head)
                                    && prefix.iter().all(is_syntactically_pure)
                                    && !term_mentions_var(fn_head, &v.text)
                                    && !prefix.iter().any(|p| term_mentions_var(p, &v.text))
                                {
                                    let repl = render_simple_app(fn_head, prefix);
                                    if let Some(repl_txt) = repl {
                                        emit_idiom(
                                            u,
                                            fname,
                                            "idiom/eta-reduce",
                                            FixPolicy::SafeAuto,
                                            *sp,
                                            format!("eta-reducible lambda `\\{} -> {repl_txt} {}`", v.text, v.text),
                                            &format!("simplify to `{repl_txt}`"),
                                            line_snippet_fix(u, *sp, &repl_txt, "eta-reduce lambda"),
                                            out,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                ast::Pat::Wild(_) if style.point_free == PointFreeStyle::Aggressive => {
                    // STRICTNESS GUARD: `\_ -> expr` -> `const expr` ONLY when `expr` is syntactically pure!
                    if is_atomic_pure_literal_or_var(body) {
                        if let Some(b_txt) = render_atomic_term(body) {
                            let repl = format!("const {b_txt}");
                            emit_idiom(
                                u,
                                fname,
                                "idiom/const-lambda",
                                FixPolicy::Suggested,
                                *sp,
                                format!("`\\_ -> {b_txt}` can be written `const {b_txt}`"),
                                &format!("use `{repl}`"),
                                line_snippet_fix(u, *sp, &repl, "use `const`"),
                                out,
                            );
                        }
                    }
                }
                _ => {}
            }
        }

        // --- `Hint.Monad`: `do e` (single stmt), `do x <- m; pure x` -> `m`, `do x <- m; pure (f x)` -> `f <$> m`
        ast::Term::Do { stmts, span, .. } => {
            if stmts.len() == 1 && !style.allow_single_line_do {
                if let ast::DoStmt::Expr { term: inner, .. } = &stmts[0] {
                    let _ = inner;
                    emit_idiom(
                        u,
                        fname,
                        "idiom/redundant-do",
                        FixPolicy::SafeAuto,
                        *span,
                        "single-expression `do` block requires no sequencing".to_string(),
                        "unwrap the `do` keyword",
                        None,
                        out,
                    );
                }
            }
            if stmts.len() >= 2 {
                if let (
                    Some(ast::DoStmt::Bind {
                        pat: ast::Pat::Var(v, _),
                        term: m_term,
                        fallible: false,
                        ..
                    }),
                    Some(ast::DoStmt::Expr { term: last_expr, .. }),
                ) = (stmts.get(stmts.len() - 2), stmts.last())
                {
                    if let ast::Term::App(head, args, _) = last_expr {
                        let is_pure = term_var_spelling(head).is_some_and(|n| {
                            matches!(n.rsplit('/').next().unwrap_or(&n), "pure" | "return")
                        });
                        if is_pure && args.len() == 1 {
                            if term_var_spelling(&args[0]).as_deref() == Some(v.text.as_str()) {
                                let m_txt = render_atomic_term(m_term).unwrap_or_else(|| "m".into());
                                emit_idiom(
                                    u,
                                    fname,
                                    "idiom/redundant-return",
                                    FixPolicy::SafeAuto,
                                    *span,
                                    format!("`{} <- {m_txt}; pure {}` is redundant monadic identity", v.text, v.text),
                                    &format!("end the `do` block directly with `{m_txt}`"),
                                    None,
                                    out,
                                );
                            } else if stmts.len() == 2 {
                                if let ast::Term::App(f_head, f_args, _) = &args[0] {
                                    if f_args.len() == 1
                                        && term_var_spelling(&f_args[0]).as_deref()
                                            == Some(v.text.as_str())
                                        && !term_mentions_var(f_head, &v.text)
                                    {
                                        if let (Some(ft), Some(mt)) =
                                            (render_atomic_term(f_head), render_atomic_term(m_term))
                                        {
                                            emit_idiom(
                                                u,
                                                fname,
                                                "idiom/use-fmap",
                                                FixPolicy::Suggested,
                                                *span,
                                                format!("`do {} <- {mt}; pure ({ft} {})` is `{ft} <$> {mt}`", v.text, v.text),
                                                &format!("simplify to `{ft} <$> {mt}`"),
                                                None,
                                                out,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // --- `Hint.Match` & `Hint.Duplicate`: `if c then True else False` -> `c`, `if c then x else x` -> `x`
        ast::Term::If {
            cond,
            then,
            els,
            span,
            ..
        } => {
            match (term_bool_lit(then), term_bool_lit(els)) {
                (Some(true), Some(false)) => {
                    let c_txt = render_atomic_term(cond);
                    let fix = c_txt.as_deref().and_then(|c| {
                        let tgt = format!("if {c} then True else False");
                        exact_target_fix(u, *span, &tgt, c, "remove redundant `if ... then True else False`")
                    });
                    emit_idiom(
                        u,
                        fname,
                        "idiom/if-to-bool",
                        FixPolicy::SafeAuto,
                        *span,
                        "`if c then True else False` simplifies to `c`".to_string(),
                        "use the boolean condition directly",
                        fix,
                        out,
                    );
                }
                (Some(false), Some(true)) => {
                    let c_txt = render_atomic_term(cond);
                    let fix = c_txt.as_deref().and_then(|c| {
                        let tgt = format!("if {c} then False else True");
                        let repl = format!("not {c}");
                        exact_target_fix(u, *span, &tgt, &repl, "replace with `not`")
                    });
                    emit_idiom(
                        u,
                        fname,
                        "idiom/if-to-bool",
                        FixPolicy::SafeAuto,
                        *span,
                        "`if c then False else True` simplifies to `not c`".to_string(),
                        "replace with `not c`",
                        fix,
                        out,
                    );
                }
                (Some(true), None) => {
                    emit_idiom(
                        u,
                        fname,
                        "idiom/if-to-bool",
                        FixPolicy::SafeAuto,
                        *span,
                        "`if c then True else b` simplifies to `c || b`".to_string(),
                        "replace with `c || b`",
                        None,
                        out,
                    );
                }
                (None, Some(false)) => {
                    emit_idiom(
                        u,
                        fname,
                        "idiom/if-to-bool",
                        FixPolicy::SafeAuto,
                        *span,
                        "`if c then a else False` simplifies to `c && a`".to_string(),
                        "replace with `c && a`",
                        None,
                        out,
                    );
                }
                _ => {
                    if let (Some(t1), Some(t2)) = (render_atomic_term(then), render_atomic_term(els)) {
                        if t1 == t2 && is_syntactically_pure(cond) {
                            emit_idiom(
                                u,
                                fname,
                                "idiom/duplicate-branch",
                                FixPolicy::Suggested,
                                *span,
                                format!("both branches of `if` evaluate to identical `{t1}`"),
                                "collapse duplicate branches or inspect for copy-paste bug",
                                None,
                                out,
                            );
                        }
                    }
                }
            }
        }

        // --- `Hint.Pattern` & `Hint.Match`: `case` over `Bool` (respecting `prefer_explicit_case`),
        //     `| True ->` guard, `case x of _ -> body` (when `x` pure).
        ast::Term::Case(scrut, alts, sp) => {
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    if let Some(g) = &arm.guard {
                        if term_bool_lit(g) == Some(true) {
                            emit_idiom(
                                u,
                                fname,
                                "idiom/redundant-pattern-guard",
                                FixPolicy::SafeAuto,
                                arm.span,
                                "pattern guard `| True` is always satisfied".to_string(),
                                "remove `| True`",
                                None,
                                out,
                            );
                        }
                    }
                }
            }
            if alts.len() == 1 {
                if let Some(arm) = alts[0].as_arm() {
                    if matches!(arm.pat, ast::Pat::Wild(_))
                        && arm.guard.is_none()
                        && is_syntactically_pure(scrut)
                    {
                        emit_idiom(
                            u,
                            fname,
                            "idiom/redundant-case",
                            FixPolicy::Suggested,
                            *sp,
                            "`case` with a single wildcard `_ ->` arm over a pure scrutinee is redundant"
                                .to_string(),
                            "evaluate the arm body directly",
                            None,
                            out,
                        );
                    }
                }
            }
            if !style.prefer_explicit_case && alts.len() == 2 {
                if let (Some(a0), Some(a1)) = (alts[0].as_arm(), alts[1].as_arm()) {
                    let is_bool_case = (pat_is_ctor(&a0.pat, "True") && pat_is_ctor(&a1.pat, "False"))
                        || (pat_is_ctor(&a0.pat, "False") && pat_is_ctor(&a1.pat, "True"));
                    if is_bool_case && a0.guard.is_none() && a1.guard.is_none() {
                        emit_idiom(
                            u,
                            fname,
                            "idiom/case-bool",
                            FixPolicy::Suggested,
                            *sp,
                            "`case` over `True`/`False` can be written `if ... then ... else ...`"
                                .to_string(),
                            "use `if` (or set `prefer_explicit_case = true` in `[lints.style]`)",
                            None,
                            out,
                        );
                    }
                }
            }
        }

        // --- Infix algebraic, list, monoid, bool, ord, and house-style `|>` vs `$` rules!
        ast::Term::Infix(terms, ops, sp) => {
            check_infix_hlint(u, fname, terms, ops, *sp, style, has_float, out);
        }

        // --- Function application algebraic, foldable, bool, tuple, text, option, and unsafe rules!
        ast::Term::App(head, args, sp) => {
            check_app_hlint(u, fname, head, args, *sp, has_float, has_linear, is_test, out);
        }

        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn check_infix_hlint(
    u: &LintUnit,
    fname: &str,
    terms: &[ast::Term],
    ops: &[ast::Name],
    sp: Span,
    style: &StyleConfig,
    has_float: bool,
    out: &mut Vec<LintFinding>,
) {
    // House-style `application_chains`: `Preserve` (default: 0 warnings!), `PreferPipe`, `PreferDollar`.
    match style.application_chains {
        AppChainStyle::Preserve => {}
        AppChainStyle::PreferPipe => {
            let chained_dollar = (ops.len() >= 2 && ops.iter().all(|o| o.text == "$"))
                || (ops.len() == 1
                    && ops[0].text == "$"
                    && terms.get(1).is_some_and(|rhs_t| {
                        matches!(rhs_t, ast::Term::Infix(_, iops, _) if iops.iter().any(|o| o.text == "$"))
                    }));
            if chained_dollar {
                emit_idiom(
                    u,
                    fname,
                    "idiom/application-chain-style",
                    FixPolicy::Suggested,
                    sp,
                    "chained `$` application violates `[lints.style] application_chains = \"prefer-pipe\"`"
                        .to_string(),
                    "rewrite `f $ g $ x` as `x |> g |> f`",
                    None,
                    out,
                );
            }
        }
        AppChainStyle::PreferDollar => {
            let chained_pipe = (ops.len() >= 2 && ops.iter().all(|o| o.text == "|>"))
                || (ops.len() == 1
                    && ops[0].text == "|>"
                    && terms.first().is_some_and(|lhs_t| {
                        matches!(lhs_t, ast::Term::Infix(_, iops, _) if iops.iter().any(|o| o.text == "|>"))
                    }));
            if chained_pipe {
                emit_idiom(
                    u,
                    fname,
                    "idiom/application-chain-style",
                    FixPolicy::Suggested,
                    sp,
                    "chained `|>` pipeline violates `[lints.style] application_chains = \"prefer-dollar\"`"
                        .to_string(),
                    "rewrite `x |> g |> f` as `f $ g $ x`",
                    None,
                    out,
                );
            }
        }
    }

    if terms.len() != 2 || ops.len() != 1 {
        return;
    }
    let lhs = &terms[0];
    let rhs = &terms[1];
    let op = ops[0].text.as_str();

    match op {
        // `Hint.List`: `x : []` -> `[x]`
        ":" => {
            if matches!(rhs, ast::Term::List(v, _) if v.is_empty()) {
                let x_opt = render_atomic_term(lhs);
                let fix = x_opt.as_deref().and_then(|x| {
                    exact_target_fix(u, sp, &format!("{x} : []"), &format!("[{x}]"), "use list literal `[x]`")
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/list-literal",
                    FixPolicy::SafeAuto,
                    sp,
                    "`x : []` simplifies to `[x]`".to_string(),
                    "replace `x : []` with `[x]`",
                    fix,
                    out,
                );
            }
        }
        // `Hint.Monoid` & `Hint.List`: `"" <> s` -> `s`, `s <> ""` -> `s`, `[x] <> xs` -> `x : xs`, `[] <> xs` -> `xs`, `xs <> []` -> `xs`
        "<>" => {
            if matches!(lhs, ast::Term::Str(s, _) if s.is_empty()) {
                let r_opt = render_atomic_term(rhs);
                let fix = r_opt.as_deref().and_then(|r| {
                    exact_target_fix(u, sp, &format!("\"\" <> {r}"), r, "drop empty string prefix")
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/monoid-identity",
                    FixPolicy::SafeAuto,
                    sp,
                    "`\"\" <> s` is `s` (left monoid identity)".to_string(),
                    "remove `\"\" <>`",
                    fix,
                    out,
                );
            } else if matches!(rhs, ast::Term::Str(s, _) if s.is_empty()) {
                let l_opt = render_atomic_term(lhs);
                let fix = l_opt.as_deref().and_then(|l| {
                    exact_target_fix(u, sp, &format!("{l} <> \"\""), l, "drop empty string suffix")
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/monoid-identity",
                    FixPolicy::SafeAuto,
                    sp,
                    "`s <> \"\"` is `s` (right monoid identity)".to_string(),
                    "remove `<> \"\"`",
                    fix,
                    out,
                );
            } else if matches!(lhs, ast::Term::List(v, _) if v.is_empty())
                || matches!(rhs, ast::Term::List(v, _) if v.is_empty())
            {
                emit_idiom(
                    u,
                    fname,
                    "idiom/monoid-identity",
                    FixPolicy::SafeAuto,
                    sp,
                    "appending empty list `[]` is a no-op".to_string(),
                    "remove `[] <>` / `<> []`",
                    None,
                    out,
                );
            } else if let ast::Term::List(v, _) = lhs {
                if v.len() == 1 {
                    let fix = match (render_atomic_term(&v[0]), render_atomic_term(rhs)) {
                        (Some(x), Some(xs)) => exact_target_fix(
                            u,
                            sp,
                            &format!("[{x}] <> {xs}"),
                            &format!("{x} : {xs}"),
                            "use O(1) `:` cons instead of singleton list append",
                        ),
                        _ => None,
                    };
                    emit_idiom(
                        u,
                        fname,
                        "idiom/cons-over-singleton-append",
                        FixPolicy::SafeAuto,
                        sp,
                        "`[x] <> xs` allocates a singleton list; prefer `x : xs`".to_string(),
                        "replace `[x] <> xs` with `x : xs`",
                        fix,
                        out,
                    );
                }
            }
        }
        // `Bool` & `Foldable`: `x == True`, `x == False`, `length xs == 0` -> `is-empty xs`
        "==" | "/=" if !has_float => {
            if let Some(b) = term_bool_lit(rhs) {
                let x_opt = render_atomic_term(lhs);
                let want_id = (op == "==" && b) || (op == "/=" && !b);
                let repl_desc = if want_id { "x" } else { "not x" };
                let fix = x_opt.as_deref().and_then(|x| {
                    let b_str = if b { "True" } else { "False" };
                    let repl = if want_id { x.to_string() } else { format!("not {x}") };
                    exact_target_fix(
                        u,
                        sp,
                        &format!("{x} {op} {b_str}"),
                        &repl,
                        "simplify boolean equality",
                    )
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/redundant-bool-eq",
                    FixPolicy::SafeAuto,
                    sp,
                    format!("comparing boolean with `{op} {}` simplifies to `{repl_desc}`", if b { "True" } else { "False" }),
                    &format!("use `{repl_desc}`"),
                    fix,
                    out,
                );
            }
            // `length xs == 0` -> `is-empty xs` / `length xs /= 0` -> `not (is-empty xs)`
            if matches!(rhs, ast::Term::Int(n, _) if n == "0") {
                if let ast::Term::App(fn_h, fn_args, _) = lhs {
                    if fn_args.len() == 1
                        && term_var_spelling(fn_h)
                            .is_some_and(|n| matches!(n.as_str(), "length" | "list/length"))
                    {
                        let repl_hint = if op == "==" {
                            "is-empty xs"
                        } else {
                            "not (is-empty xs)"
                        };
                        emit_idiom(
                            u,
                            fname,
                            "idiom/null-over-length",
                            FixPolicy::Suggested,
                            sp,
                            format!("`length xs {op} 0` traverses the entire list in O(n)"),
                            &format!("use O(1) `{repl_hint}`"),
                            None,
                            out,
                        );
                    }
                }
            }
        }
        ">" if !has_float => {
            if matches!(rhs, ast::Term::Int(n, _) if n == "0") {
                if let ast::Term::App(fn_h, fn_args, _) = lhs {
                    if fn_args.len() == 1
                        && term_var_spelling(fn_h)
                            .is_some_and(|n| matches!(n.as_str(), "length" | "list/length"))
                    {
                        emit_idiom(
                            u,
                            fname,
                            "idiom/null-over-length",
                            FixPolicy::Suggested,
                            sp,
                            "`length xs > 0` traverses the entire list in O(n)".to_string(),
                            "use O(1) `not (is-empty xs)`",
                            None,
                            out,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn check_app_hlint(
    u: &LintUnit,
    fname: &str,
    head: &ast::Term,
    args: &[ast::Term],
    sp: Span,
    has_float: bool,
    has_linear: bool,
    is_test: bool,
    out: &mut Vec<LintFinding>,
) {
    let Some(hname) = term_var_spelling(head) else {
        return;
    };
    let short = hname.rsplit('/').next().unwrap_or(&hname);

    // `Hint.Unsafe` + MWB partial-function guardrails (outside tests):
    if !is_test
        && matches!(
            hname.as_str(),
            "list/unsafe-head"
                | "list/unsafe-tail"
                | "list/unsafe-last"
                | "option/unwrap"
                | "result/unwrap"
                | "unsafe-unwrap"
        )
    {
        emit_idiom(
            u,
            fname,
            "idiom/avoid-partial-function",
            FixPolicy::Architectural,
            sp,
            format!("partial function `{hname}` traps at runtime on empty/error inputs"),
            "match explicitly or use total `list/head` (`Option`), `data/non-empty`, or `option/from`",
            None,
            out,
        );
    }

    // `not (...)` simplifications (`not (not x)`, `not (a == b)` when `!has_float`, `not (a < b)` when `!has_float`)
    if short == "not" && args.len() == 1 {
        match &args[0] {
            ast::Term::App(inner_h, inner_args, _)
                if inner_args.len() == 1
                    && term_var_spelling(inner_h)
                        .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "not") =>
            {
                let fix = render_atomic_term(&inner_args[0]).and_then(|x| {
                    exact_target_fix(u, sp, &format!("not (not {x})"), &x, "eliminate double negation")
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/double-negation",
                    FixPolicy::SafeAuto,
                    sp,
                    "`not (not x)` simplifies to `x`".to_string(),
                    "remove double `not`",
                    fix,
                    out,
                );
            }
            ast::Term::Infix(its, iops, _) if its.len() == 2 && iops.len() == 1 && !has_float => {
                let inverted = match iops[0].text.as_str() {
                    "==" => Some("/="),
                    "/=" => Some("=="),
                    "<" => Some(">="),
                    "<=" => Some(">"),
                    ">" => Some("<="),
                    ">=" => Some("<"),
                    _ => None,
                };
                if let Some(inv_op) = inverted {
                    let fix = match (render_atomic_term(&its[0]), render_atomic_term(&its[1])) {
                        (Some(a), Some(b)) => exact_target_fix(
                            u,
                            sp,
                            &format!("not ({a} {} {b})", iops[0].text),
                            &format!("{a} {inv_op} {b}"),
                            "push negation into comparison operator",
                        ),
                        _ => None,
                    };
                    emit_idiom(
                        u,
                        fname,
                        "idiom/negated-comparison",
                        FixPolicy::SafeAuto,
                        sp,
                        format!("`not (a {} b)` simplifies to `a {inv_op} b`", iops[0].text),
                        &format!("use `{inv_op}` directly"),
                        fix,
                        out,
                    );
                }
            }
            _ => {}
        }
    }

    // `reverse (reverse xs)` -> `xs`
    if short == "reverse" && args.len() == 1 {
        if let ast::Term::App(ih, iargs, _) = &args[0] {
            if iargs.len() == 1
                && term_var_spelling(ih)
                    .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "reverse")
            {
                let fix = render_atomic_term(&iargs[0]).and_then(|x| {
                    exact_target_fix(
                        u,
                        sp,
                        &format!("reverse (reverse {x})"),
                        &x,
                        "eliminate `reverse (reverse x)`",
                    )
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/reverse-reverse",
                    FixPolicy::SafeAuto,
                    sp,
                    "`reverse (reverse xs)` allocates two intermediate lists to compute `xs`".to_string(),
                    "use `xs` directly",
                    fix,
                    out,
                );
            }
        }
    }

    // `concat (map f xs)` -> `concat-map f xs`
    if matches!(short, "concat" | "flatten") && args.len() == 1 {
        if let ast::Term::App(ih, iargs, _) = &args[0] {
            if iargs.len() == 2
                && term_var_spelling(ih)
                    .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "map")
            {
                let fix = match (render_atomic_term(&iargs[0]), render_atomic_term(&iargs[1])) {
                    (Some(f), Some(xs)) => exact_target_fix(
                        u,
                        sp,
                        &format!("{hname} (map {f} {xs})"),
                        &format!("concat-map {f} {xs}"),
                        "fuse `concat (map f xs)` into `concat-map f xs`",
                    ),
                    _ => None,
                };
                emit_idiom(
                    u,
                    fname,
                    "idiom/concat-map",
                    FixPolicy::SafeAuto,
                    sp,
                    "`concat (map f xs)` allocates an intermediate list of lists".to_string(),
                    "use `concat-map f xs`",
                    fix,
                    out,
                );
            }
        }
    }

    // `map f (map g xs)` -> `map (\x -> f (g x)) xs` (only when `f` and `g` are pure!)
    if short == "map" && args.len() == 2 {
        if let ast::Term::App(ih, iargs, _) = &args[1] {
            if iargs.len() == 2
                && term_var_spelling(ih)
                    .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "map")
                && is_syntactically_pure(&args[0])
                && is_syntactically_pure(&iargs[0])
            {
                emit_idiom(
                    u,
                    fname,
                    "idiom/map-fusion",
                    FixPolicy::Suggested,
                    sp,
                    "`map f (map g xs)` traverses `xs` twice and allocates an intermediate list"
                        .to_string(),
                    "fuse into a single `map (\\x -> f (g x)) xs`",
                    None,
                    out,
                );
            }
        }
    }

    // `foldable/* (to-list c)` -> `foldable/* c` (allocates redundant intermediate `List`!)
    if matches!(
        short,
        "length" | "is-empty" | "foldl" | "foldr" | "any" | "all" | "elem" | "sum" | "for-each"
    ) && !args.is_empty()
    {
        if let Some(last_arg) = args.last() {
            if let ast::Term::App(ih, iargs, _) = last_arg {
                if iargs.len() == 1
                    && term_var_spelling(ih)
                        .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "to-list")
                {
                    emit_idiom(
                        u,
                        fname,
                        "idiom/redundant-to-list",
                        FixPolicy::SafeAuto,
                        sp,
                        format!("`{hname} (... (to-list c))` materializes an intermediate `List`"),
                        &format!("apply `{short}` (`category/foldable`) directly to `c`"),
                        None,
                        out,
                    );
                }
            }
        }
    }

    // `Option` idioms: `is-some (find p xs)` -> `any p xs`, `option/join (option/map f x)` -> `option/and-then f x`
    if matches!(short, "is-some" | "is-none") && args.len() == 1 {
        if let ast::Term::App(ih, iargs, _) = &args[0] {
            if iargs.len() == 2
                && term_var_spelling(ih)
                    .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "find")
            {
                let target_fn = if short == "is-some" {
                    "any p xs"
                } else {
                    "not (any p xs)"
                };
                emit_idiom(
                    u,
                    fname,
                    "idiom/any-over-is-some-find",
                    FixPolicy::SafeAuto,
                    sp,
                    format!("`{short} (find p xs)` simplifies to `{target_fn}`"),
                    &format!("replace with `{target_fn}`"),
                    None,
                    out,
                );
            }
        }
    }
    if (hname == "option/join" || short == "flatten-option") && args.len() == 1 {
        if let ast::Term::App(ih, iargs, _) = &args[0] {
            if iargs.len() == 2
                && term_var_spelling(ih).is_some_and(|n| n == "option/map" || n == "map")
            {
                emit_idiom(
                    u,
                    fname,
                    "idiom/option-and-then",
                    FixPolicy::SafeAuto,
                    sp,
                    "`option/join (option/map f opt)` is `option/and-then f opt`".to_string(),
                    "use `option/and-then`",
                    None,
                    out,
                );
            }
        }
    }

    // `Text` idioms: `pack (unpack s)` -> `s`, `unpack (pack cs)` -> `cs`, `join "" xs` -> `string/concat xs`
    if short == "pack" && args.len() == 1 {
        if let ast::Term::App(ih, iargs, _) = &args[0] {
            if iargs.len() == 1
                && term_var_spelling(ih)
                    .is_some_and(|n| n.rsplit('/').next().unwrap_or(&n) == "unpack")
            {
                let fix = render_atomic_term(&iargs[0]).and_then(|s| {
                    exact_target_fix(u, sp, &format!("pack (unpack {s})"), &s, "remove `pack (unpack ...)`")
                });
                emit_idiom(
                    u,
                    fname,
                    "idiom/pack-unpack-roundtrip",
                    FixPolicy::SafeAuto,
                    sp,
                    "`pack (unpack s)` roundtrips a `String` through a `List Char`".to_string(),
                    "use `s` directly",
                    fix,
                    out,
                );
            }
        }
    }
    if short == "join" && args.len() == 2 {
        if matches!(&args[0], ast::Term::Str(s, _) if s.is_empty()) {
            emit_idiom(
                u,
                fname,
                "idiom/concat-over-join-empty",
                FixPolicy::SafeAuto,
                sp,
                "`join \"\" xs` simplifies to `string/concat xs`".to_string(),
                "use `string/concat`",
                None,
                out,
            );
        }
    }

    // `Hint.Tuple`: `fst (a, b)` -> `a` (ONLY when `b` is pure and not `%1` linear!), `snd (a, b)` -> `b`
    if matches!(short, "fst" | "snd") && args.len() == 1 && !has_linear {
        if let ast::Term::Tuple(elems, _) = &args[0] {
            if elems.len() == 2 {
                let (keep, discarded) = if short == "fst" {
                    (&elems[0], &elems[1])
                } else {
                    (&elems[1], &elems[0])
                };
                if is_syntactically_pure(discarded) {
                    let keep_txt = render_atomic_term(keep).unwrap_or_else(|| "x".into());
                    emit_idiom(
                        u,
                        fname,
                        "idiom/fst-snd-pair",
                        FixPolicy::SafeAuto,
                        sp,
                        format!("`{short} (a, b)` constructs and immediately projects a tuple"),
                        &format!("evaluate `{keep_txt}` directly"),
                        None,
                        out,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_idiom(
    u: &LintUnit,
    fname: &str,
    code: &str,
    policy: FixPolicy,
    span: Span,
    message: String,
    guidance: &str,
    fix: Option<LintFix>,
    out: &mut Vec<LintFinding>,
) {
    out.push(LintFinding {
        code: code.to_string(),
        pack: "idiom".to_string(),
        severity: LintSeverity::Hint,
        policy,
        file: u.display_file.clone(),
        module: u.module_name.clone(),
        span,
        key: format!("{}::{fname}::{code}", u.module_name),
        message,
        guidance: guidance.to_string(),
        picture: None,
        fix,
    });
}

fn exact_target_fix(
    u: &LintUnit,
    span: Span,
    target: &str,
    replacement: &str,
    desc: &str,
) -> Option<LintFix> {
    let idx = (span.line().max(1) - 1) as usize;
    let line = u.source.lines().nth(idx)?;
    if line.contains(target) {
        Some(LintFix {
            line: span.line(),
            target: target.to_string(),
            replacement: replacement.to_string(),
            description: desc.to_string(),
        })
    } else {
        None
    }
}

fn line_snippet_fix(u: &LintUnit, span: Span, replacement: &str, desc: &str) -> Option<LintFix> {
    let idx = (span.line().max(1) - 1) as usize;
    let line = u.source.lines().nth(idx)?;
    let col_idx = (span.col().max(1) - 1) as usize;
    let tail = line.get(col_idx..)?.trim_end();
    let snippet = tail.strip_prefix('\\').map(|rest| format!("\\{rest}"))?;
    if !snippet.contains(')') && !snippet.contains(',') && !snippet.contains(';') {
        Some(LintFix {
            line: span.line(),
            target: snippet,
            replacement: replacement.to_string(),
            description: desc.to_string(),
        })
    } else {
        None
    }
}

/// Conservative syntactic purity guard for Cinch's strict (call-by-value) evaluation:
/// variables, constructors, literals, lambdas, tuples/lists of pure values, and field projections
/// are guaranteed pure and terminating. Arbitrary function applications are NOT assumed pure!
pub fn is_syntactically_pure(term: &ast::Term) -> bool {
    match term {
        ast::Term::Var(_)
        | ast::Term::Con(_)
        | ast::Term::Int(..)
        | ast::Term::Float(..)
        | ast::Term::Str(..)
        | ast::Term::Char(..)
        | ast::Term::Sym(..)
        | ast::Term::Unit(_)
        | ast::Term::Lam(..)
        | ast::Term::Optic(..) => true,
        ast::Term::Proj(base, _, _) | ast::Term::Ann(base, _, _) => is_syntactically_pure(base),
        ast::Term::Tuple(ts, _) | ast::Term::List(ts, _) => ts.iter().all(is_syntactically_pure),
        _ => false,
    }
}

fn is_atomic_pure_literal_or_var(term: &ast::Term) -> bool {
    matches!(
        term,
        ast::Term::Var(_)
            | ast::Term::Con(_)
            | ast::Term::Int(..)
            | ast::Term::Str(..)
            | ast::Term::Sym(..)
            | ast::Term::Unit(_)
    )
}

fn render_atomic_term(term: &ast::Term) -> Option<String> {
    match term {
        ast::Term::Var(_) => term_var_spelling(term),
        ast::Term::Con(cp) => Some(cp.parts().join("/")),
        ast::Term::Int(n, _) => Some(n.clone()),
        ast::Term::Str(s, _) if !s.contains('"') && !s.contains('\n') => Some(format!("\"{s}\"")),
        ast::Term::Sym(s, _) => Some(format!("'{s}")),
        ast::Term::Unit(_) => Some("()".to_string()),
        _ => None,
    }
}

fn render_simple_app(head: &ast::Term, args: &[ast::Term]) -> Option<String> {
    let mut parts = vec![render_atomic_term(head)?];
    for a in args {
        parts.push(render_atomic_term(a)?);
    }
    Some(parts.join(" "))
}

fn term_bool_lit(term: &ast::Term) -> Option<bool> {
    match term {
        ast::Term::Con(cp) if cp.segments.len() == 1 => match cp.segments[0].text.as_str() {
            "True" => Some(true),
            "False" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn pat_is_ctor(pat: &ast::Pat, want: &str) -> bool {
    matches!(pat, ast::Pat::Con(cp, args, _) if args.is_empty() && cp.segments.last().is_some_and(|s| s.text == want))
}

fn term_mentions_var(term: &ast::Term, var_name: &str) -> bool {
    let mut calls = BTreeSet::new();
    let mut max_ln = 0;
    walk_term_calls_and_max_line(term, &mut calls, &mut max_ln);
    calls.contains(var_name)
}
