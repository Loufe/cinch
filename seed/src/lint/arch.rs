//! Pillar 1 (`arch/*`): Ousterhoutian deep-module architecture & `deslop`
//! structural checks (`design/lint-and-deslop.md` §4).

use crate::ast;
use crate::lexer::Span;
use crate::lint::{
    collect_exported_names, resolve_callee_candidates, LintContext, LintFinding, LintFix, LintUnit,
    HELD_IN_MIND,
};
use crate::lint_baseline::LintSeverity;
use crate::picture::{DiagPicture, FixPolicy};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub fn check_arch(ctx: &LintContext) -> Vec<LintFinding> {
    let mut out = Vec::new();
    check_sibling_cycles(ctx, &mut out);
    check_definition_tangles(ctx, &mut out);
    check_field_leaks(ctx, &mut out);
    for u in &ctx.units {
        check_shallow_module(ctx, u, &mut out);
        check_imports_and_frontiers(ctx, u, &mut out);
        check_missing_export_list(u, &mut out);
        check_module_and_dir_budgets(u, &mut out);
        check_fn_complexity(ctx, u, &mut out);
    }
    out
}

/// 1. `arch/sibling-cycle`: Tarjan SCC over intra-package module imports + minimum-weight cut.
fn check_sibling_cycles(ctx: &LintContext, out: &mut Vec<LintFinding>) {
    let mut unit_by_mod: HashMap<&str, &LintUnit> = HashMap::new();
    let mut scc_exempt: HashSet<&str> = HashSet::new();
    for u in &ctx.units {
        unit_by_mod.insert(u.module_name.as_str(), u);
        if u.ast
            .inner_attrs
            .iter()
            .any(|a| a.name() == "module-scc" && a.args.as_deref().is_some_and(|s| !s.trim().is_empty()))
        {
            scc_exempt.insert(u.module_name.as_str());
        }
    }

    let mut adj: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for u in &ctx.units {
        let entry = adj.entry(u.module_name.clone()).or_default();
        for imp in &u.ast.imports {
            let target = imp.path.parts().join("/");
            if target != u.module_name && ctx.package_modules.contains(&target) {
                let weight = if imp.members.is_empty() { 1 } else { imp.members.len() };
                *entry.entry(target).or_insert(0) += weight.max(1);
            }
        }
    }

    let sccs = tarjan_sccs(&adj);
    for mut comp in sccs {
        if comp.len() < 2 {
            continue;
        }
        comp.sort();
        if comp.iter().all(|m| scc_exempt.contains(m.as_str())) {
            continue;
        }
        let comp_set: BTreeSet<&str> = comp.iter().map(String::as_str).collect();
        let mut cycle_edges: Vec<(String, String, usize)> = Vec::new();
        for i in 0..comp.len() {
            let from = &comp[i];
            let next = &comp[(i + 1) % comp.len()];
            let w = adj
                .get(from)
                .and_then(|m| m.get(next))
                .copied()
                .unwrap_or_else(|| {
                    adj.get(from)
                        .and_then(|m| {
                            m.iter()
                                .find(|(k, _)| comp_set.contains(k.as_str()))
                                .map(|(_, v)| *v)
                        })
                        .unwrap_or(1)
                });
            let actual_to = if adj.get(from).is_some_and(|m| m.contains_key(next)) {
                next.clone()
            } else {
                adj.get(from)
                    .and_then(|m| {
                        m.keys()
                            .find(|k| comp_set.contains(k.as_str()))
                            .cloned()
                    })
                    .unwrap_or_else(|| next.clone())
            };
            cycle_edges.push((from.clone(), actual_to, w));
        }
        let min_cut = cycle_edges
            .iter()
            .min_by_key(|(_, _, w)| *w)
            .map(|(a, b, _)| (a.clone(), b.clone()))
            .unwrap_or_else(|| (comp[0].clone(), comp[1].clone()));
        let anchor = unit_by_mod.get(comp[0].as_str());
        let (file, span) = anchor
            .map(|u| (u.display_file.clone(), u.ast.span))
            .unwrap_or_else(|| (format!("{}.cinch", comp[0]), Span::new(1, 1)));
        let key = format!("{{{}}}", comp.join(","));
        out.push(LintFinding {
            code: "arch/sibling-cycle".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file,
            module: comp[0].clone(),
            span,
            key,
            message: format!(
                "circular dependency across {} sibling module(s): {}",
                comp.len(),
                comp.join(" <-> ")
            ),
            guidance: format!(
                "extract shared data contracts into a leaf `*/types` module or invert `{}` -> `{}` (minimum cut)",
                min_cut.0, min_cut.1
            ),
            picture: Some(DiagPicture::Cycle {
                edges: cycle_edges,
                min_cut,
            }),
            fix: None,
        });
    }
}

