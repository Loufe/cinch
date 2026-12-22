//! Pillar 2 (`perf/*`, `sql/*`, `test/*`): Interprocedural runtime hazards,
//! N+1 query detection, quadratic loops, resource-scope guard hoisting, SQL
//! traps, and deterministic test hygiene (`design/lint-and-deslop.md` §5).

use crate::ast;
use crate::lint::{
    is_builtin_io_hazard, is_clock_or_sleep_call, resolve_callee_candidates, term_var_spelling,
    walk_term_calls_and_max_line, LintContext, LintFinding, LintUnit,
};
use crate::lint_baseline::LintSeverity;
use crate::picture::{DiagPicture, FixPolicy};
use std::collections::BTreeSet;

pub fn check_perf(ctx: &LintContext) -> Vec<LintFinding> {
    let mut out = Vec::new();
    for u in &ctx.units {
        check_test_module_imports(u, &mut out);
        check_decls_perf(ctx, u, &u.ast.decls, &[], &mut out);
    }
    out
}

fn check_test_module_imports(u: &LintUnit, out: &mut Vec<LintFinding>) {
    let is_test_mod = u.module_name.contains("test") || u.display_file.contains("tests/");
    if is_test_mod {
        return;
    }
    for imp in &u.ast.imports {
        let target = imp.path.parts().join("/");
        if target.starts_with("tests/")
            || target.ends_with("/tests")
            || target.ends_with("/test-helpers")
            || target.contains("/test/")
        {
            out.push(LintFinding {
                code: "test/no-test-module-imports".to_string(),
                pack: "test".to_string(),
                severity: LintSeverity::Error,
                policy: FixPolicy::Architectural,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: imp.span,
                key: format!("{}->{}", u.module_name, target),
                message: format!(
                    "production module `{}` imports test module `{target}`",
                    u.module_name
                ),
                guidance: "move shared domain fixtures or helpers into a non-test module".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

fn check_decls_perf(
    ctx: &LintContext,
    u: &LintUnit,
    decls: &[ast::Decl],
    outer_attrs: &[ast::Attribute],
    out: &mut Vec<LintFinding>,
) {
    for d in decls {
        match d {
            ast::Decl::Attributed { attrs, inner } => {
                let mut combined = outer_attrs.to_vec();
                combined.extend(attrs.iter().cloned());
                check_decls_perf(ctx, u, std::slice::from_ref(inner), &combined, out);
            }
            ast::Decl::Meta(ast::MetaDecl::Test { name, body, span }) => {
                check_focused_attrs(u, name, outer_attrs, *span, out);
                check_test_clock_or_sleep(ctx, u, name, body, *span, out);
            }
            ast::Decl::Equation { eq, .. } => {
                let fname = &eq.name.text;
                let qual = format!("{}::{fname}", u.module_name);
                let mut attr_names: Vec<String> = outer_attrs.iter().map(|a| a.name()).collect();
                attr_names.extend(eq.attrs.iter().map(|a| a.name()));
                if let Some(fn_sum) = ctx.functions.get(&qual) {
                    for sa in &fn_sum.attrs {
                        if !attr_names.contains(sa) {
                            attr_names.push(sa.clone());
                        }
                    }
                }
                check_focused_attr_names(u, fname, &attr_names, eq.span, out);

                let is_test = attr_names.iter().any(|a| {
                    matches!(a.as_str(), "test" | "property" | "prop-test")
                }) || ((u.module_name.contains("test") || u.display_file.contains("tests/"))
                    && fname.starts_with("test-"));
                if is_test {
                    check_test_clock_or_sleep(ctx, u, fname, &eq.body, eq.span, out);
                }

                let is_hot = attr_names
                    .iter()
                    .any(|a| matches!(a.as_str(), "hot-path" | "no-alloc" | "fip"));
                if is_hot {
                    check_hot_path_allocations(u, fname, &eq.body, out);
                }

                check_n_plus_one_in_fn(ctx, u, fname, &eq.pats, &eq.body, out);
                check_quadratic_concat_in_fn(u, fname, &eq.pats, &eq.body, out);
                check_term_perf_hazards(ctx, u, fname, &eq.body, out);
            }
            _ => {}
        }
    }
}

fn check_focused_attrs(
    u: &LintUnit,
    fname: &str,
    attrs: &[ast::Attribute],
    span: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    let names: Vec<String> = attrs.iter().map(|a| a.name()).collect();
    check_focused_attr_names(u, fname, &names, span, out);
}

fn check_focused_attr_names(
    u: &LintUnit,
    fname: &str,
    attr_names: &[String],
    span: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    let has_focus = attr_names
        .iter()
        .any(|a| matches!(a.as_str(), "focus" | "only" | "fit" | "fdescribe"))
        || matches!(fname, "fit" | "fdescribe")
        || fname.starts_with("focus-test-");
    if has_focus {
        out.push(LintFinding {
            code: "test/no-focused-test".to_string(),
            pack: "test".to_string(),
            severity: LintSeverity::Error,
            policy: FixPolicy::SafeAuto,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span,
            key: format!("{}::{fname}", u.module_name),
            message: format!("focused test `{fname}` silently skips the rest of the test suite in CI"),
            guidance: "remove `#[focus]` / `#[only]` before committing".to_string(),
            picture: None,
            fix: None,
        });
    }
}

fn check_test_clock_or_sleep(
    ctx: &LintContext,
    u: &LintUnit,
    fname: &str,
    body: &ast::Term,
    span: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    let mut calls = BTreeSet::new();
    let mut max_ln = span.line();
    walk_term_calls_and_max_line(body, &mut calls, &mut max_ln);
    let mut hits = Vec::new();
    for call in &calls {
        if is_clock_or_sleep_call(call) {
            hits.push((call.clone(), 1usize, "real wall-clock / sleep".to_string()));
            continue;
        }
        for tgt in resolve_callee_candidates(&u.module_name, call, &ctx.functions, &ctx.fns_by_short_name) {
            if let Some(haz) = ctx.transitive_hazards.get(&tgt) {
                for (kind, path) in haz {
                    if kind == "clock-sleep" || kind == "Clock" {
                        hits.push((call.clone(), 1usize, format!("transitively reaches {path}")));
                    }
                }
            }
        }
    }
    if !hits.is_empty() {
        out.push(LintFinding {
            code: "test/real-clock-or-sleep".to_string(),
            pack: "test".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span,
            key: format!("{}::{fname}", u.module_name),
            message: format!(
                "test `{fname}` depends on real wall-clock time or thread sleep (flaky/slow under load)"
            ),
            guidance: "supply deterministic simulated time (`handle ... with SimClock` or `effect/det`)"
                .to_string(),
            picture: Some(DiagPicture::CallTree {
                root: format!("test {fname}"),
                children: hits,
            }),
            fix: None,
        });
    }
}

/// `perf/n-plus-one`: detects HOF traversal callbacks (`map`, `for-each`,
/// `traverse`, `for`, `filter-map`, `concat-map`, `foldl`, `foldr`) or recursive
/// functions over list spines that invoke `[Db]` / `[Http]` / `[Fs]` / `#[db-query]`!
fn check_n_plus_one_in_fn(
    ctx: &LintContext,
    u: &LintUnit,
    fname: &str,
    pats: &[ast::Pat],
    body: &ast::Term,
    out: &mut Vec<LintFinding>,
) {
    // 1. Check HOF traversal calls anywhere inside `body`.
    visit_terms(body, &mut |t| {
        if let ast::Term::App(head, args, sp) = t {
            if let Some(hname) = term_var_spelling(head) {
                let short = hname.rsplit('/').next().unwrap_or(&hname);
                let is_loop_hof = matches!(
                    short,
                    "map"
                        | "for-each"
                        | "for_each"
                        | "traverse"
                        | "traverse_"
                        | "for"
                        | "for_"
                        | "map-m"
                        | "filter-map"
                        | "concat-map"
                        | "foldl"
                        | "foldr"
                        | "fold-m"
                );
                if is_loop_hof && !args.is_empty() {
                    let cb = if matches!(short, "for" | "for_") && args.len() >= 2 {
                        &args[1]
                    } else {
                        &args[0]
                    };
                    let hazards = find_io_hazards_in_term(ctx, &u.module_name, cb);
                    if !hazards.is_empty() {
                        out.push(LintFinding {
                            code: "perf/n-plus-one".to_string(),
                            pack: "perf".to_string(),
                            severity: LintSeverity::Warning,
                            policy: FixPolicy::Architectural,
                            file: u.display_file.clone(),
                            module: u.module_name.clone(),
                            span: *sp,
                            key: format!("{}::{fname}::{short}", u.module_name),
                            message: format!(
                                "potential N+1 query/RPC inside `{short}` traversal in `{fname}`"
                            ),
                            guidance: "batch IDs up front (e.g. `WHERE id = ANY($1)` or bulk RPC) outside the traversal".to_string(),
                            picture: Some(DiagPicture::CallTree {
                                root: format!("{fname} -> {short} callback"),
                                children: hazards,
                            }),
                            fix: None,
                        });
                    }
                }
            }
        }
    });

    // 2. Check direct structural list recursion (`x : xs -> ... fname ...`) performing I/O per element.
    let has_cons_pat = pats.iter().any(pat_has_cons);
    let mut all_calls = BTreeSet::new();
    let mut max_ln = body.span().line();
    walk_term_calls_and_max_line(body, &mut all_calls, &mut max_ln);
    let self_recursive = all_calls.contains(fname);
    if self_recursive && (has_cons_pat || body_matches_cons_case(body)) {
        let mut non_self_hazards = Vec::new();
        for call in &all_calls {
            if call == fname {
                continue;
            }
            if is_builtin_io_hazard(call) {
                non_self_hazards.push((call.clone(), 1usize, "per-element I/O query".to_string()));
                continue;
            }
            for tgt in
                resolve_callee_candidates(&u.module_name, call, &ctx.functions, &ctx.fns_by_short_name)
            {
                if tgt == format!("{}::{fname}", u.module_name) {
                    continue;
                }
                if let Some(haz) = ctx.transitive_hazards.get(&tgt) {
                    for (kind, leaf) in haz {
                        if matches!(kind.as_str(), "Db" | "Http" | "db-query" | "rpc" | "io-call") {
                            non_self_hazards
                                .push((call.clone(), 1usize, format!("{kind} via {leaf}")));
                        }
                    }
                }
            }
        }
        if !non_self_hazards.is_empty() {
            out.push(LintFinding {
                code: "perf/n-plus-one".to_string(),
                pack: "perf".to_string(),
                severity: LintSeverity::Warning,
                policy: FixPolicy::Architectural,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: body.span(),
                key: format!("{}::{fname}::rec", u.module_name),
                message: format!(
                    "recursive loop `{fname}` performs unbatched query/RPC per element (N+1 hazard)"
                ),
                guidance: "collect element keys in a pure pass and issue one batched query/RPC"
                    .to_string(),
                picture: Some(DiagPicture::CallTree {
                    root: format!("recursive loop {fname}"),
                    children: non_self_hazards,
                }),
                fix: None,
            });
        }
    }
}

fn find_io_hazards_in_term(
    ctx: &LintContext,
    module_name: &str,
    term: &ast::Term,
) -> Vec<(String, usize, String)> {
    let mut calls = BTreeSet::new();
    let mut max_ln = term.span().line();
    walk_term_calls_and_max_line(term, &mut calls, &mut max_ln);
    let mut hits = Vec::new();
    for call in &calls {
        if is_builtin_io_hazard(call) {
            hits.push((call.clone(), 1, "direct I/O query/RPC".to_string()));
            continue;
        }
        for tgt in resolve_callee_candidates(module_name, call, &ctx.functions, &ctx.fns_by_short_name) {
            if let Some(haz) = ctx.transitive_hazards.get(&tgt) {
                for (kind, leaf) in haz {
                    if matches!(kind.as_str(), "Db" | "Http" | "db-query" | "rpc" | "io-call") {
                        hits.push((call.clone(), 1, format!("{kind} via {leaf}")));
                    }
                }
            }
        }
    }
    hits
}

fn pat_has_cons(p: &ast::Pat) -> bool {
    match p {
        ast::Pat::Cons(..) => true,
        ast::Pat::Con(cp, _, _) => cp
            .segments
            .last()
            .is_some_and(|s| s.text == "Cons"),
        ast::Pat::As(_, inner, _) => pat_has_cons(inner),
        _ => false,
    }
}

fn body_matches_cons_case(t: &ast::Term) -> bool {
    let mut found = false;
    visit_terms(t, &mut |sub| {
        if let ast::Term::Case(_, alts, _) = sub {
            if alts
                .iter()
                .filter_map(|a| a.as_arm())
                .any(|arm| pat_has_cons(&arm.pat))
            {
                found = true;
            }
        }
    });
    found
}

/// `perf/quadratic-concat`: detects `fname ... (acc <> chunk)` or `(append acc [x])`
/// inside a self-recursive accumulator function.
fn check_quadratic_concat_in_fn(
    u: &LintUnit,
    fname: &str,
    pats: &[ast::Pat],
    body: &ast::Term,
    out: &mut Vec<LintFinding>,
) {
    let param_names: BTreeSet<&str> = pats
        .iter()
        .filter_map(|p| match p {
            ast::Pat::Var(n, _) => Some(n.text.as_str()),
            _ => None,
        })
        .collect();
    if param_names.is_empty() {
        return;
    }
    visit_terms(body, &mut |t| {
        if let ast::Term::App(head, args, sp) = t {
            if term_var_spelling(head).as_deref() == Some(fname) {
                for arg in args {
                    if is_left_accum_append(arg, &param_names) {
                        out.push(LintFinding {
                            code: "perf/quadratic-concat".to_string(),
                            pack: "perf".to_string(),
                            severity: LintSeverity::Warning,
                            policy: FixPolicy::Suggested,
                            file: u.display_file.clone(),
                            module: u.module_name.clone(),
                            span: *sp,
                            key: format!("{}::{fname}", u.module_name),
                            message: format!(
                                "O(n^2) left-associated accumulator append (`acc <> ...`) in recursive function `{fname}`"
                            ),
                            guidance: "accumulate in reverse (`x : acc`) with `list/reverse` at the base case, or stream into `text/string-builder` / `data/bytes-builder`".to_string(),
                            picture: None,
                            fix: None,
                        });
                        break;
                    }
                }
            }
        }
    });
}

fn is_left_accum_append(arg: &ast::Term, params: &BTreeSet<&str>) -> bool {
    match arg {
        ast::Term::Infix(terms, ops, _) if terms.len() == 2 && ops.len() == 1 && ops[0].text == "<>" => {
            term_var_spelling(&terms[0])
                .as_deref()
                .is_some_and(|v| params.contains(v))
        }
        ast::Term::App(head, args, _) if args.len() == 2 => {
            let is_append = term_var_spelling(head).is_some_and(|n| {
                let s = n.rsplit('/').next().unwrap_or(&n);
                s == "append" || s == "snoc"
            });
            is_append
                && term_var_spelling(&args[0])
                    .as_deref()
                    .is_some_and(|v| params.contains(v))
        }
        _ => false,
    }
}

fn check_hot_path_allocations(u: &LintUnit, fname: &str, body: &ast::Term, out: &mut Vec<LintFinding>) {
    visit_terms(body, &mut |t| {
        if let ast::Term::List(items, sp) = t {
            if !items.is_empty() {
                out.push(LintFinding {
                    code: "perf/uneliminated-abstraction".to_string(),
                    pack: "perf".to_string(),
                    severity: LintSeverity::Warning,
                    policy: FixPolicy::Architectural,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: *sp,
                    key: format!("{}::{fname}::list-alloc", u.module_name),
                    message: format!(
                        "boxed `List` allocation inside `#[hot-path]`/`#[no-alloc]` function `{fname}`"
                    ),
                    guidance: "use unboxed loops, `Array` slices, or stream fusion in hot-path kernels"
                        .to_string(),
                    picture: None,
                    fix: None,
                });
            }
        }
    });
}

/// Checks `perf/quadratic-nub`, `perf/hoist-guard-out-of-resource-scope`,
/// `sql/use-exists-over-get`, and `sql/null-equality-trap`.
fn check_term_perf_hazards(
    _ctx: &LintContext,
    u: &LintUnit,
    fname: &str,
    body: &ast::Term,
    out: &mut Vec<LintFinding>,
) {
    visit_terms(body, &mut |t| {
        match t {
            ast::Term::App(head, args, sp) => {
                if let Some(hname) = term_var_spelling(head) {
                    let short = hname.rsplit('/').next().unwrap_or(&hname);
                    // `perf/quadratic-nub`: `nub xs` / `list/nub xs`
                    if (short == "nub" || hname == "list/nub" || hname == "data/list/nub")
                        && !args.is_empty()
                    {
                        out.push(LintFinding {
                            code: "perf/quadratic-nub".to_string(),
                            pack: "perf".to_string(),
                            severity: LintSeverity::Warning,
                            policy: FixPolicy::Suggested,
                            file: u.display_file.clone(),
                            module: u.module_name.clone(),
                            span: *sp,
                            key: format!("{}::{fname}::nub", u.module_name),
                            message: "`list/nub` uses O(n^2) equality scans".to_string(),
                            guidance: "prefer O(n log n) `list/ord-nub` or O(n) `set/from-list` when `Ord` or `Hash` holds".to_string(),
                            picture: None,
                            fix: None,
                        });
                    }

                    // `perf/hoist-guard-out-of-resource-scope`:
                    // `db/transact (if cond then act else pure ())` or `with-lock l (when cond act)`
                    let is_resource_scope = matches!(
                        short,
                        "transact"
                            | "with-transaction"
                            | "with-pool"
                            | "with-conn"
                            | "with-lock"
                            | "with-mutex"
                            | "with-file"
                    );
                    if is_resource_scope {
                        if let Some(last_arg) = args.last() {
                            if is_guarded_noop_action(last_arg) {
                                out.push(LintFinding {
                                    code: "perf/hoist-guard-out-of-resource-scope".to_string(),
                                    pack: "perf".to_string(),
                                    severity: LintSeverity::Warning,
                                    policy: FixPolicy::Suggested,
                                    file: u.display_file.clone(),
                                    module: u.module_name.clone(),
                                    span: *sp,
                                    key: format!("{}::{fname}::hoist-guard({short})", u.module_name),
                                    message: format!(
                                        "`{short}` acquires a transaction/lock/handle before evaluating an outer guard that short-circuits to `pure`"
                                    ),
                                    guidance: format!(
                                        "hoist the pure `if`/`when` guard outside `{short}` so skipped calls acquire zero resources"
                                    ),
                                    picture: None,
                                    fix: None,
                                });
                            }
                        }
                    }

                    // `sql/use-exists-over-get`: `is-some (db/get ...)` or `not (is-empty (db/select ...))`
                    if matches!(short, "is-some" | "is-none") && args.len() == 1 {
                        if term_calls_db_fetch(&args[0]) {
                            out.push(LintFinding {
                                code: "sql/use-exists-over-get".to_string(),
                                pack: "sql".to_string(),
                                severity: LintSeverity::Hint,
                                policy: FixPolicy::Suggested,
                                file: u.display_file.clone(),
                                module: u.module_name.clone(),
                                span: *sp,
                                key: format!("{}::{fname}::exists-over-get", u.module_name),
                                message: format!(
                                    "`{short}` over a full row fetch materializes and decodes columns only to discard them"
                                ),
                                guidance: "use `SELECT EXISTS (SELECT 1 FROM ...)` (`db/exists?`) instead of fetching the full row".to_string(),
                                picture: None,
                                fix: None,
                            });
                        }
                    }
                }
            }
            ast::Term::Str(lit, sp) => {
                check_sql_null_trap(u, fname, lit, *sp, out);
            }
            _ => {}
        }
    });
}

fn is_guarded_noop_action(term: &ast::Term) -> bool {
    match term {
        ast::Term::If { then, els, .. } => is_pure_noop(then) || is_pure_noop(els),
        ast::Term::App(head, args, _) => {
            let is_when = term_var_spelling(head).is_some_and(|n| {
                let s = n.rsplit('/').next().unwrap_or(&n);
                matches!(s, "when" | "unless")
            });
            is_when && args.len() == 2
        }
        ast::Term::Lam(_, body, _) => is_guarded_noop_action(body),
        ast::Term::Do { stmts, .. } if stmts.len() == 1 => match &stmts[0] {
            ast::DoStmt::Expr { term: inner, .. } => is_guarded_noop_action(inner),
            _ => false,
        },
        _ => false,
    }
}

fn is_pure_noop(term: &ast::Term) -> bool {
    match term {
        ast::Term::App(head, args, _) if args.len() == 1 => {
            term_var_spelling(head).is_some_and(|n| {
                let s = n.rsplit('/').next().unwrap_or(&n);
                matches!(s, "pure" | "return" | "Ok" | "None")
            })
        }
        _ => false,
    }
}

fn term_calls_db_fetch(term: &ast::Term) -> bool {
    match term {
        ast::Term::App(head, _, _) => term_var_spelling(head).is_some_and(|n| {
            (n.starts_with("db/") || n.starts_with("sql/") || n.starts_with("repo/"))
                && matches!(
                    n.rsplit('/').next().unwrap_or(&n),
                    "get" | "find" | "select" | "fetch" | "query-one"
                )
        }),
        _ => false,
    }
}

fn check_sql_null_trap(
    u: &LintUnit,
    fname: &str,
    lit: &str,
    sp: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    let upper = lit.to_ascii_uppercase();
    let looks_like_sql = upper.contains("SELECT ")
        || upper.contains("WHERE ")
        || upper.contains("UPDATE ")
        || upper.contains("DELETE FROM ");
    if !looks_like_sql {
        return;
    }
    if upper.contains("= NULL") || upper.contains("!= NULL") || upper.contains("<> NULL") {
        out.push(LintFinding {
            code: "sql/null-equality-trap".to_string(),
            pack: "sql".to_string(),
            severity: LintSeverity::Error,
            policy: FixPolicy::Suggested,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: sp,
            key: format!("{}::{fname}::sql-null", u.module_name),
            message: "SQL `= NULL` / `!= NULL` / `<> NULL` always evaluates to UNKNOWN (never TRUE)"
                .to_string(),
            guidance: "use `IS NULL` or `IS NOT NULL` (or `IS NOT DISTINCT FROM`)"
                .to_string(),
            picture: None,
            fix: None,
        });
    }
}

pub fn visit_terms(term: &ast::Term, f: &mut impl FnMut(&ast::Term)) {
    f(term);
    match term {
        ast::Term::App(head, args, _) => {
            visit_terms(head, f);
            for a in args {
                visit_terms(a, f);
            }
        }
        ast::Term::Lam(_, b, _)
        | ast::Term::Neg(b, _)
        | ast::Term::Ann(b, _, _)
        | ast::Term::Proj(b, _, _)
        | ast::Term::TypeApp(b, _, _)
        | ast::Term::CpsWrap(b, _) => visit_terms(b, f),
        ast::Term::Let(lds, b, _) | ast::Term::Letrec(lds, b, _) => {
            for ld in lds {
                if let ast::LocalDecl::Eq { body, .. }
                | ast::LocalDecl::Bind { body, .. }
                | ast::LocalDecl::Lazy { body, .. } = ld
                {
                    visit_terms(body, f);
                }
            }
            visit_terms(b, f);
        }
        ast::Term::If { cond, then, els, .. } => {
            visit_terms(cond, f);
            visit_terms(then, f);
            visit_terms(els, f);
        }
        ast::Term::Case(s, alts, _) => {
            visit_terms(s, f);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    if let Some(g) = &arm.guard {
                        visit_terms(g, f);
                    }
                    visit_terms(&arm.body, f);
                }
            }
        }
        ast::Term::Infix(ts, _, _) | ast::Term::Tuple(ts, _) | ast::Term::List(ts, _) => {
            for t in ts {
                visit_terms(t, f);
            }
        }
        ast::Term::Record { spread, fields, .. } => {
            if let Some(s) = spread {
                visit_terms(s, f);
            }
            for fi in fields {
                if let ast::RecordFieldInit::Field { value: Some(v), .. } = fi {
                    visit_terms(v, f);
                }
            }
        }
        ast::Term::Do { stmts, .. } => {
            for st in stmts {
                match st {
                    ast::DoStmt::Bind { term: t, .. } | ast::DoStmt::Expr { term: t, .. } => {
                        visit_terms(t, f);
                    }
                    ast::DoStmt::Using { term: t, close, .. } => {
                        visit_terms(t, f);
                        if let Some(c) = close {
                            visit_terms(c, f);
                        }
                    }
                    ast::DoStmt::Let { decls, .. } => {
                        for ld in decls {
                            if let ast::LocalDecl::Eq { body, .. }
                            | ast::LocalDecl::Bind { body, .. }
                            | ast::LocalDecl::Lazy { body, .. } = ld
                            {
                                visit_terms(body, f);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        ast::Term::Handle(a, b, _) => {
            visit_terms(a, f);
            visit_terms(b, f);
        }
        ast::Term::TryCatch { body, arms, .. } => {
            visit_terms(body, f);
            for arm in arms {
                visit_terms(&arm.body, f);
            }
        }
        ast::Term::With { value, body, .. } => {
            visit_terms(value, f);
            visit_terms(body, f);
        }
        _ => {}
    }
}
