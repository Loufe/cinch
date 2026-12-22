//! Pillar 4 (`slop/*`): AI-slop, silent failure swallowing, verification/totality
//! dodges, passthrough wrappers, unwired machines, and structural clone guardrails
//! (`design/lint-and-deslop.md` §6).

use crate::ast;
use crate::lint::perf::visit_terms;
use crate::lint::{
    resolve_callee_candidates, term_var_spelling, walk_term_calls_and_max_line, LintContext,
    LintFinding, LintUnit,
};
use crate::lint_baseline::LintSeverity;
use crate::picture::FixPolicy;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub fn check_slop(ctx: &LintContext) -> Vec<LintFinding> {
    let mut out = Vec::new();
    for u in &ctx.units {
        check_impure_kernel(ctx, u, &mut out);
        check_unwired_machines(ctx, u, &mut out);
        check_fn_level_slop(ctx, u, &mut out);
        check_decls_slop(ctx, u, &u.ast.decls, &[], &mut out);
    }
    check_structural_clones(ctx, &mut out);
    out
}

/// 4. `slop/impure-kernel`: sans-I/O `*/kernel` module declaring effects or `foreign import`.
fn check_impure_kernel(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    let is_kernel = u.module_name.ends_with("/kernel") || u.module_name == "kernel";
    if !is_kernel {
        return;
    }
    for d in &u.ast.decls {
        if let ast::Decl::Foreign(f) = d {
            out.push(LintFinding {
                code: "slop/impure-kernel".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Error,
                policy: FixPolicy::Architectural,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: f.span,
                key: format!("{}::foreign({})", u.module_name, f.name.text),
                message: format!(
                    "sans-I/O kernel module `{}` declares `foreign import` `{}`",
                    u.module_name, f.name.text
                ),
                guidance: "keep `*/kernel` modules 100% pure sans-I/O state transitions so both runtime I/O drivers and `machine` specs share them".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
    for fn_sum in ctx.functions.values() {
        if fn_sum.module != u.module_name {
            continue;
        }
        let bad_effs: Vec<&String> = fn_sum
            .effects
            .iter()
            .filter(|e| matches!(e.as_str(), "IO" | "Fs" | "Net" | "Db" | "Http" | "Clock" | "Process"))
            .collect();
        if !bad_effs.is_empty() {
            out.push(LintFinding {
                code: "slop/impure-kernel".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Error,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: fn_sum.qualified.clone(),
                message: format!(
                    "sans-I/O kernel function `{}` carries runtime I/O effects `[{}]`",
                    fn_sum.name,
                    bad_effs
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                guidance: "return explicit command/event values from `*/kernel` and interpret I/O in the outer driver module".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

/// 6. `slop/unwired-machine`: `machine` specification whose actions never invoke any
/// sibling kernel/runtime module function (standalone simulated model anti-pattern!).
fn check_unwired_machines(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    if ctx.units.len() < 2 {
        // Standalone single-file corpus programs have no sibling kernel module.
        return;
    }
    for d in &u.ast.decls {
        let machine = match d {
            ast::Decl::Machine(m) => Some(m),
            ast::Decl::Attributed { inner, .. } => match inner.as_ref() {
                ast::Decl::Machine(m) => Some(m),
                _ => None,
            },
            _ => None,
        };
        let Some(m) = machine else {
            continue;
        };
        let mut reaches_external = false;
        for act in &m.actions {
            let local_qual = format!("{}::{}", u.module_name, act.text);
            if let Some(fn_sum) = ctx.functions.get(&local_qual) {
                for call in &fn_sum.direct_calls {
                    if call.contains('/') {
                        reaches_external = true;
                    }
                    for tgt in resolve_callee_candidates(
                        &u.module_name,
                        call,
                        &ctx.functions,
                        &ctx.fns_by_short_name,
                    ) {
                        if !tgt.starts_with(&format!("{}::", u.module_name)) {
                            reaches_external = true;
                        }
                    }
                }
            } else {
                // Action itself was imported from a sibling kernel module!
                reaches_external = true;
            }
        }
        if !reaches_external && !m.actions.is_empty() {
            out.push(LintFinding {
                code: "slop/unwired-machine".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Warning,
                policy: FixPolicy::Architectural,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: m.span,
                key: format!("{}::machine({})", u.module_name, m.name.text),
                message: format!(
                    "`machine {}` defines standalone simulated transition actions not wired to any sibling kernel/runtime module",
                    m.name.text
                ),
                guidance: "extract sans-I/O state transitions into an executable `*/kernel` module shared by both the shipped runtime and `machine` spec".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

/// 3. `slop/passthrough-wrapper`, 5. `slop/totality-dodge`, 7. `slop/stringly-error`, 8. `slop/bool-blindness`.
fn check_fn_level_slop(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    let is_test = u.module_name.contains("test") || u.display_file.contains("tests/");
    for fn_sum in ctx.functions.values() {
        if fn_sum.module != u.module_name {
            continue;
        }
        // `slop/passthrough-wrapper`
        if let Some(target) = &fn_sum.is_passthrough {
            let same_pkg_target = resolve_callee_candidates(
                &fn_sum.module,
                target,
                &ctx.functions,
                &ctx.fns_by_short_name,
            );
            if !same_pkg_target.is_empty() && u.module_name != "prelude" {
                out.push(LintFinding {
                    code: "slop/passthrough-wrapper".to_string(),
                    pack: "slop".to_string(),
                    severity: LintSeverity::Hint,
                    policy: FixPolicy::Architectural,
                    file: fn_sum.file.clone(),
                    module: fn_sum.module.clone(),
                    span: fn_sum.span,
                    key: fn_sum.qualified.clone(),
                    message: format!(
                        "`{}` forwards its arguments verbatim to `{target}` without adding domain abstraction",
                        fn_sum.name
                    ),
                    guidance: format!("call or re-export `{target}` directly instead of maintaining a shallow passthrough wrapper"),
                    picture: None,
                    fix: None,
                });
            }
        }

        // `slop/totality-dodge`: `#[diverges]` on a non-recursive function that calls no diverging/looping callee,
        // or `#[trust-contract]` without justification.
        if fn_sum.attrs.iter().any(|a| a == "trust-contract") {
            out.push(LintFinding {
                code: "slop/totality-dodge".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Warning,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: format!("{}::trust-contract", fn_sum.qualified),
                message: format!(
                    "`#[trust-contract]` on `{}` bypasses proof discharge",
                    fn_sum.name
                ),
                guidance: "discharge the obligation via `by bv_decide`, refinement proof, or inductive lemma instead of trusting".to_string(),
                picture: None,
                fix: None,
            });
        }

        // `slop/stringly-error`: exported public API returning `Result String a`.
        if fn_sum.is_exported
            && fn_sum.returns_string_error
            && !is_test
            && !u.module_name.contains("cli")
        {
            out.push(LintFinding {
                code: "slop/stringly-error".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: fn_sum.qualified.clone(),
                message: format!(
                    "exported function `{}` returns `Result String ...` (stringly-typed error boundary)",
                    fn_sum.name
                ),
                guidance: "define a structured sum type for domain errors so callers can match exhaustively".to_string(),
                picture: None,
                fix: None,
            });
        }

        // `slop/bool-blindness`: >= 2 `Bool` parameters in signature.
        if fn_sum.bool_param_count >= 2 && !fn_sum.is_instance_method {
            out.push(LintFinding {
                code: "slop/bool-blindness".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: fn_sum.qualified.clone(),
                message: format!(
                    "`{}` takes {} positional `Bool` parameters (boolean blindness at call sites)",
                    fn_sum.name, fn_sum.bool_param_count
                ),
                guidance: "replace positional `Bool` flags with self-documenting two-variant domain sum types or an options record".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

/// 1. `slop/sentinel-swallow`, 2. `slop/catchall-closed-adt`, 9. `slop/reinvented-stdlib`,
/// 10. `slop/leftover-debug-output`, 11. `slop/duplicate-do-sequence`.
fn check_decls_slop(
    ctx: &LintContext,
    u: &LintUnit,
    decls: &[ast::Decl],
    outer_attrs: &[ast::Attribute],
    out: &mut Vec<LintFinding>,
) {
    let is_test_or_cli = u.module_name == "Main"
        || u.module_name.contains("cli")
        || u.module_name.contains("test")
        || u.display_file.contains("tests/")
        || u.display_file.contains("examples/");

    let mut do_trigrams: HashMap<String, Vec<(String, crate::lexer::Span)>> = HashMap::new();

    for d in decls {
        match d {
            ast::Decl::Attributed { attrs, inner } => {
                let mut combined = outer_attrs.to_vec();
                combined.extend(attrs.iter().cloned());
                check_decls_slop(ctx, u, std::slice::from_ref(inner), &combined, out);
            }
            ast::Decl::Equation { eq, .. } => {
                let fname = &eq.name.text;
                check_reinvented_stdlib(u, fname, &eq.pats, &eq.body, eq.span, out);

                visit_terms(&eq.body, &mut |term| {
                    match term {
                        ast::Term::Case(_, alts, sp) => {
                            check_sentinel_swallow_and_catchall(ctx, u, fname, alts, *sp, out);
                        }
                        ast::Term::TryCatch { arms, span, .. } => {
                            for arm in arms {
                                if matches!(arm.pat, ast::Pat::Wild(_)) && is_sentinel_default(&arm.body) {
                                    out.push(LintFinding {
                                        code: "slop/sentinel-swallow".to_string(),
                                        pack: "slop".to_string(),
                                        severity: LintSeverity::Warning,
                                        policy: FixPolicy::Architectural,
                                        file: u.display_file.clone(),
                                        module: u.module_name.clone(),
                                        span: *span,
                                        key: format!("{}::{fname}::catch-swallow", u.module_name),
                                        message: format!(
                                            "`catch _ -> ...` in `{fname}` silently swallows exceptions into an empty/zero sentinel value"
                                        ),
                                        guidance: "propagate typed errors or log/record structured failure explicitly".to_string(),
                                        picture: None,
                                        fix: None,
                                    });
                                }
                            }
                        }
                        ast::Term::App(head, _, sp) if !is_test_or_cli => {
                            if let Some(hname) = term_var_spelling(head) {
                                let short = hname.rsplit('/').next().unwrap_or(&hname);
                                if matches!(short, "dbg" | "debug-print" | "trace-println" | "todo" | "unimplemented") {
                                    out.push(LintFinding {
                                        code: "slop/leftover-debug-output".to_string(),
                                        pack: "slop".to_string(),
                                        severity: LintSeverity::Warning,
                                        policy: FixPolicy::Architectural,
                                        file: u.display_file.clone(),
                                        module: u.module_name.clone(),
                                        span: *sp,
                                        key: format!("{}::{fname}::{short}", u.module_name),
                                        message: format!(
                                            "leftover debug/placeholder call `{hname}` in library function `{fname}`"
                                        ),
                                        guidance: "remove debug instrumentation / placeholder stub before shipping".to_string(),
                                        picture: None,
                                        fix: None,
                                    });
                                }
                            }
                        }
                        ast::Term::Do { stmts, span, .. } if stmts.len() >= 3 => {
                            let sig = summarize_do_sequence(stmts);
                            if sig.len() >= 18 {
                                do_trigrams
                                    .entry(sig)
                                    .or_default()
                                    .push((fname.clone(), *span));
                            }
                        }
                        _ => {}
                    }
                });
            }
            _ => {}
        }
    }

    for (_sig, sites) in do_trigrams {
        let distinct_fns: BTreeSet<&str> = sites.iter().map(|(f, _)| f.as_str()).collect();
        if distinct_fns.len() >= 2 {
            let (first_fn, first_sp) = &sites[0];
            out.push(LintFinding {
                code: "slop/duplicate-do-sequence".to_string(),
                pack: "slop".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Architectural,
                file: u.display_file.clone(),
                module: u.module_name.clone(),
                span: *first_sp,
                key: format!(
                    "{}::dup-do({})",
                    u.module_name,
                    distinct_fns.into_iter().collect::<Vec<_>>().join(",")
                ),
                message: format!(
                    "identical multi-step `do` sequence repeated across {} functions (starting at `{first_fn}`)",
                    sites.len()
                ),
                guidance: "extract the shared effect sequence into a single domain helper".to_string(),
                picture: None,
                fix: None,
            });
        }
    }
}

fn check_sentinel_swallow_and_catchall(
    ctx: &LintContext,
    u: &LintUnit,
    fname: &str,
    alts: &[ast::Alt],
    span: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    let mut matched_ctors = Vec::new();
    let mut wildcard_arm: Option<&ast::AltArm> = None;

    for alt in alts {
        let Some(arm) = alt.as_arm() else {
            continue;
        };
        match &arm.pat {
            ast::Pat::Con(cp, args, _) => {
                let cname = cp.segments.last().map(|s| s.text.as_str()).unwrap_or("");
                matched_ctors.push(cname.to_string());
                // `slop/sentinel-swallow`: `Err _ -> Ok ()` or `Err _ -> ""` / `0` / `[]`
                if cname == "Err"
                    && arm.guard.is_none()
                    && args.iter().all(|p| matches!(p, ast::Pat::Wild(_)))
                    && is_sentinel_default(&arm.body)
                {
                    out.push(LintFinding {
                        code: "slop/sentinel-swallow".to_string(),
                        pack: "slop".to_string(),
                        severity: LintSeverity::Warning,
                        policy: FixPolicy::Architectural,
                        file: u.display_file.clone(),
                        module: u.module_name.clone(),
                        span: arm.span,
                        key: format!("{}::{fname}::err-sentinel", u.module_name),
                        message: format!(
                            "`Err _ -> ...` in `{fname}` silently discards the error payload into a default/empty sentinel"
                        ),
                        guidance: "propagate the `Err`, map it into a domain error, or document why ignoring failure is total and intended".to_string(),
                        picture: None,
                        fix: None,
                    });
                }
            }
            ast::Pat::Wild(_) if arm.guard.is_none() => {
                wildcard_arm = Some(arm);
            }
            _ => {}
        }
    }

    // `slop/catchall-closed-adt`: `_ -> ...` wildcard on a closed domain sum type (3..=8 ctors)
    // when at least 1 constructor is matched and >= 1 constructor is hidden behind `_`!
    if let Some(w_arm) = wildcard_arm {
        if !matched_ctors.is_empty() {
            if let Some(adt_qual) = ctx.ctor_to_adt.get(&matched_ctors[0]) {
                if let Some(adt) = ctx.sum_adts.get(adt_qual) {
                    if !adt.is_open && (3..=8).contains(&adt.ctors.len()) {
                        let missing: Vec<&String> = adt
                            .ctors
                            .iter()
                            .filter(|c| !matched_ctors.contains(c))
                            .collect();
                        if !missing.is_empty() && missing.len() <= 3 {
                            out.push(LintFinding {
                                code: "slop/catchall-closed-adt".to_string(),
                                pack: "slop".to_string(),
                                severity: LintSeverity::Hint,
                                policy: FixPolicy::Suggested,
                                file: u.display_file.clone(),
                                module: u.module_name.clone(),
                                span: w_arm.span,
                                key: format!("{}::{fname}::catchall({})", u.module_name, adt.type_name),
                                message: format!(
                                    "catch-all `_ ->` on closed sum type `{}` hides {} unhandled constructor(s): {}",
                                    adt.type_name,
                                    missing.len(),
                                    missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                                ),
                                guidance: "match closed domain sum constructors explicitly so adding a new variant fails exhaustiveness checking at compile time".to_string(),
                                picture: None,
                                fix: None,
                            });
                        }
                    }
                }
            }
        } else {
            let _ = span;
        }
    }
}

fn is_sentinel_default(term: &ast::Term) -> bool {
    match term {
        ast::Term::Str(s, _) => s.is_empty(),
        ast::Term::List(v, _) => v.is_empty(),
        ast::Term::Unit(_) => true,
        ast::Term::App(head, args, _) if args.len() == 1 => {
            let is_ok_or_pure = term_var_spelling(head)
                .or_else(|| match head.as_ref() {
                    ast::Term::Con(cp) => cp.segments.last().map(|s| s.text.clone()),
                    _ => None,
                })
                .is_some_and(|n| matches!(n.as_str(), "Ok" | "pure"));
            is_ok_or_pure && is_sentinel_default(&args[0])
        }
        _ => false,
    }
}

/// 9. `slop/reinvented-stdlib`: detects local re-implementations of `option/from`
/// (`case opt of Some x -> x; None -> def`) outside `packages/stdlib/data/option`.
fn check_reinvented_stdlib(
    u: &LintUnit,
    fname: &str,
    pats: &[ast::Pat],
    body: &ast::Term,
    span: crate::lexer::Span,
    out: &mut Vec<LintFinding>,
) {
    if u.module_name.starts_with("data/") || u.display_file.contains("packages/stdlib/") {
        return;
    }
    if pats.len() == 2 {
        if let ast::Term::Case(_, alts, _) = body {
            if alts.len() == 2 {
                if let (Some(a0), Some(a1)) = (alts[0].as_arm(), alts[1].as_arm()) {
                    let is_some_id = matches!(&a0.pat, ast::Pat::Con(cp, args, _)
                        if cp.segments.last().is_some_and(|s| s.text == "Some")
                        && args.len() == 1
                        && matches!(&args[0], ast::Pat::Var(v, _) if term_var_spelling(&a0.body).as_deref() == Some(v.text.as_str())));
                    let is_none_def = matches!(&a1.pat, ast::Pat::Con(cp, args, _)
                        if cp.segments.last().is_some_and(|s| s.text == "None") && args.is_empty());
                    if is_some_id && is_none_def {
                        out.push(LintFinding {
                            code: "slop/reinvented-stdlib".to_string(),
                            pack: "slop".to_string(),
                            severity: LintSeverity::Hint,
                            policy: FixPolicy::Suggested,
                            file: u.display_file.clone(),
                            module: u.module_name.clone(),
                            span,
                            key: format!("{}::{fname}::option-from", u.module_name),
                            message: format!(
                                "helper `{fname}` re-implements `data/option.from` (`from default opt`)"
                            ),
                            guidance: "reuse `data/option (from)` instead of defining local unwrapping helpers".to_string(),
                            picture: None,
                            fix: None,
                        });
                    }
                }
            }
        }
    }
}

fn summarize_do_sequence(stmts: &[ast::DoStmt]) -> String {
    let mut parts = Vec::with_capacity(stmts.len());
    for st in stmts {
        match st {
            ast::DoStmt::Bind { term, .. } | ast::DoStmt::Expr { term, .. } => {
                let mut calls = BTreeSet::new();
                let mut ml = 0;
                walk_term_calls_and_max_line(term, &mut calls, &mut ml);
                parts.push(calls.into_iter().collect::<Vec<_>>().join("+"));
            }
            ast::DoStmt::Let { .. } => parts.push("let".to_string()),
            _ => parts.push("stmt".to_string()),
        }
    }
    parts.join(";")
}

/// 12. `slop/structural-clone`: alpha-normalized AST skeleton hashing across
/// package functions (`>= 8` AST nodes) to catch copy-pasted AI duplicate functions!
fn check_structural_clones(ctx: &LintContext, out: &mut Vec<LintFinding>) {
    let mut by_shape: BTreeMap<String, Vec<(String, String, String, crate::lexer::Span)>> =
        BTreeMap::new();

    for u in &ctx.units {
        if u.module_name.contains("test") || u.display_file.contains("tests/") {
            continue;
        }
        collect_fn_shapes(u, &u.ast.decls, &mut by_shape);
    }

    for (_shape, mut group) in by_shape {
        group.dedup_by(|a, b| a.2 == b.2);
        if group.len() < 2 {
            continue;
        }
        let (file, module, first_qual, sp) = &group[0];
        let peers: Vec<&str> = group[1..].iter().map(|(_, _, q, _)| q.as_str()).collect();
        out.push(LintFinding {
            code: "slop/structural-clone".to_string(),
            pack: "slop".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Architectural,
            file: file.clone(),
            module: module.clone(),
            span: *sp,
            key: format!(
                "clone{{{}}}",
                group.iter().map(|(_, _, q, _)| q.as_str()).collect::<Vec<_>>().join(",")
            ),
            message: format!(
                "`{first_qual}` is an alpha-equivalent structural clone of {}",
                peers.join(", ")
            ),
            guidance: "consolidate duplicate alpha-equivalent implementations into one shared function"
                .to_string(),
            picture: None,
            fix: None,
        });
    }
}

fn collect_fn_shapes(
    u: &LintUnit,
    decls: &[ast::Decl],
    by_shape: &mut BTreeMap<String, Vec<(String, String, String, crate::lexer::Span)>>,
) {
    for d in decls {
        match d {
            ast::Decl::Attributed { inner, .. } => {
                collect_fn_shapes(u, std::slice::from_ref(inner), by_shape);
            }
            ast::Decl::Equation { eq, .. } if eq.locals.is_empty() && !eq.pats.is_empty() => {
                let mut env = HashMap::new();
                for (i, p) in eq.pats.iter().enumerate() {
                    bind_pat_alpha(p, &mut env, &mut (i + 1));
                }
                let mut nodes = 0usize;
                let mut buf = String::new();
                alpha_fingerprint(&eq.body, &mut env, &mut nodes, &mut buf);
                if nodes >= 8 {
                    let qual = format!("{}::{}", u.module_name, eq.name.text);
                    by_shape.entry(buf).or_default().push((
                        u.display_file.clone(),
                        u.module_name.clone(),
                        qual,
                        eq.span,
                    ));
                }
            }
            _ => {}
        }
    }
}

fn bind_pat_alpha(pat: &ast::Pat, env: &mut HashMap<String, usize>, next: &mut usize) {
    match pat {
        ast::Pat::Var(n, _) => {
            let id = *next;
            *next += 1;
            env.insert(n.text.clone(), id);
        }
        ast::Pat::Con(_, ps, _) | ast::Pat::Tuple(ps, _) | ast::Pat::List(ps, _) => {
            for p in ps {
                bind_pat_alpha(p, env, next);
            }
        }
        ast::Pat::Cons(a, b, _) => {
            bind_pat_alpha(a, env, next);
            bind_pat_alpha(b, env, next);
        }
        ast::Pat::As(n, inner, _) => {
            let id = *next;
            *next += 1;
            env.insert(n.text.clone(), id);
            bind_pat_alpha(inner, env, next);
        }
        _ => {}
    }
}

fn alpha_fingerprint(
    term: &ast::Term,
    env: &mut HashMap<String, usize>,
    nodes: &mut usize,
    out: &mut String,
) {
    *nodes += 1;
    match term {
        ast::Term::Var(vp) => {
            if vp.quals.is_empty() {
                if let Some(id) = env.get(&vp.name.text) {
                    out.push_str(&format!("$v{id};"));
                    return;
                }
            }
            out.push_str(&format!(
                "V({});",
                term_var_spelling(term).unwrap_or_default()
            ));
        }
        ast::Term::Con(cp) => out.push_str(&format!("C({});", cp.parts().join("/"))),
        ast::Term::Int(n, _) => out.push_str(&format!("I({n});")),
        ast::Term::Str(s, _) => out.push_str(&format!("S({s});")),
        ast::Term::Unit(_) => out.push_str("U;"),
        ast::Term::App(h, args, _) => {
            out.push_str("App(");
            alpha_fingerprint(h, env, nodes, out);
            for a in args {
                alpha_fingerprint(a, env, nodes, out);
            }
            out.push(')');
        }
        ast::Term::Infix(ts, ops, _) => {
            out.push_str("Infix(");
            for o in ops {
                out.push_str(&o.text);
                out.push(',');
            }
            for t in ts {
                alpha_fingerprint(t, env, nodes, out);
            }
            out.push(')');
        }
        ast::Term::If { cond, then, els, .. } => {
            out.push_str("If(");
            alpha_fingerprint(cond, env, nodes, out);
            alpha_fingerprint(then, env, nodes, out);
            alpha_fingerprint(els, env, nodes, out);
            out.push(')');
        }
        ast::Term::Case(s, alts, _) => {
            out.push_str("Case(");
            alpha_fingerprint(s, env, nodes, out);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    let mut sub = env.clone();
                    let mut nxt = sub.len() + 1;
                    bind_pat_alpha(&arm.pat, &mut sub, &mut nxt);
                    alpha_fingerprint(&arm.body, &mut sub, nodes, out);
                }
            }
            out.push(')');
        }
        ast::Term::Proj(b, f, _) => {
            out.push_str(&format!("P(.{}(", f.text));
            alpha_fingerprint(b, env, nodes, out);
            out.push_str("))");
        }
        _ => out.push_str("Other;"),
    }
}