use std::collections::HashSet;

/// 2. `arch/tangle`: function-level SCC spanning > `HELD_IN_MIND` (7) functions.
fn check_definition_tangles(ctx: &LintContext, out: &mut Vec<LintFinding>) {
    let mut adj: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for (qual, fn_sum) in &ctx.functions {
        let entry = adj.entry(qual.clone()).or_default();
        for raw_call in &fn_sum.direct_calls {
            for tgt in
                resolve_callee_candidates(&fn_sum.module, raw_call, &ctx.functions, &ctx.fns_by_short_name)
            {
                if &tgt != qual {
                    *entry.entry(tgt).or_insert(0) += 1;
                }
            }
        }
    }
    for mut comp in tarjan_sccs(&adj) {
        if comp.len() <= HELD_IN_MIND {
            continue;
        }
        comp.sort();
        let Some(first_fn) = ctx.functions.get(&comp[0]) else {
            continue;
        };
        let mut edges = Vec::new();
        for i in 0..comp.len().min(6) {
            let a = &comp[i];
            let b = &comp[(i + 1) % comp.len().min(6)];
            edges.push((a.clone(), b.clone(), 1));
        }
        let min_cut = (edges[0].0.clone(), edges[0].1.clone());
        out.push(LintFinding {
            code: "arch/tangle".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: first_fn.file.clone(),
            module: first_fn.module.clone(),
            span: first_fn.span,
            key: format!("{{{}}}", comp.join(",")),
            message: format!(
                "mutually recursive definition tangle of {} functions exceeds cognitive limit ({HELD_IN_MIND})",
                comp.len()
            ),
            guidance: "break the mutual cycle via a data-driven dispatch table or stratified pass boundary".to_string(),
            picture: Some(DiagPicture::Cycle { edges, min_cut }),
            fix: None,
        });
    }
}

/// 3. `arch/field-leak`: external `.field` projection or record update on non-DTO records.
fn check_field_leaks(ctx: &LintContext, out: &mut Vec<LintFinding>) {
    // `(record_qual, field) -> BTreeMap<caller_mod, (count, first_file, first_span)>`
    let mut external_uses: BTreeMap<(String, String), BTreeMap<String, (usize, String, Span)>> =
        BTreeMap::new();

    for u in &ctx.units {
        let mut projections: Vec<(String, Span)> = Vec::new();
        collect_module_field_projections(&u.ast.decls, &mut projections);
        for (field, sp) in projections {
            let Some(owners) = ctx.field_owners.get(&field) else {
                continue;
            };
            // Only attribute unambiguous single-owner domain record fields to avoid false positives!
            if owners.len() != 1 {
                continue;
            }
            let rec_qual = &owners[0];
            let Some(rec) = ctx.records.get(rec_qual) else {
                continue;
            };
            if rec.is_dto || rec.owner_module == u.module_name {
                continue;
            }
            // Submodules under the same prefix (e.g. `foo/types` read by `foo/engine`) are package-internal contracts.
            if rec.owner_module.ends_with("/types") || rec.owner_module.ends_with("/syntax") {
                continue;
            }
            let entry = external_uses
                .entry((rec_qual.clone(), field))
                .or_default()
                .entry(u.module_name.clone())
                .or_insert_with(|| (0, u.display_file.clone(), sp));
            entry.0 += 1;
        }
    }

    let mut leaked_fields_by_rec: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (rec_qual, field) in external_uses.keys() {
        leaked_fields_by_rec
            .entry(rec_qual.clone())
            .or_default()
            .insert(field.clone());
    }

    for ((rec_qual, field), callers_map) in external_uses {
        if callers_map.len() < 2 {
            // Require >= 2 external modules projecting a non-DTO record's field (`Spread` topology).
            continue;
        }
        let Some(rec) = ctx.records.get(&rec_qual) else {
            continue;
        };
        let callers: Vec<(String, usize)> = callers_map
            .iter()
            .map(|(m, (cnt, _, _))| (m.clone(), *cnt))
            .collect();
        let (_, first_file, first_span) = callers_map.values().next().unwrap().clone();
        let leaked_set = &leaked_fields_by_rec[&rec_qual];
        let sibling_leaks: Vec<String> = rec
            .fields
            .iter()
            .filter(|f| *f != &field && leaked_set.contains(*f))
            .cloned()
            .collect();
        let kept_private: Vec<String> = rec
            .fields
            .iter()
            .filter(|f| !leaked_set.contains(*f))
            .cloned()
            .collect();
        out.push(LintFinding {
            code: "arch/field-leak".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: first_file,
            module: rec.owner_module.clone(),
            span: first_span,
            key: format!("{rec_qual}.{field}"),
            message: format!(
                "internal field `{}.{field}` is projected directly across {} external modules",
                rec.type_name,
                callers.len()
            ),
            guidance: format!(
                "export `{}` abstractly (`export {}` without `(..)`) and move domain invariants into `{}`",
                rec.type_name, rec.type_name, rec.owner_module
            ),
            picture: Some(DiagPicture::Spread {
                owner: rec.type_name.clone(),
                field,
                callers,
                sibling_leaks,
                kept_private,
            }),
            fix: None,
        });
    }
}

