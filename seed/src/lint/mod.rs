//! Native `cinch lint` and `cinch fix` engine (`design/lint-and-deslop.md` and
//! `design/hlint-catalog.md`).
//!
//! Combines four pillars:
//! - `arch/*` (`deslop` & Ousterhoutian deep-module architecture with `DiagPicture`s)
//! - `perf/*`, `sql/*`, `test/*` (interprocedural runtime hazards, N+1, resource scopes)
//! - `idiom/*` (wholesale upstream HLint AST passes + algebraic & MWB rules)
//! - `slop/*` (AI-slop, totality/proof dodges, sentinel swallows, structural clones)

pub mod arch;
pub mod hlint;
pub mod perf;
pub mod slop;

use crate::ast;
use crate::lexer::{self, Span};
use crate::lint_baseline::{
    baseline_covers, discover_lint_rule_files, parse_baseline, parse_package_lint_config,
    ratchet_baseline, render_baseline, BaselineEntry, LintConfig, LintSeverity,
};
use crate::picture::{render_picture, DiagPicture, FixPolicy};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const HELD_IN_MIND: usize = 7;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFix {
    /// 1-based line number in `file` where the target expression starts.
    pub line: u32,
    /// Exact source snippet on `line` (or spanning lines from `line`) to replace.
    pub target: String,
    /// Replacement Cinch fragment.
    pub replacement: String,
    /// Human-readable description of the rewrite.
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintFinding {
    pub code: String,
    pub pack: String,
    pub severity: LintSeverity,
    pub policy: FixPolicy,
    pub file: String,
    pub module: String,
    pub span: Span,
    /// Stable semantic identity key for `.cinch-lint.baseline` (never a line number).
    pub key: String,
    pub message: String,
    pub guidance: String,
    pub picture: Option<DiagPicture>,
    pub fix: Option<LintFix>,
}

#[derive(Clone, Debug)]
pub struct LintUnit {
    pub file: PathBuf,
    pub display_file: String,
    pub module_name: String,
    pub source: String,
    pub line_count: usize,
    pub dir_path: String,
    pub dir_sibling_count: usize,
    pub ast: ast::Module,
}

#[derive(Clone, Debug)]
pub struct RecordInfo {
    pub owner_module: String,
    pub type_name: String,
    pub fields: Vec<String>,
    pub is_dto: bool,
    pub is_single_field_unannotated: bool,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct SumAdtInfo {
    pub owner_module: String,
    pub type_name: String,
    pub ctors: Vec<String>,
    pub is_open: bool,
}

#[derive(Clone, Debug)]
pub struct FnSummary {
    pub module: String,
    pub name: String,
    pub qualified: String,
    pub file: String,
    pub span: Span,
    pub is_exported: bool,
    pub is_instance_method: bool,
    pub is_passthrough: Option<String>,
    pub param_count: usize,
    pub line_count: usize,
    pub effects: BTreeSet<String>,
    pub attrs: Vec<String>,
    pub direct_calls: BTreeSet<String>,
    pub has_linear_param: bool,
    pub has_float_sig: bool,
    pub bool_param_count: usize,
    pub returns_string_error: bool,
}

/// Shared cross-module index built once per lint invocation.
pub struct LintContext {
    pub units: Vec<LintUnit>,
    pub config: LintConfig,
    pub package_modules: BTreeSet<String>,
    pub records: HashMap<String, RecordInfo>,
    pub field_owners: HashMap<String, Vec<String>>,
    pub sum_adts: HashMap<String, SumAdtInfo>,
    pub ctor_to_adt: HashMap<String, String>,
    pub functions: HashMap<String, FnSummary>,
    pub fns_by_short_name: HashMap<String, Vec<String>>,
    /// Transitive closure of `(effects_or_hazards, sample_callee)` per `qualified` fn.
    pub transitive_hazards: HashMap<String, Vec<(String, String)>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintOutputFormat {
    Human,
    Agent,
    Json,
    Sarif,
}

#[derive(Clone, Debug)]
pub struct LintCliOptions {
    pub paths: Vec<PathBuf>,
    pub warn: Vec<String>,
    pub deny: Vec<String>,
    pub allow: Vec<String>,
    pub only_packs: Vec<String>,
    pub baseline_path: Option<PathBuf>,
    pub update_baseline: bool,
    pub ratchet: bool,
    pub diff_rev: Option<String>,
    pub format: LintOutputFormat,
}

impl Default for LintCliOptions {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            warn: Vec::new(),
            deny: Vec::new(),
            allow: Vec::new(),
            only_packs: Vec::new(),
            baseline_path: None,
            update_baseline: false,
            ratchet: false,
            diff_rev: None,
            format: LintOutputFormat::Human,
        }
    }
}

pub fn parse_unit(file: &Path, root_dir: Option<&Path>, source: &str) -> Result<LintUnit, String> {
    let display_file = root_dir
        .and_then(|r| file.strip_prefix(r).ok())
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/");
    let inferred_mod = infer_module_name(file, root_dir);
    let raw_tokens = lexer::lex(source).map_err(|e| format!("{display_file}: {e}"))?;
    let laid_out = crate::layout::layout(raw_tokens).map_err(|e| format!("{display_file}: {e}"))?;
    let headers = crate::parser::fixity_headers_with_root(&laid_out, &inferred_mod)
        .map_err(|e| format!("{display_file}: {e}"))?;
    let ast = headers
        .into_iter()
        .next()
        .map(|(m, _)| m)
        .ok_or_else(|| format!("{display_file}: no module parsed"))?;
    let module_name = if ast.explicit_name && !ast.name.text.is_empty() {
        ast.name.text.clone()
    } else {
        inferred_mod
    };
    let dir_path = file
        .parent()
        .map(|p| {
            root_dir
                .and_then(|r| p.strip_prefix(r).ok())
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/")
        })
        .unwrap_or_else(|| ".".to_string());
    Ok(LintUnit {
        file: file.to_path_buf(),
        display_file,
        module_name,
        line_count: source.lines().count(),
        source: source.to_string(),
        dir_path,
        dir_sibling_count: 1,
        ast,
    })
}

fn infer_module_name(file: &Path, root_dir: Option<&Path>) -> String {
    let rel = root_dir
        .and_then(|r| file.strip_prefix(r).ok())
        .unwrap_or(file);
    let mut s = rel.with_extension("").to_string_lossy().replace('\\', "/");
    for prefix in ["src/", "compiler/", "packages/stdlib/"] {
        if let Some(stripped) = s.strip_prefix(prefix) {
            s = stripped.to_string();
            break;
        }
    }
    if s.is_empty() {
        "Main".to_string()
    } else {
        s
    }
}

pub fn build_context(mut units: Vec<LintUnit>, config: LintConfig) -> LintContext {
    let mut dir_counts: HashMap<String, usize> = HashMap::new();
    for u in &units {
        *dir_counts.entry(u.dir_path.clone()).or_insert(0) += 1;
    }
    for u in &mut units {
        if let Some(cnt) = dir_counts.get(&u.dir_path) {
            u.dir_sibling_count = *cnt;
        }
    }
    let package_modules: BTreeSet<String> = units.iter().map(|u| u.module_name.clone()).collect();
    let mut records = HashMap::new();
    let mut field_owners: HashMap<String, Vec<String>> = HashMap::new();
    let mut sum_adts = HashMap::new();
    let mut ctor_to_adt = HashMap::new();
    let mut functions: HashMap<String, FnSummary> = HashMap::new();
    let mut fns_by_short_name: HashMap<String, Vec<String>> = HashMap::new();

    for u in &units {
        let exported = collect_exported_names(&u.ast);
        let mut sigs: HashMap<String, (&ast::Type, Vec<String>)> = HashMap::new();
        collect_sigs_and_types(
            &u.module_name,
            &u.ast.decls,
            &[],
            &mut sigs,
            &mut records,
            &mut field_owners,
            &mut sum_adts,
            &mut ctor_to_adt,
        );
        collect_fn_summaries(
            u,
            &u.ast.decls,
            &[],
            exported.as_ref(),
            &sigs,
            false,
            &mut functions,
            &mut fns_by_short_name,
        );
    }

    let transitive_hazards = compute_transitive_hazards(&functions, &fns_by_short_name);

    LintContext {
        units,
        config,
        package_modules,
        records,
        field_owners,
        sum_adts,
        ctor_to_adt,
        functions,
        fns_by_short_name,
        transitive_hazards,
    }
}

pub fn collect_exported_names(m: &ast::Module) -> Option<BTreeSet<String>> {
    let mut has_export = false;
    let mut out = BTreeSet::new();
    fn walk(decls: &[ast::Decl], has_export: &mut bool, out: &mut BTreeSet<String>) {
        for d in decls {
            match d {
                ast::Decl::Export(exp) => {
                    *has_export = true;
                    for item in &exp.items {
                        match item {
                            ast::ExportItem::Name(n) => {
                                out.insert(n.text.clone());
                            }
                            ast::ExportItem::Member(cp) | ast::ExportItem::Full(cp) => {
                                if let Some(last) = cp.segments.last() {
                                    out.insert(last.text.clone());
                                }
                            }
                            ast::ExportItem::Module(_) => {}
                        }
                    }
                }
                ast::Decl::Attributed { inner, .. } => walk(std::slice::from_ref(inner), has_export, out),
                _ => {}
            }
        }
    }
    walk(&m.decls, &mut has_export, &mut out);
    if has_export {
        Some(out)
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_sigs_and_types<'a>(
    module: &str,
    decls: &'a [ast::Decl],
    outer_attrs: &[ast::Attribute],
    sigs: &mut HashMap<String, (&'a ast::Type, Vec<String>)>,
    records: &mut HashMap<String, RecordInfo>,
    field_owners: &mut HashMap<String, Vec<String>>,
    sum_adts: &mut HashMap<String, SumAdtInfo>,
    ctor_to_adt: &mut HashMap<String, String>,
) {
    for d in decls {
        match d {
            ast::Decl::Attributed { attrs, inner } => {
                let mut combined = outer_attrs.to_vec();
                combined.extend(attrs.iter().cloned());
                collect_sigs_and_types(
                    module,
                    std::slice::from_ref(inner),
                    &combined,
                    sigs,
                    records,
                    field_owners,
                    sum_adts,
                    ctor_to_adt,
                );
            }
            ast::Decl::ValueSig { name, ty, .. } => {
                let attr_names = outer_attrs.iter().map(|a| a.name()).collect();
                sigs.insert(name.text.clone(), (ty, attr_names));
            }
            ast::Decl::Data(data) => {
                let qual = format!("{module}::{}", data.name.text);
                let has_dto_derive = data.deriving.iter().any(|dv| {
                    dv.class.segments.last().is_some_and(|s| {
                        matches!(
                            s.text.as_str(),
                            "Serialize" | "Deserialize" | "ToJSON" | "FromJSON" | "Dto"
                        )
                    })
                });
                let has_dto_attr = outer_attrs
                    .iter()
                    .any(|a| matches!(a.name().as_str(), "dto" | "public-fields"));
                let has_repr_attr = outer_attrs
                    .iter()
                    .any(|a| a.name() == "repr" || a.name() == "newtype");
                match &data.body {
                    ast::DataBody::Record { fields, .. } => {
                        let mut fnames = Vec::new();
                        for f in fields {
                            if let ast::FieldDecl::Field(fi) = f {
                                fnames.push(fi.name.text.clone());
                                field_owners
                                    .entry(fi.name.text.clone())
                                    .or_default()
                                    .push(qual.clone());
                            }
                        }
                        let is_single_unann = fnames.len() == 1 && !has_repr_attr && !has_dto_derive;
                        records.insert(
                            qual,
                            RecordInfo {
                                owner_module: module.to_string(),
                                type_name: data.name.text.clone(),
                                fields: fnames,
                                is_dto: has_dto_derive || has_dto_attr,
                                is_single_field_unannotated: is_single_unann,
                                span: data.span,
                            },
                        );
                    }
                    ast::DataBody::Ctors(cs) => {
                        if !cs.is_empty() && !data.is_prop() {
                            let cnames: Vec<String> = cs.iter().map(|c| c.name.text.clone()).collect();
                            for cn in &cnames {
                                ctor_to_adt.insert(cn.clone(), qual.clone());
                            }
                            sum_adts.insert(
                                qual,
                                SumAdtInfo {
                                    owner_module: module.to_string(),
                                    type_name: data.name.text.clone(),
                                    ctors: cnames,
                                    is_open: false,
                                },
                            );
                        }
                    }
                }
            }
            ast::Decl::OpenData(od) => {
                let qual = format!("{module}::{}", od.name.text);
                let cnames: Vec<String> = od.ctors.iter().map(|c| c.name.text.clone()).collect();
                sum_adts.insert(
                    qual,
                    SumAdtInfo {
                        owner_module: module.to_string(),
                        type_name: od.name.text.clone(),
                        ctors: cnames,
                        is_open: true,
                    },
                );
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_fn_summaries(
    unit: &LintUnit,
    decls: &[ast::Decl],
    outer_attrs: &[ast::Attribute],
    exported: Option<&BTreeSet<String>>,
    sigs: &HashMap<String, (&ast::Type, Vec<String>)>,
    in_instance: bool,
    functions: &mut HashMap<String, FnSummary>,
    fns_by_short_name: &mut HashMap<String, Vec<String>>,
) {
    for d in decls {
        match d {
            ast::Decl::Attributed { attrs, inner } => {
                let mut combined = outer_attrs.to_vec();
                combined.extend(attrs.iter().cloned());
                collect_fn_summaries(
                    unit,
                    std::slice::from_ref(inner),
                    &combined,
                    exported,
                    sigs,
                    in_instance,
                    functions,
                    fns_by_short_name,
                );
            }
            ast::Decl::Instance(inst) => {
                for eq in &inst.methods {
                    record_equation_summary(
                        unit,
                        eq,
                        outer_attrs,
                        exported,
                        sigs,
                        true,
                        functions,
                        fns_by_short_name,
                    );
                }
            }
            ast::Decl::Equation { eq, .. } => {
                record_equation_summary(
                    unit,
                    eq,
                    outer_attrs,
                    exported,
                    sigs,
                    in_instance,
                    functions,
                    fns_by_short_name,
                );
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn record_equation_summary(
    unit: &LintUnit,
    eq: &ast::Equation,
    outer_attrs: &[ast::Attribute],
    exported: Option<&BTreeSet<String>>,
    sigs: &HashMap<String, (&ast::Type, Vec<String>)>,
    in_instance: bool,
    functions: &mut HashMap<String, FnSummary>,
    fns_by_short_name: &mut HashMap<String, Vec<String>>,
) {
    let fname = eq.name.text.clone();
    let qual = format!("{}::{fname}", unit.module_name);
    let mut direct_calls = BTreeSet::new();
    let mut max_line = eq.span.line();
    walk_term_calls_and_max_line(&eq.body, &mut direct_calls, &mut max_line);
    for loc in &eq.locals {
        match loc {
            ast::LocalDecl::Eq { body, .. }
            | ast::LocalDecl::Bind { body, .. }
            | ast::LocalDecl::Lazy { body, .. } => {
                walk_term_calls_and_max_line(body, &mut direct_calls, &mut max_line);
            }
            ast::LocalDecl::Sig { .. } => {}
        }
    }
    let line_span = (max_line.saturating_sub(eq.span.line()) + 1) as usize;
    let passthrough = detect_passthrough_target(eq);

    let mut effects = BTreeSet::new();
    let mut attrs: Vec<String> = outer_attrs.iter().map(|a| a.name()).collect();
    attrs.extend(eq.attrs.iter().map(|a| a.name()));
    let mut has_linear = false;
    let mut has_float = false;
    let mut bool_params = 0usize;
    let mut returns_string_err = false;
    let mut sig_arity = 0usize;

    if let Some((ty, sig_attrs)) = sigs.get(&fname) {
        for sa in sig_attrs {
            if !attrs.contains(sa) {
                attrs.push(sa.clone());
            }
        }
        inspect_type_signature(
            ty,
            &mut sig_arity,
            &mut effects,
            &mut has_linear,
            &mut has_float,
            &mut bool_params,
            &mut returns_string_err,
        );
    }

    let param_count = eq.pats.len().max(sig_arity);
    let is_exported = !in_instance && exported.is_none_or(|set| set.contains(&fname));

    if let Some(existing) = functions.get_mut(&qual) {
        existing.line_count += line_span;
        existing.direct_calls.extend(direct_calls);
        existing.is_passthrough = None;
        existing.param_count = existing.param_count.max(param_count);
    } else {
        fns_by_short_name
            .entry(fname.clone())
            .or_default()
            .push(qual.clone());
        functions.insert(
            qual.clone(),
            FnSummary {
                module: unit.module_name.clone(),
                name: fname,
                qualified: qual,
                file: unit.display_file.clone(),
                span: eq.span,
                is_exported,
                is_instance_method: in_instance,
                is_passthrough: passthrough,
                param_count,
                line_count: line_span,
                effects,
                attrs,
                direct_calls,
                has_linear_param: has_linear,
                has_float_sig: has_float,
                bool_param_count: bool_params,
                returns_string_error: returns_string_err,
            },
        );
    }
}

fn detect_passthrough_target(eq: &ast::Equation) -> Option<String> {
    if !eq.locals.is_empty() || eq.guard.is_some() || eq.pats.is_empty() {
        return None;
    }
    let mut param_names = Vec::new();
    for p in &eq.pats {
        match p {
            ast::Pat::Var(n, _) => param_names.push(n.text.as_str()),
            _ => return None,
        }
    }
    match &eq.body {
        ast::Term::App(head, args, _) if args.len() == param_names.len() => {
            let target = term_var_spelling(head)?;
            for (arg, expected) in args.iter().zip(param_names.iter()) {
                let actual = term_var_spelling(arg)?;
                if actual != *expected {
                    return None;
                }
            }
            Some(target)
        }
        _ => None,
    }
}

pub fn term_var_spelling(t: &ast::Term) -> Option<String> {
    match t {
        ast::Term::Var(vp) => {
            if vp.quals.is_empty() {
                Some(vp.name.text.clone())
            } else {
                let mut parts: Vec<&str> = vp.quals.iter().map(|q| q.text.as_str()).collect();
                parts.push(vp.name.text.as_str());
                Some(parts.join("/"))
            }
        }
        _ => None,
    }
}

fn inspect_type_signature(
    ty: &ast::Type,
    arity: &mut usize,
    effects: &mut BTreeSet<String>,
    has_linear: &mut bool,
    has_float: &mut bool,
    bool_params: &mut usize,
    returns_string_err: &mut bool,
) {
    match ty {
        ast::Type::Forall(_, body, _)
        | ast::Type::Constraint(_, body, _)
        | ast::Type::SpliceConstraint(_, body, _) => {
            inspect_type_signature(
                body,
                arity,
                effects,
                has_linear,
                has_float,
                bool_params,
                returns_string_err,
            );
        }
        ast::Type::Fun { mult, arg, res, .. } => {
            *arity += 1;
            if mult.as_ref().is_some_and(|m| m.text == "1" || m.text == "aff") {
                *has_linear = true;
            }
            if type_is_named(arg, "Bool") {
                *bool_params += 1;
            }
            if type_mentions_float(arg) {
                *has_float = true;
            }
            inspect_type_signature(
                res,
                arity,
                effects,
                has_linear,
                has_float,
                bool_params,
                returns_string_err,
            );
        }
        ast::Type::DepFun(_, arg, mult, res, _) => {
            *arity += 1;
            if mult.as_ref().is_some_and(|m| m.text == "1" || m.text == "aff") {
                *has_linear = true;
            }
            if type_is_named(arg, "Bool") {
                *bool_params += 1;
            }
            if type_mentions_float(arg) {
                *has_float = true;
            }
            inspect_type_signature(
                res,
                arity,
                effects,
                has_linear,
                has_float,
                bool_params,
                returns_string_err,
            );
        }
        ast::Type::Comp(row, body, _) => {
            for (cp, _) in &row.labels {
                if let Some(last) = cp.segments.last() {
                    effects.insert(last.text.clone());
                }
            }
            inspect_type_signature(
                body,
                arity,
                effects,
                has_linear,
                has_float,
                bool_params,
                returns_string_err,
            );
        }
        other => {
            if type_mentions_float(other) {
                *has_float = true;
            }
            if type_is_result_string(other) {
                *returns_string_err = true;
            }
        }
    }
}

fn type_is_named(ty: &ast::Type, want: &str) -> bool {
    matches!(ty, ast::Type::Con(cp, _) if cp.segments.last().is_some_and(|s| s.text == want))
}

fn type_mentions_float(ty: &ast::Type) -> bool {
    match ty {
        ast::Type::Con(cp, _) => cp
            .segments
            .last()
            .is_some_and(|s| matches!(s.text.as_str(), "Float" | "Float32" | "Float64" | "F32" | "F64")),
        ast::Type::App(a, b, _) => type_mentions_float(a) || type_mentions_float(b),
        ast::Type::Tuple(ts, _) | ast::Type::List(ts, _) => ts.iter().any(type_mentions_float),
        _ => false,
    }
}

fn type_is_result_string(ty: &ast::Type) -> bool {
    if let ast::Type::App(head, _ok_ty, _) = ty {
        if let ast::Type::App(res_con, err_ty, _) = head.as_ref() {
            return type_is_named(res_con, "Result") && type_is_named(err_ty, "String");
        }
    }
    false
}

pub fn walk_term_calls_and_max_line(
    term: &ast::Term,
    calls: &mut BTreeSet<String>,
    max_line: &mut u32,
) {
    *max_line = (*max_line).max(term.span().line());
    match term {
        ast::Term::Var(vp) => {
            if let Some(s) = term_var_spelling(term) {
                calls.insert(s);
            }
            *max_line = (*max_line).max(vp.name.span.line());
        }
        ast::Term::App(f, args, _) => {
            walk_term_calls_and_max_line(f, calls, max_line);
            for a in args {
                walk_term_calls_and_max_line(a, calls, max_line);
            }
        }
        ast::Term::Lam(_, body, _)
        | ast::Term::Neg(body, _)
        | ast::Term::Ann(body, _, _)
        | ast::Term::Proj(body, _, _)
        | ast::Term::TypeApp(body, _, _)
        | ast::Term::CpsWrap(body, _)
        | ast::Term::Quote { body, .. }
        | ast::Term::Splice { body, .. } => {
            walk_term_calls_and_max_line(body, calls, max_line);
        }
        ast::Term::Let(decls, body, _) | ast::Term::Letrec(decls, body, _) => {
            for ld in decls {
                match ld {
                    ast::LocalDecl::Eq { body: b, .. }
                    | ast::LocalDecl::Bind { body: b, .. }
                    | ast::LocalDecl::Lazy { body: b, .. } => {
                        walk_term_calls_and_max_line(b, calls, max_line);
                    }
                    ast::LocalDecl::Sig { .. } => {}
                }
            }
            walk_term_calls_and_max_line(body, calls, max_line);
        }
        ast::Term::If { cond, then, els, .. } => {
            walk_term_calls_and_max_line(cond, calls, max_line);
            walk_term_calls_and_max_line(then, calls, max_line);
            walk_term_calls_and_max_line(els, calls, max_line);
        }
        ast::Term::Case(scrut, alts, _) => {
            walk_term_calls_and_max_line(scrut, calls, max_line);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    if let Some(g) = &arm.guard {
                        walk_term_calls_and_max_line(g, calls, max_line);
                    }
                    walk_term_calls_and_max_line(&arm.body, calls, max_line);
                }
            }
        }
        ast::Term::Infix(terms, ops, _) => {
            for op in ops {
                calls.insert(op.text.clone());
            }
            for t in terms {
                walk_term_calls_and_max_line(t, calls, max_line);
            }
        }
        ast::Term::Tuple(ts, _) | ast::Term::List(ts, _) => {
            for t in ts {
                walk_term_calls_and_max_line(t, calls, max_line);
            }
        }
        ast::Term::Map(kvs, _) => {
            for (k, v) in kvs {
                walk_term_calls_and_max_line(k, calls, max_line);
                walk_term_calls_and_max_line(v, calls, max_line);
            }
        }
        ast::Term::Range(a, b, c, _) => {
            walk_term_calls_and_max_line(a, calls, max_line);
            if let Some(mid) = b {
                walk_term_calls_and_max_line(mid, calls, max_line);
            }
            walk_term_calls_and_max_line(c, calls, max_line);
        }
        ast::Term::Record { spread, fields, .. } => {
            if let Some(sp) = spread {
                walk_term_calls_and_max_line(sp, calls, max_line);
            }
            for f in fields {
                if let ast::RecordFieldInit::Field { value: Some(v), .. } = f {
                    walk_term_calls_and_max_line(v, calls, max_line);
                }
            }
        }
        ast::Term::Do { stmts, .. } => {
            for st in stmts {
                match st {
                    ast::DoStmt::Bind { term: t, .. } | ast::DoStmt::Expr { term: t, .. } => {
                        walk_term_calls_and_max_line(t, calls, max_line);
                    }
                    ast::DoStmt::Using { term: t, close, .. } => {
                        walk_term_calls_and_max_line(t, calls, max_line);
                        if let Some(c) = close {
                            walk_term_calls_and_max_line(c, calls, max_line);
                        }
                    }
                    ast::DoStmt::Let { decls, .. } => {
                        for ld in decls {
                            if let ast::LocalDecl::Eq { body: b, .. }
                            | ast::LocalDecl::Bind { body: b, .. }
                            | ast::LocalDecl::Lazy { body: b, .. } = ld
                            {
                                walk_term_calls_and_max_line(b, calls, max_line);
                            }
                        }
                    }
                    ast::DoStmt::Splice { body: b, .. } => {
                        walk_term_calls_and_max_line(b, calls, max_line);
                    }
                }
            }
        }
        ast::Term::Handle(a, b, _) => {
            walk_term_calls_and_max_line(a, calls, max_line);
            walk_term_calls_and_max_line(b, calls, max_line);
        }
        ast::Term::TryCatch { body, arms, .. } => {
            walk_term_calls_and_max_line(body, calls, max_line);
            for arm in arms {
                walk_term_calls_and_max_line(&arm.body, calls, max_line);
            }
        }
        ast::Term::With { value, body, .. } => {
            walk_term_calls_and_max_line(value, calls, max_line);
            walk_term_calls_and_max_line(body, calls, max_line);
        }
        ast::Term::WithRepr { body, .. } => {
            walk_term_calls_and_max_line(body, calls, max_line);
        }
        ast::Term::CapApply { head, supplies, .. } => {
            walk_term_calls_and_max_line(head, calls, max_line);
            for (_, sv) in supplies {
                if let Some(t) = sv.as_term() {
                    walk_term_calls_and_max_line(t, calls, max_line);
                }
            }
        }
        _ => {}
    }
}

fn compute_transitive_hazards(
    functions: &HashMap<String, FnSummary>,
    by_short: &HashMap<String, Vec<String>>,
) -> HashMap<String, Vec<(String, String)>> {
    let mut hazards: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for (qual, fn_sum) in functions {
        let mut direct = Vec::new();
        for eff in &fn_sum.effects {
            if matches!(eff.as_str(), "Db" | "Http" | "Fs" | "Net" | "Clock") {
                direct.push((eff.clone(), fn_sum.name.clone()));
            }
        }
        for attr in &fn_sum.attrs {
            if matches!(attr.as_str(), "db-query" | "rpc" | "io-heavy") {
                direct.push((attr.clone(), fn_sum.name.clone()));
            }
        }
        for call in &fn_sum.direct_calls {
            if is_builtin_io_hazard(call) {
                direct.push(("io-call".to_string(), call.clone()));
            }
            if is_clock_or_sleep_call(call) {
                direct.push(("clock-sleep".to_string(), call.clone()));
            }
        }
        if !direct.is_empty() {
            hazards.insert(qual.clone(), direct);
        }
    }

    // Fixed-point propagation across intra-package call edges (bounded to 8 hops).
    for _ in 0..8 {
        let mut changed = false;
        let keys: Vec<String> = functions.keys().cloned().collect();
        for qual in keys {
            let Some(fn_sum) = functions.get(&qual) else {
                continue;
            };
            let mut cur = hazards.get(&qual).cloned().unwrap_or_default();
            let prev_len = cur.len();
            for callee_raw in &fn_sum.direct_calls {
                let targets = resolve_callee_candidates(&fn_sum.module, callee_raw, functions, by_short);
                for tgt in targets {
                    if let Some(callee_haz) = hazards.get(&tgt) {
                        for (kind, leaf) in callee_haz {
                            if !cur.iter().any(|(k, _)| k == kind) {
                                cur.push((kind.clone(), format!("{} -> {leaf}", fn_sum.name)));
                            }
                        }
                    }
                }
            }
            if cur.len() > prev_len {
                hazards.insert(qual, cur);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    hazards
}

pub fn resolve_callee_candidates(
    caller_mod: &str,
    callee_raw: &str,
    functions: &HashMap<String, FnSummary>,
    by_short: &HashMap<String, Vec<String>>,
) -> Vec<String> {
    let same_mod = format!("{caller_mod}::{callee_raw}");
    if functions.contains_key(&same_mod) {
        return vec![same_mod];
    }
    if let Some((q, short)) = callee_raw.rsplit_once('/') {
        let qual_cand = format!("{q}::{short}");
        if functions.contains_key(&qual_cand) {
            return vec![qual_cand];
        }
        if let Some(cands) = by_short.get(short) {
            return cands
                .iter()
                .filter(|c| c.split("::").next().is_some_and(|m| m.ends_with(q)))
                .cloned()
                .collect();
        }
    }
    by_short.get(callee_raw).cloned().unwrap_or_default()
}

pub fn is_builtin_io_hazard(call: &str) -> bool {
    let short = call.rsplit('/').next().unwrap_or(call);
    (call.starts_with("db/")
        || call.starts_with("sql/")
        || call.starts_with("postgres/")
        || call.starts_with("http/")
        || call.starts_with("rpc/")
        || call.starts_with("fs/"))
        && matches!(
            short,
            "query"
                | "query-one"
                | "execute"
                | "fetch"
                | "get"
                | "post"
                | "request"
                | "call"
                | "read"
                | "write"
                | "select"
        )
}

pub fn is_clock_or_sleep_call(call: &str) -> bool {
    let short = call.rsplit('/').next().unwrap_or(call);
    matches!(
        call,
        "clock/now"
            | "clock/sleep"
            | "effect/clock/now"
            | "effect/clock/sleep"
            | "concurrent/sleep"
            | "time/now"
            | "system-time"
    ) || matches!(short, "thread-sleep" | "sleep-ms" | "wall-clock-now")
}

/// Run all enabled lint packs over `ctx`, apply inline `#[allow(...)]` + `[lints]`
/// severity overrides, and check `E-LINT-FORBIDDEN-ALLOW` / `E-LINT-ALLOW-REASON` /
/// `idiom/unused-allow-lint`.
pub fn run_all_lints(ctx: &LintContext) -> Vec<LintFinding> {
    let mut raw = Vec::new();
    let want_pack = |p: &str| {
        ctx.config.only_packs.is_empty()
            || ctx
                .config
                .only_packs
                .iter()
                .any(|o| o == p || o.starts_with(&format!("{p}/")))
    };
    if want_pack("arch") {
        raw.extend(arch::check_arch(ctx));
    }
    if want_pack("perf") || want_pack("sql") || want_pack("test") {
        raw.extend(perf::check_perf(ctx));
    }
    if want_pack("idiom") || want_pack("hlint") {
        raw.extend(hlint::check_hlint(ctx));
    }
    if want_pack("slop") {
        raw.extend(slop::check_slop(ctx));
    }

    // Collect inline `#[allow(...)]` / `#![allow(...)]` annotations per unit.
    let mut inline_allows: Vec<(String, String, Option<String>, Option<String>, Span)> = Vec::new();
    let mut governance_findings = Vec::new();

    for u in &ctx.units {
        for a in &u.ast.inner_attrs {
            if a.name() == "allow" {
                collect_inline_allows_from_attr(
                    &u.display_file,
                    &u.module_name,
                    None,
                    a,
                    &ctx.config,
                    &mut inline_allows,
                    &mut governance_findings,
                );
            }
        }
        collect_decl_inline_allows(
            &u.display_file,
            &u.module_name,
            &u.ast.decls,
            &ctx.config,
            &mut inline_allows,
            &mut governance_findings,
        );
    }

    let mut used_allows: HashSet<usize> = HashSet::new();
    let mut out = governance_findings;

    for mut f in raw {
        let mut suppressed = false;
        for (idx, (_, mod_name, target_fn, code_pat, _)) in inline_allows.iter().enumerate() {
            if mod_name == &f.module {
                let code_ok = code_pat
                    .as_deref()
                    .is_some_and(|pat| crate::lint_baseline::lint_pattern_matches(pat, &f.code));
                let target_ok = match target_fn {
                    None => true,
                    Some(tfn) => f.key.contains(tfn),
                };
                if code_ok && target_ok {
                    used_allows.insert(idx);
                    suppressed = true;
                }
            }
        }
        if suppressed {
            continue;
        }
        let Some(eff_sev) = ctx.config.effective_severity(&f.pack, &f.code, f.severity) else {
            continue;
        };
        f.severity = eff_sev;
        out.push(f);
    }

    // `idiom/unused-allow-lint` (`Hint.Pragma`): flag inline `#[allow(...)]` that matched nothing.
    if want_pack("idiom") {
        for (idx, (file, mod_name, target_fn, code_pat_opt, sp)) in
            inline_allows.into_iter().enumerate()
        {
            let Some(code_pat) = code_pat_opt else {
                continue;
            };
            if matches!(
                code_pat.as_str(),
                "redundant-pattern" | "redundant-diverges" | "meta-cartesian"
            ) {
                continue;
            }
            if !used_allows.contains(&idx) {
                if let Some(sev) = ctx.config.effective_severity(
                    "idiom",
                    "idiom/unused-allow-lint",
                    LintSeverity::Warning,
                ) {
                    let key_tgt = target_fn.unwrap_or_else(|| mod_name.clone());
                    out.push(LintFinding {
                        code: "idiom/unused-allow-lint".to_string(),
                        pack: "idiom".to_string(),
                        severity: sev,
                        policy: FixPolicy::Suggested,
                        file,
                        module: mod_name,
                        span: sp,
                        key: format!("{key_tgt}::{code_pat}"),
                        message: format!(
                            "inline `#[allow({code_pat})]` did not suppress any active lint finding"
                        ),
                        guidance: "remove the stale `#[allow(...)]` attribute".to_string(),
                        picture: None,
                        fix: None,
                    });
                }
            }
        }
    }

    out.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then_with(|| a.span.line().cmp(&b.span.line()))
            .then_with(|| a.span.col().cmp(&b.span.col()))
            .then_with(|| a.code.cmp(&b.code))
            .then_with(|| a.key.cmp(&b.key))
    });
    out.dedup_by(|a, b| a.code == b.code && a.file == b.file && a.span == b.span && a.key == b.key);
    out
}

fn collect_decl_inline_allows(
    file: &str,
    module: &str,
    decls: &[ast::Decl],
    cfg: &LintConfig,
    inline_allows: &mut Vec<(String, String, Option<String>, Option<String>, Span)>,
    governance: &mut Vec<LintFinding>,
) {
    for d in decls {
        if let ast::Decl::Attributed { attrs, inner } = d {
            let target_name = decl_head_name(inner);
            for a in attrs {
                if a.name() == "allow" {
                    collect_inline_allows_from_attr(
                        file,
                        module,
                        target_name.clone(),
                        a,
                        cfg,
                        inline_allows,
                        governance,
                    );
                }
            }
            collect_decl_inline_allows(
                file,
                module,
                std::slice::from_ref(inner),
                cfg,
                inline_allows,
                governance,
            );
        }
    }
}

fn decl_head_name(d: &ast::Decl) -> Option<String> {
    match d {
        ast::Decl::ValueSig { name, .. } => Some(name.text.clone()),
        ast::Decl::Equation { eq, .. } => Some(eq.name.text.clone()),
        ast::Decl::Data(x) => Some(x.name.text.clone()),
        ast::Decl::Attributed { inner, .. } => decl_head_name(inner),
        _ => None,
    }
}

fn collect_inline_allows_from_attr(
    file: &str,
    module: &str,
    target_fn: Option<String>,
    attr: &ast::Attribute,
    cfg: &LintConfig,
    inline_allows: &mut Vec<(String, String, Option<String>, Option<String>, Span)>,
    governance: &mut Vec<LintFinding>,
) {
    let raw = attr.args.as_deref().unwrap_or("");
    let parts = crate::meta_driver::split_attr_args(raw);
    let mut reason: Option<String> = None;
    let mut codes = Vec::new();
    for part in parts {
        let t = part.trim();
        if let Some(rhs) = t
            .strip_prefix("reason")
            .and_then(|r| r.trim_start().strip_prefix('='))
        {
            let val = rhs.trim().trim_matches('"').trim().to_string();
            if !val.is_empty() {
                reason = Some(val);
            }
        } else {
            let c = t.trim_matches('"').trim().to_string();
            if !c.is_empty() {
                codes.push(c);
            }
        }
    }
    for code in codes {
        if cfg.is_inline_allow_forbidden(&code) {
            governance.push(LintFinding {
                code: "E-LINT-FORBIDDEN-ALLOW".to_string(),
                pack: "lint".to_string(),
                severity: LintSeverity::Error,
                policy: FixPolicy::Architectural,
                file: file.to_string(),
                module: module.to_string(),
                span: attr.span,
                key: format!("{module}::allow({code})"),
                message: format!(
                    "inline `#[allow({code})]` is forbidden by `[lints].forbid_inline_allow`"
                ),
                guidance: "fix the underlying architectural/slop finding or record legacy debt in `.cinch-lint.baseline`".to_string(),
                picture: None,
                fix: None,
            });
            continue;
        }
        if cfg.require_allow_reason && reason.is_none() {
            governance.push(LintFinding {
                code: "E-LINT-ALLOW-REASON".to_string(),
                pack: "lint".to_string(),
                severity: LintSeverity::Error,
                policy: FixPolicy::Suggested,
                file: file.to_string(),
                module: module.to_string(),
                span: attr.span,
                key: format!("{module}::allow-reason({code})"),
                message: format!("`#[allow({code})]` requires a `reason = \"...\"` justification"),
                guidance: format!("write `#[allow({code}, reason = \"...\")]`"),
                picture: None,
                fix: None,
            });
        }
        inline_allows.push((
            file.to_string(),
            module.to_string(),
            target_fn.clone(),
            Some(code),
            attr.span,
        ));
    }
}

pub fn render_findings(findings: &[LintFinding], format: LintOutputFormat) -> String {
    match format {
        LintOutputFormat::Human => render_human(findings),
        LintOutputFormat::Agent => render_agent(findings),
        LintOutputFormat::Json => render_json(findings),
        LintOutputFormat::Sarif => render_sarif(findings),
    }
}

fn render_human(findings: &[LintFinding]) -> String {
    if findings.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    let (mut errs, mut warns, mut hints) = (0usize, 0usize, 0usize);
    for f in findings {
        let sev_label = match f.severity {
            LintSeverity::Error => {
                errs += 1;
                "error"
            }
            LintSeverity::Warning => {
                warns += 1;
                "warning"
            }
            LintSeverity::Hint => {
                hints += 1;
                "hint"
            }
        };
        out.push_str(&format!(
            "{sev_label}[{}]: {}\n  --> {}:{}:{}\n",
            f.code,
            f.message,
            f.file,
            f.span.line(),
            f.span.col()
        ));
        if let Some(pic) = &f.picture {
            let rendered = render_picture(pic);
            if !rendered.is_empty() {
                out.push_str(&rendered);
                out.push('\n');
            }
        }
        if !f.guidance.is_empty() {
            out.push_str(&format!("  = help: {}\n", f.guidance));
        }
        if let Some(fx) = &f.fix {
            out.push_str(&format!(
                "  = fix ({}): replace `{}` with `{}`\n",
                f.policy.as_str(),
                fx.target,
                fx.replacement
            ));
        }
        out.push('\n');
    }
    out.push_str(&format!(
        "cinch lint: {errs} error(s), {warns} warning(s), {hints} hint(s)\n"
    ));
    out
}

fn render_agent(findings: &[LintFinding]) -> String {
    if findings.is_empty() {
        return "cinch lint: 0 findings\n".to_string();
    }
    let mut by_code: BTreeMap<&str, Vec<&LintFinding>> = BTreeMap::new();
    for f in findings {
        by_code.entry(f.code.as_str()).or_default().push(f);
    }
    let mut out = format!(
        "cinch lint: {} finding(s) across {} rule(s)\n",
        findings.len(),
        by_code.len()
    );
    for (code, group) in by_code {
        let pol = group[0].policy.as_str();
        out.push_str(&format!("[{code}] ({}×, policy={pol})\n", group.len()));
        for f in group {
            out.push_str(&format!(
                "  - {}:{}:{} key={} :: {}",
                f.file,
                f.span.line(),
                f.span.col(),
                f.key,
                f.message
            ));
            if let Some(fx) = &f.fix {
                out.push_str(&format!(" => `{}`", fx.replacement));
            }
            out.push('\n');
            if let Some(pic) = &f.picture {
                for line in render_picture(pic).lines() {
                    out.push_str(&format!("    {line}\n"));
                }
            }
        }
    }
    out
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

fn render_json(findings: &[LintFinding]) -> String {
    let mut items = Vec::with_capacity(findings.len());
    for f in findings {
        let sev = match f.severity {
            LintSeverity::Error => "error",
            LintSeverity::Warning => "warning",
            LintSeverity::Hint => "hint",
        };
        let pic_json = match &f.picture {
            Some(p) => format!("\"{}\"", json_escape(&render_picture(p))),
            None => "null".to_string(),
        };
        let fix_json = match &f.fix {
            Some(fx) => format!(
                "{{\"line\":{},\"target\":\"{}\",\"replacement\":\"{}\",\"description\":\"{}\"}}",
                fx.line,
                json_escape(&fx.target),
                json_escape(&fx.replacement),
                json_escape(&fx.description)
            ),
            None => "null".to_string(),
        };
        items.push(format!(
            "  {{\"code\":\"{}\",\"pack\":\"{}\",\"severity\":\"{sev}\",\"policy\":\"{}\",\"file\":\"{}\",\"module\":\"{}\",\"line\":{},\"col\":{},\"key\":\"{}\",\"message\":\"{}\",\"guidance\":\"{}\",\"picture\":{pic_json},\"fix\":{fix_json}}}",
            json_escape(&f.code),
            json_escape(&f.pack),
            f.policy.as_str(),
            json_escape(&f.file),
            json_escape(&f.module),
            f.span.line(),
            f.span.col(),
            json_escape(&f.key),
            json_escape(&f.message),
            json_escape(&f.guidance),
        ));
    }
    if items.is_empty() {
        "[]\n".to_string()
    } else {
        format!("[\n{}\n]\n", items.join(",\n"))
    }
}

fn render_sarif(findings: &[LintFinding]) -> String {
    let mut results = Vec::with_capacity(findings.len());
    for f in findings {
        let level = match f.severity {
            LintSeverity::Error => "error",
            LintSeverity::Warning => "warning",
            LintSeverity::Hint => "note",
        };
        results.push(format!(
            "        {{\"ruleId\":\"{}\",\"level\":\"{level}\",\"message\":{{\"text\":\"{}\"}},\"locations\":[{{\"physicalLocation\":{{\"artifactLocation\":{{\"uri\":\"{}\"}},\"region\":{{\"startLine\":{},\"startColumn\":{}}}}}}}]}}",
            json_escape(&f.code),
            json_escape(&f.message),
            json_escape(&f.file),
            f.span.line(),
            f.span.col(),
        ));
    }
    format!(
        "{{\n  \"version\": \"2.1.0\",\n  \"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\",\n  \"runs\": [\n    {{\n      \"tool\": {{ \"driver\": {{ \"name\": \"cinch-lint\", \"version\": \"0.3.0\" }} }},\n      \"results\": [\n{}\n      ]\n    }}\n  ]\n}}\n",
        results.join(",\n")
    )
}

pub fn parse_lint_cli_args(args: &[String]) -> Result<Option<LintCliOptions>, String> {
    let mut opts = LintCliOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => return Ok(None),
            "--warn-lint" | "-W" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("cinch lint: `-W` requires a lint code or pack".into());
                };
                opts.warn.push(v.clone());
            }
            "--deny-lint" | "-D" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("cinch lint: `-D` requires a lint code or pack".into());
                };
                opts.deny.push(v.clone());
            }
            "--allow-lint" | "-A" | "--ignore" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("cinch lint: `-A`/`--ignore` requires a lint code or pack".into());
                };
                for item in v.split(',') {
                    let t = item.trim();
                    if !t.is_empty() {
                        opts.allow.push(t.to_string());
                    }
                }
            }
            "--only" => {
                i += 1;
                let Some(v) = args.get(i) else {
                    return Err("cinch lint: `--only` requires comma-separated pack names".into());
                };
                for item in v.split(',') {
                    let t = item.trim();
                    if !t.is_empty() {
                        opts.only_packs.push(t.to_string());
                    }
                }
            }
            "--baseline" => {
                if args.get(i + 1).is_some_and(|n| !n.starts_with('-')) {
                    i += 1;
                    opts.baseline_path = Some(PathBuf::from(&args[i]));
                } else {
                    opts.baseline_path = Some(PathBuf::from(".cinch-lint.baseline"));
                }
            }
            "--update-baseline" => opts.update_baseline = true,
            "--ratchet" => opts.ratchet = true,
            "--diff" => {
                i += 1;
                let Some(rev) = args.get(i) else {
                    return Err("cinch lint: `--diff` requires a git revision".into());
                };
                opts.diff_rev = Some(rev.clone());
            }
            "--format" => {
                i += 1;
                let Some(fmt) = args.get(i) else {
                    return Err("cinch lint: `--format` requires human|agent|json|sarif".into());
                };
                opts.format = parse_output_format(fmt)?;
            }
            other if other.starts_with("--format=") => {
                opts.format = parse_output_format(&other["--format=".len()..])?;
            }
            other if other.starts_with("--only=") => {
                for item in other["--only=".len()..].split(',') {
                    let t = item.trim();
                    if !t.is_empty() {
                        opts.only_packs.push(t.to_string());
                    }
                }
            }
            other if other.starts_with("--ignore=") => {
                for item in other["--ignore=".len()..].split(',') {
                    let t = item.trim();
                    if !t.is_empty() {
                        opts.allow.push(t.to_string());
                    }
                }
            }
            other if other.starts_with("--baseline=") => {
                opts.baseline_path = Some(PathBuf::from(&other["--baseline=".len()..]));
            }
            other if other.starts_with('-') => {
                return Err(format!("cinch lint: unknown flag `{other}`"));
            }
            path => opts.paths.push(PathBuf::from(path)),
        }
        i += 1;
    }
    Ok(Some(opts))
}

fn parse_output_format(raw: &str) -> Result<LintOutputFormat, String> {
    match raw {
        "human" | "text" => Ok(LintOutputFormat::Human),
        "agent" => Ok(LintOutputFormat::Agent),
        "json" => Ok(LintOutputFormat::Json),
        "sarif" => Ok(LintOutputFormat::Sarif),
        other => Err(format!(
            "cinch lint: unknown `--format {other}` (expected human, agent, json, or sarif)"
        )),
    }
}

pub fn discover_cinch_targets(paths: &[PathBuf], diff_rev: Option<&str>) -> Result<(PathBuf, Vec<PathBuf>), String> {
    let root_dir = find_workspace_root(paths.first().map(PathBuf::as_path));
    if let Some(rev) = diff_rev {
        let output = std::process::Command::new("git")
            .args(["diff", "--name-only", "--diff-filter=ACMR", rev])
            .current_dir(&root_dir)
            .output()
            .map_err(|e| format!("failed to run git diff: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "git diff failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let mut files: Vec<PathBuf> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| l.ends_with(".cinch"))
            .map(|l| root_dir.join(l))
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        files.dedup();
        return Ok((root_dir, files));
    }
    let roots: Vec<PathBuf> = if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths.to_vec()
    };
    let mut files = Vec::new();
    for r in roots {
        collect_files_rec(&r, &mut files)?;
    }
    files.sort();
    files.dedup();
    Ok((root_dir, files))
}

fn find_workspace_root(start: Option<&Path>) -> PathBuf {
    let base = start
        .and_then(|p| if p.is_dir() { Some(p) } else { p.parent() })
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut cur = base.canonicalize().unwrap_or_else(|_| base.to_path_buf());
    loop {
        if cur.join("package.toml").is_file() || cur.join(".cinch-lint.baseline").is_file() {
            return cur;
        }
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent.to_path_buf();
    }
    base.to_path_buf()
}

fn collect_files_rec(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.is_file() {
        if path.extension().and_then(|s| s.to_str()) == Some("cinch") {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    if meta.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        entries.sort();
        for entry in entries {
            let name = entry.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(
                name,
                ".git" | ".jj" | "target" | "build" | "node_modules" | "dist" | ".astro"
            ) {
                continue;
            }
            collect_files_rec(&entry, out)?;
        }
    }
    Ok(())
}

fn load_effective_config(root_dir: &Path, opts: &LintCliOptions) -> LintConfig {
    let pkg_toml = root_dir.join("package.toml");
    let mut cfg = if pkg_toml.is_file() {
        std::fs::read_to_string(&pkg_toml)
            .map(|txt| parse_package_lint_config(&txt))
            .unwrap_or_default()
    } else {
        LintConfig::default()
    };
    cfg.warn.extend(opts.warn.iter().cloned());
    cfg.deny.extend(opts.deny.iter().cloned());
    cfg.allow.extend(opts.allow.iter().cloned());
    if !opts.only_packs.is_empty() {
        cfg.only_packs = opts.only_packs.clone();
    }
    let _ = discover_lint_rule_files(root_dir);
    cfg
}

pub fn cli(args: &[String]) -> i32 {
    let opts = match parse_lint_cli_args(args) {
        Ok(Some(o)) => o,
        Ok(None) => {
            print!("{}", crate::cli_hierarchy::help_text(Some("lint")));
            return 0;
        }
        Err(msg) => {
            eprintln!("{msg}");
            return 2;
        }
    };
    let (root_dir, files) = match discover_cinch_targets(&opts.paths, opts.diff_rev.as_deref()) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("cinch lint: {msg}");
            return 2;
        }
    };
    let cfg = load_effective_config(&root_dir, &opts);
    let mut units = Vec::with_capacity(files.len());
    for f in &files {
        let raw = match std::fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("cinch lint: cannot read {}: {e}", f.display());
                return 1;
            }
        };
        match parse_unit(f, Some(&root_dir), &raw) {
            Ok(u) => units.push(u),
            Err(e) => {
                eprintln!("cinch lint: {e}");
                return 1;
            }
        }
    }
    let ctx = build_context(units, cfg);
    let all_findings = run_all_lints(&ctx);

    let baseline_file = opts
        .baseline_path
        .clone()
        .unwrap_or_else(|| root_dir.join(".cinch-lint.baseline"));

    if opts.update_baseline {
        let entries: Vec<BaselineEntry> = all_findings
            .iter()
            .filter(|f| f.code != "E-LINT-FORBIDDEN-ALLOW" && f.code != "E-LINT-ALLOW-REASON")
            .map(|f| BaselineEntry {
                code: f.code.clone(),
                key: f.key.clone(),
            })
            .collect();
        if let Err(e) = std::fs::write(&baseline_file, render_baseline(&entries)) {
            eprintln!("cinch lint: cannot write {}: {e}", baseline_file.display());
            return 1;
        }
        println!(
            "cinch lint: recorded {} finding(s) in {}",
            entries.len(),
            baseline_file.display()
        );
        return 0;
    }

    let baseline_entries = if baseline_file.is_file() {
        std::fs::read_to_string(&baseline_file)
            .map(|t| parse_baseline(&t))
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    if opts.ratchet && baseline_file.is_file() {
        let active_pairs: Vec<(String, String)> = all_findings
            .iter()
            .map(|f| (f.code.clone(), f.key.clone()))
            .collect();
        let ratcheted = ratchet_baseline(&baseline_entries, &active_pairs);
        if ratcheted.len() < baseline_entries.len() {
            if let Err(e) = std::fs::write(&baseline_file, render_baseline(&ratcheted)) {
                eprintln!("cinch lint: cannot ratchet {}: {e}", baseline_file.display());
                return 1;
            }
        }
    }

    let visible: Vec<LintFinding> = all_findings
        .into_iter()
        .filter(|f| {
            f.code == "E-LINT-FORBIDDEN-ALLOW"
                || f.code == "E-LINT-ALLOW-REASON"
                || !baseline_entries
                    .iter()
                    .any(|entry| baseline_covers(entry, &f.code, &f.key))
        })
        .collect();

    let rendered = render_findings(&visible, opts.format);
    if !rendered.is_empty() {
        print!("{rendered}");
    }

    let has_blocking = visible
        .iter()
        .any(|f| matches!(f.severity, LintSeverity::Error | LintSeverity::Warning));
    if has_blocking {
        1
    } else {
        0
    }
}

/// Entry point for `cinch fix [paths...] [--dry-run] [--suggested] [--rule <code|pack>] [--strict]`.
pub fn fix_cli(args: &[String]) -> i32 {
    let mut paths = Vec::new();
    let mut dry_run = false;
    let mut include_suggested = false;
    let mut strict = false;
    let mut rules = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{}", crate::cli_hierarchy::help_text(Some("fix")));
                return 0;
            }
            "--dry-run" => dry_run = true,
            "--suggested" => include_suggested = true,
            "--strict" => strict = true,
            "--rule" => {
                i += 1;
                let Some(r) = args.get(i) else {
                    eprintln!("cinch fix: `--rule` requires a lint code or pack");
                    return 2;
                };
                rules.push(r.clone());
            }
            other if other.starts_with("--rule=") => {
                rules.push(other["--rule=".len()..].to_string());
            }
            other if other.starts_with('-') => {
                eprintln!("cinch fix: unknown flag `{other}`");
                return 2;
            }
            p => paths.push(PathBuf::from(p)),
        }
        i += 1;
    }

    let (root_dir, files) = match discover_cinch_targets(&paths, None) {
        Ok(pair) => pair,
        Err(msg) => {
            eprintln!("cinch fix: {msg}");
            return 2;
        }
    };
    let cfg = load_effective_config(&root_dir, &LintCliOptions::default());
    let mut units = Vec::with_capacity(files.len());
    for f in &files {
        let Ok(raw) = std::fs::read_to_string(f) else {
            eprintln!("cinch fix: cannot read {}", f.display());
            return 1;
        };
        match parse_unit(f, Some(&root_dir), &raw) {
            Ok(u) => units.push(u),
            Err(e) => {
                eprintln!("cinch fix: {e}");
                return 1;
            }
        }
    }
    let ctx = build_context(units.clone(), cfg);
    let findings = run_all_lints(&ctx);

    let mut applied = 0usize;
    let mut modified_files = 0usize;
    let mut skipped_unverified = 0usize;
    let mut skipped_overlapping = 0usize;

    let mut edits_by_file: BTreeMap<String, Vec<&LintFinding>> = BTreeMap::new();
    for f in &findings {
        let policy_ok = match f.policy {
            FixPolicy::SafeAuto => true,
            FixPolicy::Suggested => include_suggested,
            FixPolicy::Architectural => false,
        };
        if !policy_ok || f.fix.is_none() {
            continue;
        }
        let rule_ok = rules.is_empty()
            || rules
                .iter()
                .any(|pat| crate::lint_baseline::lint_pattern_matches(pat, &f.code));
        if !rule_ok {
            continue;
        }
        edits_by_file.entry(f.file.clone()).or_default().push(f);
    }

    for u in &units {
        let Some(file_findings) = edits_by_file.get(&u.display_file) else {
            continue;
        };
        let mut current = u.source.clone();
        let mut touched_lines = BTreeSet::new();
        let mut file_applied = 0usize;
        for f in file_findings {
            let Some(fx) = &f.fix else {
                continue;
            };
            if !touched_lines.insert(fx.line) {
                skipped_overlapping += 1;
                continue;
            }
            let Some(candidate) = apply_line_fix(&current, fx) else {
                skipped_unverified += 1;
                continue;
            };
            // Verify candidate parses cleanly with zero syntax/layout error!
            if parse_unit(&u.file, Some(&root_dir), &candidate).is_ok() {
                current = candidate;
                applied += 1;
                file_applied += 1;
            } else {
                skipped_unverified += 1;
                if strict {
                    eprintln!(
                        "cinch fix: refused in --strict mode (fix for `{}` at {}:{} failed verification)",
                        f.code, u.display_file, fx.line
                    );
                    return 1;
                }
            }
        }
        if file_applied > 0 && current != u.source {
            modified_files += 1;
            if !dry_run {
                if let Err(e) = std::fs::write(&u.file, &current) {
                    eprintln!("cinch fix: cannot write {}: {e}", u.file.display());
                    return 1;
                }
            }
        }
    }

    if dry_run {
        println!(
            "cinch fix (dry-run): would apply {applied} fix(es) across {modified_files} file(s) (skipped {skipped_unverified} unverified, {skipped_overlapping} overlapping)"
        );
    } else {
        println!(
            "cinch fix: applied {applied} fix(es) across {modified_files} file(s) (skipped {skipped_unverified} unverified, {skipped_overlapping} overlapping)"
        );
    }
    0
}