fn collect_module_field_projections(decls: &[ast::Decl], out: &mut Vec<(String, Span)>) {
    for d in decls {
        match d {
            ast::Decl::Attributed { inner, .. } => {
                collect_module_field_projections(std::slice::from_ref(inner), out);
            }
            ast::Decl::Equation { eq, .. } => {
                collect_term_projections(&eq.body, out);
                for ld in &eq.locals {
                    if let ast::LocalDecl::Eq { body, .. }
                    | ast::LocalDecl::Bind { body, .. }
                    | ast::LocalDecl::Lazy { body, .. } = ld
                    {
                        collect_term_projections(body, out);
                    }
                }
            }
            ast::Decl::Instance(inst) => {
                for eq in &inst.methods {
                    collect_term_projections(&eq.body, out);
                }
            }
            _ => {}
        }
    }
}

fn collect_term_projections(term: &ast::Term, out: &mut Vec<(String, Span)>) {
    match term {
        ast::Term::Proj(base, field, sp) => {
            out.push((field.text.clone(), *sp));
            collect_term_projections(base, out);
        }
        ast::Term::Record {
            spread,
            fields,
            span: sp,
            ..
        } => {
            if let Some(s) = spread {
                collect_term_projections(s, out);
                for f in fields {
                    if let ast::RecordFieldInit::Field { path, value, .. } = f {
                        if let Some(ast::OpticSeg::Field(n)) = path.first() {
                            out.push((n.text.clone(), *sp));
                        }
                        if let Some(v) = value {
                            collect_term_projections(v, out);
                        }
                    }
                }
            } else {
                for f in fields {
                    if let ast::RecordFieldInit::Field { value: Some(v), .. } = f {
                        collect_term_projections(v, out);
                    }
                }
            }
        }
        ast::Term::App(f, args, _) => {
            collect_term_projections(f, out);
            for a in args {
                collect_term_projections(a, out);
            }
        }
        ast::Term::Lam(_, b, _)
        | ast::Term::Neg(b, _)
        | ast::Term::Ann(b, _, _)
        | ast::Term::TypeApp(b, _, _) => collect_term_projections(b, out),
        ast::Term::Let(lds, b, _) | ast::Term::Letrec(lds, b, _) => {
            for ld in lds {
                if let ast::LocalDecl::Eq { body, .. }
                | ast::LocalDecl::Bind { body, .. }
                | ast::LocalDecl::Lazy { body, .. } = ld
                {
                    collect_term_projections(body, out);
                }
            }
            collect_term_projections(b, out);
        }
        ast::Term::If { cond, then, els, .. } => {
            collect_term_projections(cond, out);
            collect_term_projections(then, out);
            collect_term_projections(els, out);
        }
        ast::Term::Case(s, alts, _) => {
            collect_term_projections(s, out);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    if let Some(g) = &arm.guard {
                        collect_term_projections(g, out);
                    }
                    collect_term_projections(&arm.body, out);
                }
            }
        }
        ast::Term::Infix(ts, _, _) | ast::Term::Tuple(ts, _) | ast::Term::List(ts, _) => {
            for t in ts {
                collect_term_projections(t, out);
            }
        }
        ast::Term::Do { stmts, .. } => {
            for st in stmts {
                match st {
                    ast::DoStmt::Bind { term: t, .. } | ast::DoStmt::Expr { term: t, .. } => {
                        collect_term_projections(t, out);
                    }
                    ast::DoStmt::Let { decls, .. } => {
                        for ld in decls {
                            if let ast::LocalDecl::Eq { body, .. }
                            | ast::LocalDecl::Bind { body, .. }
                            | ast::LocalDecl::Lazy { body, .. } = ld
                            {
                                collect_term_projections(body, out);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

/// 4. `arch/shallow-module`: Ousterhoutian depth check (`shown > 7 && hidden <= shown`).
fn check_shallow_module(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    if is_exempt_surface_module(&u.module_name) {
        return;
    }
    let mut shown = 0usize;
    let mut hidden = 0usize;
    for fn_sum in ctx.functions.values() {
        if fn_sum.module != u.module_name
            || fn_sum.is_instance_method
            || fn_sum.is_passthrough.is_some()
        {
            continue;
        }
        if fn_sum.is_exported {
            shown += 1;
        } else {
            hidden += 1;
        }
    }
    if shown > HELD_IN_MIND && hidden <= shown {
        out.push(LintFinding {
            code: "arch/shallow-module".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: u.ast.span,
            key: u.module_name.clone(),
            message: format!(
                "shallow module `{}` exposes {shown} working functions while hiding only {hidden}",
                u.module_name
            ),
            guidance: "narrow the public export surface behind fewer deep entry points or split pure vocabulary types into `*/types`".to_string(),
            picture: Some(DiagPicture::DepthBars {
                shown,
                hidden,
                threshold: HELD_IN_MIND,
            }),
            fix: None,
        });
    }
}

fn is_exempt_surface_module(m: &str) -> bool {
    m == "Main"
        || m == "prelude"
        || m.ends_with("/types")
        || m.ends_with("/syntax")
        || m.ends_with("/names")
        || m.contains("test")
}

/// 5. `arch/internal-frontier`, 7. `arch/wide-import-closure`, 12. `arch/canonical-import-alias`.
fn check_imports_and_frontiers(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    let is_test_mod = u.module_name.contains("test") || u.display_file.contains("tests/");
    let mut intra_pkg_imports = 0usize;

    for imp in &u.ast.imports {
        let target = imp.path.parts().join("/");
        if ctx.package_modules.contains(&target) {
            intra_pkg_imports += 1;
        }

        // `arch/internal-frontier`: `<a>/internal/**` imported outside `<a>/**` (except tests).
        if !is_test_mod {
            if let Some((owner_pkg, _)) = target.split_once("/internal") {
                let allowed = u.module_name == owner_pkg
                    || u.module_name.starts_with(&format!("{owner_pkg}/"));
                if !allowed {
                    out.push(LintFinding {
                        code: "arch/internal-frontier".to_string(),
                        pack: "arch".to_string(),
                        severity: LintSeverity::Error,
                        policy: FixPolicy::Architectural,
                        file: u.display_file.clone(),
                        module: u.module_name.clone(),
                        span: imp.span,
                        key: format!("{}->{}", u.module_name, target),
                        message: format!(
                            "module `{}` crosses internal package frontier by importing `{target}`",
                            u.module_name
                        ),
                        guidance: format!(
                            "import the public facade `{owner_pkg}` instead of `{target}`"
                        ),
                        picture: None,
                        fix: None,
                    });
                }
            }
        }

        // `arch/canonical-import-alias`: `import foo/bar as baz` where `baz != bar`.
        if let Some(alias) = &imp.alias {
            let last_seg = imp.path.segments.last().map(|s| s.text.as_str()).unwrap_or("");
            if !last_seg.is_empty() && alias.text != last_seg && imp.args.is_empty() {
                out.push(LintFinding {
                    code: "arch/canonical-import-alias".to_string(),
                    pack: "arch".to_string(),
                    severity: LintSeverity::Hint,
                    policy: FixPolicy::Suggested,
                    file: u.display_file.clone(),
                    module: u.module_name.clone(),
                    span: alias.span,
                    key: format!("{}::import-as({target}=>{})", u.module_name, alias.text),
                    message: format!(
                        "non-canonical import alias `as {}` for `{target}` (expected `as {last_seg}` or direct `{last_seg}/...`)",
                        alias.text
                    ),
                    guidance: format!(
                        "use canonical module qualifier `{last_seg}` (`import {target} as {last_seg}`)"
                    ),
                    picture: None,
                    fix: Some(LintFix {
                        line: imp.span.line(),
                        target: format!("as {}", alias.text),
                        replacement: format!("as {last_seg}"),
                        description: format!("use canonical qualifier `{last_seg}`"),
                    }),
                });
            }
        }
    }

    if intra_pkg_imports > 12 && !u.module_name.ends_with("pipeline") && u.module_name != "Main" {
        out.push(LintFinding {
            code: "arch/wide-import-closure".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: u.ast.span,
            key: format!("{}::<=12", u.module_name),
            message: format!(
                "module `{}` imports {intra_pkg_imports} sibling package modules (limit: 12)",
                u.module_name
            ),
            guidance: "narrow direct dependencies or split driver orchestration from domain logic"
                .to_string(),
            picture: Some(DiagPicture::Bar {
                label: "imports".to_string(),
                actual: intra_pkg_imports,
                limit: 12,
                unit: "intra-pkg modules".to_string(),
            }),
            fix: None,
        });
    }
}

/// 6. `arch/missing-export-list`.
fn check_missing_export_list(u: &LintUnit, out: &mut Vec<LintFinding>) {
    if u.module_name == "Main"
        || u.module_name.contains("test")
        || u.display_file.contains("tests/")
        || u.display_file.contains("examples/")
    {
        return;
    }
    let has_main = u.ast.decls.iter().any(|d| match d {
        ast::Decl::Equation { eq, .. } => eq.name.text == "main",
        ast::Decl::Attributed { inner, .. } => {
            matches!(inner.as_ref(), ast::Decl::Equation { eq, .. } if eq.name.text == "main")
        }
        _ => false,
    });
    if has_main {
        return;
    }
    if collect_exported_names(&u.ast).is_none() && !u.ast.decls.is_empty() {
        out.push(LintFinding {
            code: "arch/missing-export-list".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: u.ast.span,
            key: u.module_name.clone(),
            message: format!(
                "library module `{}` has no explicit `export` declaration (leaks every top-level binding)",
                u.module_name
            ),
            guidance: "declare an explicit `export ...` surface at the top of the module".to_string(),
            picture: None,
            fix: None,
        });
    }
}

/// 8. `arch/long-module` (> 2,000 LOC) & 9. `arch/wide-directory` (> 15 `.cinch` siblings).
fn check_module_and_dir_budgets(u: &LintUnit, out: &mut Vec<LintFinding>) {
    if u.line_count > 2000 {
        out.push(LintFinding {
            code: "arch/long-module".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Warning,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: u.ast.span,
            key: u.module_name.clone(),
            message: format!(
                "module `{}` is {} lines long (budget: 2,000 LOC)",
                u.module_name, u.line_count
            ),
            guidance: "split cohesive submodules before appending further logic".to_string(),
            picture: Some(DiagPicture::Bar {
                label: "LOC".to_string(),
                actual: u.line_count,
                limit: 2000,
                unit: "lines".to_string(),
            }),
            fix: None,
        });
    }
    if u.dir_sibling_count > 15 {
        out.push(LintFinding {
            code: "arch/wide-directory".to_string(),
            pack: "arch".to_string(),
            severity: LintSeverity::Hint,
            policy: FixPolicy::Architectural,
            file: u.display_file.clone(),
            module: u.module_name.clone(),
            span: Span::new(1, 1),
            key: format!("dir::{}", u.dir_path),
            message: format!(
                "directory `{}` contains {} sibling `.cinch` files (limit: 15)",
                u.dir_path, u.dir_sibling_count
            ),
            guidance: "group related modules into focused subpackages".to_string(),
            picture: Some(DiagPicture::Bar {
                label: "siblings".to_string(),
                actual: u.dir_sibling_count,
                limit: 15,
                unit: "modules".to_string(),
            }),
            fix: None,
        });
    }
}

/// 10. `arch/long-function` (> 80 LOC) & 11. `arch/many-params` (> 5 explicit parameters).
fn check_fn_complexity(ctx: &LintContext, u: &LintUnit, out: &mut Vec<LintFinding>) {
    for fn_sum in ctx.functions.values() {
        if fn_sum.module != u.module_name {
            continue;
        }
        if fn_sum.line_count > 80 {
            out.push(LintFinding {
                code: "arch/long-function".to_string(),
                pack: "arch".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: fn_sum.qualified.clone(),
                message: format!(
                    "function `{}` spans {} lines (guideline: <= 80 LOC)",
                    fn_sum.name, fn_sum.line_count
                ),
                guidance: "decompose dispatch arms or pipeline stages into named helpers".to_string(),
                picture: Some(DiagPicture::Bar {
                    label: "fn LOC".to_string(),
                    actual: fn_sum.line_count,
                    limit: 80,
                    unit: "lines".to_string(),
                }),
                fix: None,
            });
        }
        if fn_sum.param_count > 5 && !fn_sum.is_instance_method {
            out.push(LintFinding {
                code: "arch/many-params".to_string(),
                pack: "arch".to_string(),
                severity: LintSeverity::Hint,
                policy: FixPolicy::Architectural,
                file: fn_sum.file.clone(),
                module: fn_sum.module.clone(),
                span: fn_sum.span,
                key: fn_sum.qualified.clone(),
                message: format!(
                    "function `{}` takes {} explicit parameters (guideline: <= 5)",
                    fn_sum.name, fn_sum.param_count
                ),
                guidance: "bundle cohesive context parameters into a domain record".to_string(),
                picture: Some(DiagPicture::Bar {
                    label: "params".to_string(),
                    actual: fn_sum.param_count,
                    limit: 5,
                    unit: "args".to_string(),
                }),
                fix: None,
            });
        }
    }
}

/// Deterministic Tarjan strongly connected components over directed graph `adj`.
pub fn tarjan_sccs(adj: &BTreeMap<String, BTreeMap<String, usize>>) -> Vec<Vec<String>> {
    struct State<'a> {
        adj: &'a BTreeMap<String, BTreeMap<String, usize>>,
        index: usize,
        indices: HashMap<String, usize>,
        lowlink: HashMap<String, usize>,
        stack: Vec<String>,
        on_stack: HashSet<String>,
        sccs: Vec<Vec<String>>,
    }

    fn strongconnect(v: &str, st: &mut State<'_>) {
        let idx = st.index;
        st.index += 1;
        st.indices.insert(v.to_string(), idx);
        st.lowlink.insert(v.to_string(), idx);
        st.stack.push(v.to_string());
        st.on_stack.insert(v.to_string());

        if let Some(neighbors) = st.adj.get(v) {
            for w in neighbors.keys() {
                if !st.indices.contains_key(w) {
                    strongconnect(w, st);
                    let lw = st.lowlink[w];
                    let lv = st.lowlink[v];
                    if lw < lv {
                        st.lowlink.insert(v.to_string(), lw);
                    }
                } else if st.on_stack.contains(w) {
                    let iw = st.indices[w];
                    let lv = st.lowlink[v];
                    if iw < lv {
                        st.lowlink.insert(v.to_string(), iw);
                    }
                }
            }
        }

        if st.lowlink[v] == st.indices[v] {
            let mut comp = Vec::new();
            while let Some(w) = st.stack.pop() {
                st.on_stack.remove(&w);
                let done = w == v;
                comp.push(w);
                if done {
                    break;
                }
            }
            st.sccs.push(comp);
        }
    }

    let mut st = State {
        adj,
        index: 0,
        indices: HashMap::new(),
        lowlink: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        sccs: Vec::new(),
    };
    for node in adj.keys() {
        if !st.indices.contains_key(node) {
            strongconnect(node, &mut st);
        }
    }
    st.sccs
}