fn apply_line_fix(source: &str, fix: &LintFix) -> Option<String> {
    let target_idx = (fix.line.max(1) - 1) as usize;
    let mut lines: Vec<String> = source.lines().map(String::from).collect();
    if target_idx >= lines.len() {
        return None;
    }
    let line_str = &lines[target_idx];
    let pos = line_str.find(&fix.target)?;
    let mut replaced = String::with_capacity(line_str.len() + fix.replacement.len());
    replaced.push_str(&line_str[..pos]);
    replaced.push_str(&fix.replacement);
    replaced.push_str(&line_str[pos + fix.target.len()..]);
    lines[target_idx] = replaced;
    let mut out = lines.join("\n");
    if source.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint_baseline::AppChainStyle;

    fn unit_from_corpus(case: &str, fake_rel: &str) -> LintUnit {
        let src = crate::cinch_corpus::source("src_lint", case);
        parse_unit(Path::new(fake_rel), None, &src).expect("parse lint fixture")
    }

    #[test]
    fn detects_arch_cycles_field_leaks_frontiers_and_aliases() {
        let u1 = unit_from_corpus("cycle_invoice", "src/billing/invoice.cinch");
        let u2 = unit_from_corpus("cycle_ledger", "src/billing/ledger.cinch");
        let u3 = unit_from_corpus("field_leak_audit", "src/audit/report.cinch");
        let ctx = build_context(vec![u1, u2, u3], LintConfig::default());
        let findings = run_all_lints(&ctx);
        let codes: BTreeSet<&str> = findings.iter().map(|f| f.code.as_str()).collect();

        assert!(codes.contains("arch/sibling-cycle"), "got: {codes:?}");
        assert!(codes.contains("arch/field-leak"), "got: {codes:?}");
        assert!(codes.contains("arch/internal-frontier"), "got: {codes:?}");
        assert!(codes.contains("arch/canonical-import-alias"), "got: {codes:?}");

        let human = render_findings(&findings, LintOutputFormat::Human);
        assert!(human.contains("◀━━ minimum cut"), "human output:\n{human}");
        assert!(human.contains("Invoice.amount ◀━┳━"), "human output:\n{human}");
        assert!(human.contains("kept private: secret-nonce"), "human output:\n{human}");
    }

    #[test]
    fn detects_perf_n_plus_one_quadratic_concat_resource_guard_sql_and_clock() {
        let u = unit_from_corpus("perf_hazards", "src/sync/worker.cinch");
        let ctx = build_context(vec![u], LintConfig::default());
        let findings = run_all_lints(&ctx);
        let codes: BTreeSet<&str> = findings.iter().map(|f| f.code.as_str()).collect();

        assert!(codes.contains("perf/n-plus-one"), "got: {codes:?}");
        assert!(codes.contains("perf/quadratic-concat"), "got: {codes:?}");
        assert!(codes.contains("perf/hoist-guard-out-of-resource-scope"), "got: {codes:?}");
        assert!(codes.contains("sql/null-equality-trap"), "got: {codes:?}");
        assert!(codes.contains("test/real-clock-or-sleep"), "got: {codes:?}");
    }

    #[test]
    fn detects_hlint_idioms_respects_house_style_and_applies_safe_fixes() {
        let u = unit_from_corpus("hlint_idioms", "src/ui/widget.cinch");
        let ctx = build_context(vec![u.clone()], LintConfig::default());
        let findings = run_all_lints(&ctx);
        let codes: BTreeSet<&str> = findings.iter().map(|f| f.code.as_str()).collect();

        assert!(codes.contains("idiom/type-prefixed-name"), "got: {codes:?}");
        assert!(codes.contains("idiom/monoid-identity"), "got: {codes:?}");
        assert!(codes.contains("idiom/pack-unpack-roundtrip"), "got: {codes:?}");
        assert!(codes.contains("idiom/if-to-bool"), "got: {codes:?}");
        assert!(codes.contains("idiom/double-negation"), "got: {codes:?}");
        assert!(codes.contains("idiom/redundant-bool-eq"), "got: {codes:?}");
        assert!(codes.contains("idiom/list-literal"), "got: {codes:?}");
        assert!(codes.contains("idiom/cons-over-singleton-append"), "got: {codes:?}");
        assert!(codes.contains("idiom/reverse-reverse"), "got: {codes:?}");
        assert!(codes.contains("idiom/redundant-to-list"), "got: {codes:?}");
        // Default `application_chains = Preserve` must NOT nag about `$` or `|>`!
        assert!(!codes.contains("idiom/application-chain-style"), "got: {codes:?}");

        // Opting into `PreferPipe` flags chained `$`!
        let mut pipe_cfg = LintConfig::default();
        pipe_cfg.style.application_chains = AppChainStyle::PreferPipe;
        let pipe_ctx = build_context(vec![u.clone()], pipe_cfg);
        let pipe_findings = run_all_lints(&pipe_ctx);
        assert!(pipe_findings.iter().any(|f| f.code == "idiom/application-chain-style"));

        // Every SafeAuto fix on `hlint_idioms` must apply cleanly and re-parse!
        for f in findings.iter().filter(|f| f.policy == FixPolicy::SafeAuto) {
            if let Some(fx) = &f.fix {
                let rewritten = apply_line_fix(&u.source, fx).expect("apply SafeAuto fix");
                parse_unit(Path::new("src/ui/widget.cinch"), None, &rewritten)
                    .unwrap_or_else(|e| panic!("SafeAuto fix for {} broke syntax: {e}", f.code));
            }
        }
    }

    #[test]
    fn detects_slop_hazards_and_forbids_inline_allow_gaming() {
        let u = unit_from_corpus("slop_hazards", "src/service/handler.cinch");
        let ctx = build_context(vec![u], LintConfig::default());
        let findings = run_all_lints(&ctx);
        let codes: BTreeSet<&str> = findings.iter().map(|f| f.code.as_str()).collect();

        assert!(codes.contains("E-LINT-FORBIDDEN-ALLOW"), "got: {codes:?}");
        assert!(codes.contains("slop/sentinel-swallow"), "got: {codes:?}");
        assert!(codes.contains("slop/catchall-closed-adt"), "got: {codes:?}");
        assert!(codes.contains("slop/bool-blindness"), "got: {codes:?}");
        assert!(codes.contains("slop/structural-clone"), "got: {codes:?}");
    }
}
