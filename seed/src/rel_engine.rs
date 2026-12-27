//! Native Cinch-syntax Datalog & relational pipeline for the Stage 0 Rust seed.
//!
//! Mirrors Stage 3 `compiler/cinch/rel/{types,stratify,plan,engine}.cinch`:
//! - `Table Open a` / `Table Closed a` discovery (`table/open`, `table/open-keyed`,
//!   `table/close`, `table/from-json`, `table/from-list`).
//! - Zero-keyword typed attributes (`meta/attr/attr`, `meta/attr/attr-defaults`)
//!   with module-scoped resolution, `AttrTarget` checking, `(field = val)`
//!   record-update desugaring, and `meta/attr/check-payload` typecheck witnesses.
//! - `meta insert <table-path> <rows>` validation (`E-META-TARGET`,
//!   `data/query/check-insert-types` phantom-mode & `IntoQuery` witnesses).
//! - Polarity-aware Tarjan SCC stratification (`E-META-STRATIFY`, `E-QUERY-STRATIFY`),
//!   cycle-safe demand-driven compile-time `query` & `meta insert` fixpoint
//!   evaluation, and `table/open-keyed` conflict checking (`E-META-CONFLICT`).
//! - Comprehension optimizer (conjunction splitting, filter pushdown, `guard` -> `by`
//!   equi-join lifting, 3-way cyclic Leapfrog WCOJ `solve-wcoj-triangles`) and
//!   runtime `query` fixed-point lowering (Bancilhon multi-premise semi-naive,
//!   Magic-Set demand memoization, mutual recursion, and monotone semilattice
//!   `min` / `max` / `fold` / `fold-widen`).
//! - `.rodata` `XIDT` (`0x54444958`) open-addressed CSR hash-index slab encoding,
//!   immortal `from-rodata` reification, and `by-csr` / `one-by-csr` probe fusion.

use crate::ast::{
    Alt, AltArm, Attribute, ConPath, DataBody, Decl, DoStmt, Equation, Import,
    LocalDecl, MetaDecl, ModPath, Module, Name, OpticSeg, Pat, PatRecordField, QuoteBody,
    QuoteKind, RecordFieldInit, Span, Term, Type, VarPath,
};
use crate::check::StagingCx;
use crate::parser::FixityTable;
use crate::{Error, Result};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

// The last round must observe no growth. Never publish a prefix as a table.
const META_ROUND_LIMIT: usize = 128;

const CSR_MAGIC_U32: u32 = 0x5444_4958; // "XIDT" little-endian
const FNV64_OFFSET: u64 = 14_695_981_039_346_656_037;
const FNV64_PRIME: u64 = 1_099_511_628_211;

const BUILTIN_COMPILER_ATTRS: &[&str] = &[
    "when",
    "derive",
    "diverges",
    "total",
    "decreases",
    "repr",
    "inline",
    "noinline",
    "cold",
    "hot",
    "fip",
    "fbip",
    "alloc",
    "no_alloc",
    "compile_fail",
    "check_mutations",
    "mutation_law",
    "mutation_target",
    "skip_mutations",
    "native_proof",
    "law",
    "proof",
    "trust_contract",
    "trust-contract",
    "static_mut",
    "thread_local",
    "export_c",
    "import_c",
    "wasm_import",
    "wasm_export",
    "invariant",
    "eventually",
    "always",
    "leads_to",
    "allow",
    "deny",
    "warn",
    "deprecated",
    "test",
    "bench",
    "property",
    "simd",
    "align",
    "packed",
    "unboxed",
    "transparent",
    "opaque",
    "sealed",
    "non_exhaustive",
    "must_use",
    "track_caller",
];

const META_TABLES_EXPORTS: &[&str] = &[
    "modules",
    "types",
    "fields",
    "ctors",
    "functions",
    "instances",
    "source-instances",
    "resolved-instances",
    "calls",
    "derive-requests",
    "diagnostics",
    "type-decls",
    "instance-decls",
    "value-decls",
    "hide-symbols",
    "allow-lints",
    "deny-lints",
    "tests",
    "artifacts",
    "open-variants",
];

fn is_stdlib_rel_mod(mname: &str) -> bool {
    matches!(
        mname,
        "data/table" | "data/query" | "meta/attr" | "meta/tables"
    )
}

fn last_seg(s: &str) -> &str {
    let p1 = s.rsplit('/').next().unwrap_or(s);
    p1.rsplit('.').next().unwrap_or(p1)
}

fn var_path_string(vp: &VarPath) -> String {
    if vp.quals.is_empty() {
        vp.name.text.clone()
    } else {
        let mut out = String::new();
        for q in &vp.quals {
            out.push_str(&q.text);
            out.push('/');
        }
        out.push_str(&vp.name.text);
        out
    }
}

fn con_path_string(cp: &ConPath) -> String {
    cp.segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join("/")
}

fn mk_var(qual: Option<&str>, name: &str, sp: Span) -> Term {
    let quals = match qual {
        Some(q) => q.split('/').map(|seg| Name::new(seg, sp)).collect(),
        None => Vec::new(),
    };
    Term::Var(VarPath {
        quals,
        name: Name::new(name, sp),
    })
}

fn mk_var_from_slash(raw: &str, sp: Span) -> Term {
    let norm = raw.replace('.', "/");
    let parts: Vec<&str> = norm.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 1 {
        mk_var(None, parts.first().copied().unwrap_or(raw), sp)
    } else {
        let (quals, last) = parts.split_at(parts.len() - 1);
        Term::Var(VarPath {
            quals: quals.iter().map(|q| Name::new(*q, sp)).collect(),
            name: Name::new(last[0], sp),
        })
    }
}

fn mk_con(qual: Option<&str>, name: &str, sp: Span) -> Term {
    let mut segments = Vec::new();
    if let Some(q) = qual {
        for seg in q.split('/') {
            segments.push(Name::new(seg, sp));
        }
    }
    segments.push(Name::new(name, sp));
    Term::Con(ConPath { segments })
}

fn mk_con_path(raw: &str, sp: Span) -> ConPath {
    let norm = raw.replace('.', "/");
    let segments = norm
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| Name::new(s, sp))
        .collect();
    ConPath { segments }
}

fn mk_app(fn_term: Term, mut new_args: Vec<Term>, sp: Span) -> Term {
    if new_args.is_empty() {
        return fn_term;
    }
    match fn_term {
        Term::App(head, mut existing, _) => {
            existing.append(&mut new_args);
            Term::App(head, existing, sp)
        }
        other => Term::App(Box::new(other), new_args, sp),
    }
}

fn mk_field_optic(col: &str, sp: Span) -> Term {
    Term::Optic(vec![OpticSeg::Field(Name::new(col, sp))], sp)
}

fn q_helper(member: &str, sp: Span) -> Term {
    mk_var(Some("__cinch_rel_q"), member, sp)
}

fn t_helper(member: &str, sp: Span) -> Term {
    mk_var(Some("__cinch_rel_t"), member, sp)
}

/// Normalize curried applications and `x |> f` into `(head, args)`.
fn flatten_call(term: &Term) -> (&Term, Vec<&Term>) {
    match term {
        Term::App(head, args, _) => {
            if let Term::Var(vp) = head.as_ref() {
                if vp.quals.is_empty() && vp.name.text == "|>" && args.len() == 2 {
                    let (f_head, mut f_args) = flatten_call(&args[1]);
                    f_args.push(&args[0]);
                    return (f_head, f_args);
                }
                if vp.quals.is_empty() && vp.name.text == "$" && args.len() == 2 {
                    let (f_head, mut f_args) = flatten_call(&args[0]);
                    f_args.push(&args[1]);
                    return (f_head, f_args);
                }
            }
            let (inner_h, mut inner_args) = flatten_call(head);
            inner_args.extend(args.iter());
            (inner_h, inner_args)
        }
        other => (other, Vec::new()),
    }
}

fn head_var_name(term: &Term) -> Option<String> {
    match term {
        Term::Var(vp) => Some(var_path_string(vp)),
        Term::TypeApp(inner, _, _) => head_var_name(inner),
        _ => None,
    }
}

fn is_named_call(want: &str, term: &Term) -> bool {
    head_var_name(term).is_some_and(|n| last_seg(&n) == want)
}

// ---------------------------------------------------------------------------
// Public fast-path predicates
// ---------------------------------------------------------------------------

#[crate::grows_stack]
pub fn term_has_local_query(term: &Term) -> bool {
    match term {
        Term::Var(vp) => vp.quals.is_empty() && vp.name.text == "__cinch_local_query__",
        Term::App(f, args, _) => {
            term_has_local_query(f) || args.iter().any(term_has_local_query)
        }
        Term::Lam(_, b, _)
        | Term::Ann(b, _, _)
        | Term::Neg(b, _)
        | Term::Proj(b, _, _)
        | Term::TypeApp(b, _, _)
        | Term::CpsWrap(b, _)
        | Term::Quote { body: b, .. }
        | Term::Splice { body: b, .. } => term_has_local_query(b),
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            ds.iter().any(local_decl_has_query) || term_has_local_query(b)
        }
        Term::If { cond, then, els, .. } => {
            term_has_local_query(cond) || term_has_local_query(then) || term_has_local_query(els)
        }
        Term::Case(scrut, alts, _) => {
            term_has_local_query(scrut)
                || alts
                    .iter()
                    .any(|a| a.as_arm().is_some_and(|arm| term_has_local_query(&arm.body)))
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => xs.iter().any(term_has_local_query),
        Term::Do { stmts, .. } => stmts.iter().any(|s| match s {
            DoStmt::Bind { term, .. } | DoStmt::Using { term, .. } | DoStmt::Expr { term, .. } => {
                term_has_local_query(term)
            }
            DoStmt::Let { decls, .. } => decls.iter().any(local_decl_has_query),
            DoStmt::Splice { body, .. } => term_has_local_query(body),
        }),
        _ => false,
    }
}

fn local_decl_has_query(ld: &LocalDecl) -> bool {
    match ld {
        LocalDecl::Eq { body, .. } | LocalDecl::Bind { body, .. } | LocalDecl::Lazy { body, .. } => {
            term_has_local_query(body)
        }
        LocalDecl::Sig { name, .. } => name.text.starts_with("$query$"),
    }
}

pub fn equation_has_local_query(eq: &Equation) -> bool {
    term_has_local_query(&eq.body) || eq.locals.iter().any(local_decl_has_query)
}

fn is_non_builtin_attr(a: &Attribute) -> bool {
    let nm = a.name();
    !BUILTIN_COMPILER_ATTRS.contains(&nm.as_str())
}

#[crate::grows_stack]
fn decl_needs_rel(d: &Decl) -> bool {
    match d {
        Decl::Meta(MetaDecl::Insert { .. }) => true,
        Decl::ValueSig { modifier: Some(m), .. } if m.text == "query" => true,
        Decl::ValueSig { ty, .. } => parse_table_sig(Some(ty)).is_some(),
        Decl::Equation { modifier, eq } => {
            modifier.as_ref().is_some_and(|m| m.text == "query")
                || equation_has_local_query(eq)
                || classify_table_rhs(None, &eq.body).is_some()
                || term_mentions_rel_do(&eq.body)
        }
        Decl::Attributed { attrs, inner } => {
            attrs.iter().any(is_non_builtin_attr) || decl_needs_rel(inner)
        }
        Decl::Data(dd) => match &dd.body {
            DataBody::Ctors(cs) => cs.iter().any(|c| c.attrs.iter().any(is_non_builtin_attr)),
            DataBody::Record { fields, .. } => fields.iter().any(|f| {
                f.as_field()
                    .is_some_and(|fi| fi.attrs.iter().any(is_non_builtin_attr))
            }),
        },
        Decl::Instance(inst) => inst.methods.iter().any(equation_has_local_query),
        Decl::Module(sub) => module_needs_rel_pipeline(sub),
        _ => false,
    }
}

#[crate::grows_stack]
fn term_mentions_rel_do(term: &Term) -> bool {
    match term {
        Term::Do { provider, stmts, .. } => {
            provider
                .as_ref()
                .is_some_and(|cp| matches!(last_seg(&con_path_string(cp)), "Query" | "QuerySequencing"))
                || stmts.iter().any(|s| match s {
                    DoStmt::Expr { term: t, .. } => {
                        let (h, _) = flatten_call(t);
                        is_named_call("guard", h)
                    }
                    DoStmt::Bind { term: t, .. } => {
                        let (h, _) = flatten_call(t);
                        is_named_call("by", h) || is_named_call("each", h) || term_mentions_rel_do(t)
                    }
                    _ => false,
                })
        }
        Term::App(f, args, _) => term_mentions_rel_do(f) || args.iter().any(term_mentions_rel_do),
        Term::Lam(_, b, _) => term_mentions_rel_do(b),
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            ds.iter().any(|d| match d {
                LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } => term_mentions_rel_do(body),
                LocalDecl::Sig { .. } => false,
            }) || term_mentions_rel_do(b)
        }
        _ => false,
    }
}

pub fn module_needs_rel_pipeline(m: &Module) -> bool {
    if is_stdlib_rel_mod(&m.name.text) {
        return false;
    }
    m.inner_attrs.iter().any(is_non_builtin_attr)
        || m.attrs.iter().any(is_non_builtin_attr)
        || m.imports.iter().any(|imp| {
            let p = imp.path.parts().join("/");
            matches!(p.as_str(), "data/table" | "data/query" | "meta/attr" | "meta/tables")
        })
        || m.decls.iter().any(decl_needs_rel)
}

// ---------------------------------------------------------------------------
// Core relational metadata types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Polarity {
    Pos,
    Neg,
}

#[derive(Clone, Debug)]
struct RelEdge {
    from: String,
    to: String,
    pol: Polarity,
    span: Span,
    via: String,
}

#[derive(Clone, Debug)]
struct RelScc {
    nodes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CsrKeyScalar {
    Str,
    Int,
    Nat,
    Bool,
    Char,
    Symbol,
    I64,
    U64,
}

impl CsrKeyScalar {
    fn hash_helper(self) -> &'static str {
        match self {
            CsrKeyScalar::Str => "csr-hash-string",
            CsrKeyScalar::Int => "csr-hash-int",
            CsrKeyScalar::Nat => "csr-hash-nat",
            CsrKeyScalar::Bool => "csr-hash-bool",
            CsrKeyScalar::Char => "csr-hash-char",
            CsrKeyScalar::Symbol => "csr-hash-symbol",
            CsrKeyScalar::I64 => "csr-hash-i64",
            CsrKeyScalar::U64 => "csr-hash-u64",
        }
    }
}

#[derive(Clone, Debug)]
enum TableKind {
    Open,
    OpenKeyed(Term),
    Close(Term),
    FromJson(String),
    FromList(Term),
    Attr(Vec<String>),
    AttrDefaults(Term, Vec<String>),
}

#[derive(Clone, Debug)]
struct TableDefInfo {
    mod_name: String,
    name: String,
    key: String,
    span: Span,
    sig: Option<Type>,
    orig_rhs: Term,
    is_open: bool,
    row_ty: Option<Type>,
    kind: TableKind,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct TypedAttrDef {
    mod_name: String,
    name: String,
    key: String,
    span: Span,
    defaults: Option<Term>,
    targets: Vec<String>,
}

#[derive(Clone, Debug)]
struct MetaInsertInfo {
    mod_name: String,
    span: Span,
    tbl_term: Term,
    tbl_key: Option<String>,
    rows_term: Term,
}

#[derive(Clone, Debug)]
enum QuerySummaryKind {
    Rel,
    Min,
    Max,
    Fold,
    FoldWiden(Term, Term),
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct QueryDefInfo {
    mod_name: String,
    name: String,
    key: String,
    span: Span,
    sig: Option<Type>,
    pats: Vec<Pat>,
    locals: Vec<LocalDecl>,
    body: Term,
    summary: QuerySummaryKind,
}

#[derive(Clone, Debug)]
struct IndexedTableSpec {
    tbl_key: String,
    cols: Vec<(String, CsrKeyScalar)>,
}

// ---------------------------------------------------------------------------
// Compile-time pure relational values (`RelVal`)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum RelVal {
    Unit,
    Bool(bool),
    Int(i128),
    Nat(u128),
    Char(char),
    Str(String),
    Sym(String),
    ModPath(String),
    SpanVal(u64, u64),
    Option(Option<Box<RelVal>>),
    List(Vec<RelVal>),
    Tuple(Vec<RelVal>),
    Con(String, Vec<RelVal>),
    Record {
        con: Option<String>,
        fields: Vec<(String, RelVal)>,
    },
    FieldGetter(String),
    Closure {
        pats: Vec<Pat>,
        body: Box<Term>,
        env: Vec<(String, RelVal)>,
        mod_name: String,
    },
    Builtin(String, Vec<RelVal>),
    DeclsAst(Vec<Decl>),
}

impl PartialEq for RelVal {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (RelVal::Unit, RelVal::Unit) => true,
            (RelVal::Bool(a), RelVal::Bool(b)) => a == b,
            (RelVal::Int(a), RelVal::Int(b)) => a == b,
            (RelVal::Nat(a), RelVal::Nat(b)) => a == b,
            (RelVal::Int(a), RelVal::Nat(b)) => *a >= 0 && (*a as u128) == *b,
            (RelVal::Nat(a), RelVal::Int(b)) => *b >= 0 && *a == (*b as u128),
            (RelVal::Char(a), RelVal::Char(b)) => a == b,
            (RelVal::Str(a), RelVal::Str(b)) => a == b,
            (RelVal::Sym(a), RelVal::Sym(b)) => a == b,
            (RelVal::ModPath(a), RelVal::ModPath(b)) => a == b,
            (RelVal::SpanVal(l1, c1), RelVal::SpanVal(l2, c2)) => l1 == l2 && c1 == c2,
            (RelVal::Option(a), RelVal::Option(b)) => a == b,
            (RelVal::List(a), RelVal::List(b)) | (RelVal::Tuple(a), RelVal::Tuple(b)) => a == b,
            (RelVal::Con(c1, a1), RelVal::Con(c2, a2)) => last_seg(c1) == last_seg(c2) && a1 == a2,
            (RelVal::Record { fields: f1, .. }, RelVal::Record { fields: f2, .. }) => {
                if f1.len() != f2.len() {
                    return false;
                }
                f1.iter()
                    .all(|(k, v1)| f2.iter().find(|(k2, _)| k2 == k).is_some_and(|(_, v2)| v1 == v2))
            }
            _ => false,
        }
    }
}

impl Eq for RelVal {}

impl std::hash::Hash for RelVal {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            RelVal::Unit => 0u8.hash(state),
            RelVal::Bool(b) => {
                1u8.hash(state);
                b.hash(state);
            }
            RelVal::Int(n) => {
                2u8.hash(state);
                if *n >= 0 {
                    (0u8, *n as u128).hash(state);
                } else {
                    (1u8, *n).hash(state);
                }
            }
            RelVal::Nat(n) => {
                2u8.hash(state);
                (0u8, *n).hash(state);
            }
            RelVal::Char(c) => {
                3u8.hash(state);
                c.hash(state);
            }
            RelVal::Str(s) => {
                4u8.hash(state);
                s.hash(state);
            }
            RelVal::Sym(s) => {
                5u8.hash(state);
                s.hash(state);
            }
            RelVal::ModPath(p) => {
                6u8.hash(state);
                p.hash(state);
            }
            RelVal::SpanVal(l, c) => {
                7u8.hash(state);
                l.hash(state);
                c.hash(state);
            }
            RelVal::Option(opt) => {
                8u8.hash(state);
                opt.hash(state);
            }
            RelVal::List(xs) => {
                9u8.hash(state);
                xs.hash(state);
            }
            RelVal::Tuple(xs) => {
                10u8.hash(state);
                xs.hash(state);
            }
            RelVal::Con(c, args) => {
                11u8.hash(state);
                last_seg(c).hash(state);
                args.hash(state);
            }
            RelVal::Record { fields, .. } => {
                12u8.hash(state);
                let mut sorted: Vec<(&str, &RelVal)> =
                    fields.iter().map(|(k, v)| (k.as_str(), v)).collect();
                sorted.sort_by_key(|(k, _)| *k);
                sorted.hash(state);
            }
            RelVal::FieldGetter(f) => {
                13u8.hash(state);
                f.hash(state);
            }
            _ => 14u8.hash(state),
        }
    }
}

fn cmp_rel_val(a: &RelVal, b: &RelVal) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (RelVal::Int(x), RelVal::Int(y)) => x.cmp(y),
        (RelVal::Nat(x), RelVal::Nat(y)) => x.cmp(y),
        (RelVal::Int(x), RelVal::Nat(y)) => (*x).cmp(&(*y as i128)),
        (RelVal::Nat(x), RelVal::Int(y)) => (*x as i128).cmp(y),
        (RelVal::Str(x), RelVal::Str(y)) | (RelVal::Sym(x), RelVal::Sym(y)) => x.cmp(y),
        (RelVal::Bool(x), RelVal::Bool(y)) => x.cmp(y),
        (RelVal::Char(x), RelVal::Char(y)) => x.cmp(y),
        (RelVal::Tuple(xs), RelVal::Tuple(ys)) | (RelVal::List(xs), RelVal::List(ys)) => {
            for (x, y) in xs.iter().zip(ys.iter()) {
                let c = cmp_rel_val(x, y);
                if c != Ordering::Equal {
                    return c;
                }
            }
            xs.len().cmp(&ys.len())
        }
        _ => render_rel_val(a).cmp(&render_rel_val(b)),
    }
}

fn render_rel_val(v: &RelVal) -> String {
    match v {
        RelVal::Unit => "()".into(),
        RelVal::Bool(true) => "True".into(),
        RelVal::Bool(false) => "False".into(),
        RelVal::Int(n) => n.to_string(),
        RelVal::Nat(n) => n.to_string(),
        RelVal::Char(c) => format!("{c:?}"),
        RelVal::Str(s) => format!("{s:?}"),
        RelVal::Sym(s) => format!("'{s}"),
        RelVal::ModPath(p) => format!("ModulePath({p:?})"),
        RelVal::SpanVal(l, c) => format!("Span({l}, {c})"),
        RelVal::Option(None) => "None".into(),
        RelVal::Option(Some(x)) => format!("Some({})", render_rel_val(x)),
        RelVal::List(xs) => format!(
            "[{}]",
            xs.iter().map(render_rel_val).collect::<Vec<_>>().join(", ")
        ),
        RelVal::Tuple(xs) => format!(
            "({})",
            xs.iter().map(render_rel_val).collect::<Vec<_>>().join(", ")
        ),
        RelVal::Con(c, args) => {
            if args.is_empty() {
                c.clone()
            } else {
                format!(
                    "{c} {}",
                    args.iter().map(render_rel_val).collect::<Vec<_>>().join(" ")
                )
            }
        }
        RelVal::Record { con, fields } => {
            let prefix = con.as_deref().unwrap_or("");
            let fs = fields
                .iter()
                .map(|(k, fv)| format!("{k} = {}", render_rel_val(fv)))
                .collect::<Vec<_>>()
                .join(", ");
            if prefix.is_empty() {
                format!("{{ {fs} }}")
            } else {
                format!("{prefix} {{ {fs} }}")
            }
        }
        _ => "<fn>".into(),
    }
}

fn push_unique_val(vec: &mut Vec<RelVal>, v: RelVal) -> bool {
    if vec.iter().any(|x| x == &v) {
        false
    } else {
        vec.push(v);
        true
    }
}

// ---------------------------------------------------------------------------
// 1. Polarity-aware dependency extraction & Tarjan SCC stratification
// ---------------------------------------------------------------------------

fn is_neg_barrier_fn(name: &str) -> bool {
    matches!(
        last_seg(name),
        "none?" | "count" | "group-by" | "sort-by" | "to-list" | "to-set" | "one"
    )
}

#[crate::grows_stack]
fn extract_rel_edges(
    owner_key: &str,
    resolve_target: &dyn Fn(&str) -> Option<String>,
    pol: Polarity,
    via: &str,
    term: &Term,
    out: &mut Vec<RelEdge>,
) {
    let (head, args) = flatten_call(term);
    if let Some(hname) = head_var_name(head) {
        if is_neg_barrier_fn(&hname) && !args.is_empty() {
            let next_via = last_seg(&hname);
            for a in args {
                extract_rel_edges(owner_key, resolve_target, Polarity::Neg, next_via, a, out);
            }
            return;
        }
    }
    match term {
        Term::Var(vp) => {
            let raw = var_path_string(vp);
            if let Some(dep) = resolve_target(&raw) {
                out.push(RelEdge {
                    from: owner_key.to_string(),
                    to: dep,
                    pol,
                    span: vp.span(),
                    via: via.to_string(),
                });
            }
        }
        Term::Con(cp) => {
            let raw = con_path_string(cp);
            if let Some(dep) = resolve_target(&raw) {
                out.push(RelEdge {
                    from: owner_key.to_string(),
                    to: dep,
                    pol,
                    span: cp.span(),
                    via: via.to_string(),
                });
            }
        }
        Term::App(f, a, _) => {
            extract_rel_edges(owner_key, resolve_target, pol, via, f, out);
            for x in a {
                extract_rel_edges(owner_key, resolve_target, pol, via, x, out);
            }
        }
        Term::Lam(_, b, _)
        | Term::Ann(b, _, _)
        | Term::Neg(b, _)
        | Term::Proj(b, _, _)
        | Term::TypeApp(b, _, _)
        | Term::CpsWrap(b, _) => {
            extract_rel_edges(owner_key, resolve_target, pol, via, b, out);
        }
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            for ld in ds {
                if let LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } = ld
                {
                    extract_rel_edges(owner_key, resolve_target, pol, via, body, out);
                }
            }
            extract_rel_edges(owner_key, resolve_target, pol, via, b, out);
        }
        Term::If { cond, then, els, .. } => {
            extract_rel_edges(owner_key, resolve_target, pol, via, cond, out);
            extract_rel_edges(owner_key, resolve_target, pol, via, then, out);
            extract_rel_edges(owner_key, resolve_target, pol, via, els, out);
        }
        Term::Case(scrut, alts, _) => {
            extract_rel_edges(owner_key, resolve_target, pol, via, scrut, out);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    if let Some(g) = &arm.guard {
                        extract_rel_edges(owner_key, resolve_target, pol, via, g, out);
                    }
                    extract_rel_edges(owner_key, resolve_target, pol, via, &arm.body, out);
                }
            }
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => {
            for x in xs {
                extract_rel_edges(owner_key, resolve_target, pol, via, x, out);
            }
        }
        Term::Record { spread, fields, .. } => {
            if let Some(sp) = spread {
                extract_rel_edges(owner_key, resolve_target, pol, via, sp, out);
            }
            for fi in fields {
                if let RecordFieldInit::Field { value: Some(v), .. } = fi {
                    extract_rel_edges(owner_key, resolve_target, pol, via, v, out);
                }
            }
        }
        Term::Do { stmts, .. } => {
            for s in stmts {
                match s {
                    DoStmt::Bind { term: t, .. }
                    | DoStmt::Using { term: t, .. }
                    | DoStmt::Expr { term: t, .. } => {
                        extract_rel_edges(owner_key, resolve_target, pol, via, t, out);
                    }
                    DoStmt::Let { decls, .. } => {
                        for ld in decls {
                            if let LocalDecl::Eq { body, .. }
                            | LocalDecl::Bind { body, .. }
                            | LocalDecl::Lazy { body, .. } = ld
                            {
                                extract_rel_edges(owner_key, resolve_target, pol, via, body, out);
                            }
                        }
                    }
                    DoStmt::Splice { body, .. } => {
                        extract_rel_edges(owner_key, resolve_target, pol, via, body, out);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Tarjan's strongly connected components algorithm in bottom-up dependency order
/// (dependencies precede dependents).
fn stratify_graph(nodes: &[String], edges: &[RelEdge]) -> Vec<RelScc> {
    let mut all_nodes: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for n in nodes {
        if seen.insert(n.clone()) {
            all_nodes.push(n.clone());
        }
    }
    for e in edges {
        if seen.insert(e.from.clone()) {
            all_nodes.push(e.from.clone());
        }
        if seen.insert(e.to.clone()) {
            all_nodes.push(e.to.clone());
        }
    }

    struct Tarjan<'a> {
        edges: &'a [RelEdge],
        next_idx: usize,
        indices: HashMap<String, usize>,
        lowlink: HashMap<String, usize>,
        on_stack: HashSet<String>,
        stack: Vec<String>,
        sccs: Vec<RelScc>,
    }

    impl<'a> Tarjan<'a> {
        fn strongconnect(&mut self, v: &str) {
            let idx = self.next_idx;
            self.next_idx += 1;
            self.indices.insert(v.to_string(), idx);
            self.lowlink.insert(v.to_string(), idx);
            self.stack.push(v.to_string());
            self.on_stack.insert(v.to_string());

            let deps: Vec<String> = self
                .edges
                .iter()
                .filter(|e| e.from == v)
                .map(|e| e.to.clone())
                .collect();
            for w in deps {
                if !self.indices.contains_key(&w) {
                    self.strongconnect(&w);
                    let lw = self.lowlink[&w];
                    let lv = self.lowlink[v];
                    if lw < lv {
                        self.lowlink.insert(v.to_string(), lw);
                    }
                } else if self.on_stack.contains(&w) {
                    let iw = self.indices[&w];
                    let lv = self.lowlink[v];
                    if iw < lv {
                        self.lowlink.insert(v.to_string(), iw);
                    }
                }
            }

            if self.lowlink[v] == self.indices[v] {
                let mut comp = Vec::new();
                while let Some(top) = self.stack.pop() {
                    self.on_stack.remove(&top);
                    let done = top == v;
                    comp.push(top);
                    if done {
                        break;
                    }
                }
                self.sccs.push(RelScc { nodes: comp });
            }
        }
    }

    let mut st = Tarjan {
        edges,
        next_idx: 0,
        indices: HashMap::new(),
        lowlink: HashMap::new(),
        on_stack: HashSet::new(),
        stack: Vec::new(),
        sccs: Vec::new(),
    };
    for n in &all_nodes {
        if !st.indices.contains_key(n) {
            st.strongconnect(n);
        }
    }
    st.sccs
}

fn check_stratification(code: &str, sccs: &[RelScc], edges: &[RelEdge]) -> Result<()> {
    for scc in sccs {
        let set: HashSet<&str> = scc.nodes.iter().map(String::as_str).collect();
        for e in edges {
            if e.pol == Polarity::Neg && set.contains(e.from.as_str()) && set.contains(e.to.as_str())
            {
                let cycle_names = scc
                    .nodes
                    .iter()
                    .map(|s| last_seg(s))
                    .collect::<Vec<_>>()
                    .join(" -> ");
                return Err(Error::at(
                    e.span,
                    format!(
                        "{code}: unstratified negation or aggregation (`{}`) inside recursive cycle ({cycle_names})",
                        e.via
                    ),
                ));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 2. Table & Zero-Keyword Attribute Discovery
// ---------------------------------------------------------------------------

fn flatten_type_app(ty: &Type) -> (&Type, Vec<&Type>) {
    match ty {
        Type::App(f, a, _) => {
            let (h, mut args) = flatten_type_app(f);
            args.push(a);
            (h, args)
        }
        other => (other, Vec::new()),
    }
}

/// Extract `(is_open, row_ty)` from `Table Open a` or `Table Closed a`.
fn parse_table_sig(sig: Option<&Type>) -> Option<(bool, Type)> {
    let ty = sig?;
    let (head, args) = flatten_type_app(ty);
    if let Type::Con(cp, _) = head {
        if last_seg(&con_path_string(cp)) == "Table" && args.len() == 2 {
            if let Type::Con(mcp, _) = args[0] {
                let mcp_str = con_path_string(mcp);
                let mode = last_seg(&mcp_str);
                if mode == "Open" || mode == "Closed" {
                    return Some((mode == "Open", args[1].clone()));
                }
            }
        }
    }
    None
}

fn extract_target_strs(term: &Term) -> Vec<String> {
    match term {
        Term::List(items, _) => items
            .iter()
            .filter_map(|it| match it {
                Term::Con(cp) => Some(last_seg(&con_path_string(cp)).to_string()),
                Term::Var(vp) => Some(last_seg(&var_path_string(vp)).to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn classify_table_rhs(sig: Option<&Type>, rhs: &Term) -> Option<(bool, TableKind)> {
    let tbl_sig = parse_table_sig(sig);
    let has_tbl_sig = tbl_sig.is_some();
    let sig_open = tbl_sig.as_ref().is_some_and(|(o, _)| *o);

    let (head, args) = flatten_call(rhs);
    let fn_name = head_var_name(head)?;
    let short = last_seg(&fn_name);

    match (fn_name.as_str(), short, args.as_slice()) {
        (f, s, [])
            if f == "table/open"
                || f == "data/table/open"
                || f == "data/table.open"
                || (has_tbl_sig && s == "open") =>
        {
            Some((true, TableKind::Open))
        }
        (f, s, [key_e])
            if f == "table/open-keyed"
                || f == "data/table/open-keyed"
                || f == "data/table.open-keyed"
                || s == "open-keyed" =>
        {
            Some((true, TableKind::OpenKeyed((*key_e).clone())))
        }
        (f, s, [src_e])
            if f == "table/close"
                || f == "data/table/close"
                || f == "data/table.close"
                || (has_tbl_sig && s == "close") =>
        {
            Some((false, TableKind::Close((*src_e).clone())))
        }
        (f, s, [Term::Str(path, _)])
            if f == "table/from-json"
                || f == "data/table/from-json"
                || f == "data/table.from-json"
                || (has_tbl_sig && s == "from-json") =>
        {
            Some((false, TableKind::FromJson(path.clone())))
        }
        (f, s, [list_e])
            if f == "table/from-list"
                || f == "data/table/from-list"
                || f == "data/table.from-list"
                || (has_tbl_sig && !sig_open && s == "from-list") =>
        {
            Some((false, TableKind::FromList((*list_e).clone())))
        }
        (f, s, [targets_e])
            if f == "meta/attr/attr"
                || f == "attr/attr"
                || f == "meta/attr.attr"
                || (has_tbl_sig && s == "attr") =>
        {
            Some((false, TableKind::Attr(extract_target_strs(targets_e))))
        }
        (f, s, [def_e, targets_e])
            if f == "meta/attr/attr-defaults"
                || f == "attr/attr-defaults"
                || f == "meta/attr.attr-defaults"
                || s == "attr-defaults" =>
        {
            Some((
                false,
                TableKind::AttrDefaults((*def_e).clone(), extract_target_strs(targets_e)),
            ))
        }
        _ => None,
    }
}

fn collect_mod_sigs(decls: &[Decl], out: &mut HashMap<String, Type>) {
    for d in decls {
        match d {
            Decl::ValueSig { name, ty, .. } => {
                out.insert(name.text.clone(), ty.clone());
            }
            Decl::Attributed { inner, .. } => collect_mod_sigs(std::slice::from_ref(inner), out),
            _ => {}
        }
    }
}

fn discover_mod_tables(
    mname: &str,
    sigs: &HashMap<String, Type>,
    decls: &[Decl],
    tables: &mut Vec<TableDefInfo>,
    attrs: &mut Vec<TypedAttrDef>,
) {
    for d in decls {
        match d {
            Decl::Equation { eq, .. } if eq.pats.is_empty() && eq.guard.is_none() => {
                let sig = sigs.get(&eq.name.text);
                if let Some((is_open, kind)) = classify_table_rhs(sig, &eq.body) {
                    let row_ty = parse_table_sig(sig).map(|(_, rty)| rty);
                    let key = format!("{mname}/{}", eq.name.text);
                    match &kind {
                        TableKind::Attr(tgts) => {
                            attrs.push(TypedAttrDef {
                                mod_name: mname.to_string(),
                                name: eq.name.text.clone(),
                                key: key.clone(),
                                span: eq.span,
                                defaults: None,
                                targets: tgts.clone(),
                            });
                        }
                        TableKind::AttrDefaults(def_e, tgts) => {
                            attrs.push(TypedAttrDef {
                                mod_name: mname.to_string(),
                                name: eq.name.text.clone(),
                                key: key.clone(),
                                span: eq.span,
                                defaults: Some(def_e.clone()),
                                targets: tgts.clone(),
                            });
                        }
                        _ => {}
                    }
                    tables.push(TableDefInfo {
                        mod_name: mname.to_string(),
                        name: eq.name.text.clone(),
                        key,
                        span: eq.span,
                        sig: sig.cloned(),
                        orig_rhs: eq.body.clone(),
                        is_open,
                        row_ty,
                        kind,
                    });
                }
            }
            Decl::Attributed { inner, .. } => {
                discover_mod_tables(mname, sigs, std::slice::from_ref(inner), tables, attrs);
            }
            _ => {}
        }
    }
}

fn canon_meta_table(export_name: &str) -> String {
    format!("meta/tables/{export_name}")
}

fn build_mod_table_scope(m: &Module, all_tables: &[TableDefInfo]) -> HashMap<String, String> {
    let mname = m.name.text.as_str();
    let mut scope: HashMap<String, String> = HashMap::new();
    for td in all_tables {
        scope.insert(td.key.clone(), td.key.clone());
        if td.mod_name == mname {
            scope.insert(td.name.clone(), td.key.clone());
        }
    }
    for ex in META_TABLES_EXPORTS {
        let canon = canon_meta_table(ex);
        scope.insert(format!("meta/tables/{ex}"), canon.clone());
        scope.insert(format!("tables/{ex}"), canon);
    }

    for imp in &m.imports {
        let path = imp.path.parts().join("/");
        let hidden: HashSet<&str> = imp.hidden.iter().map(|h| h.text.as_str()).collect();
        if path == "meta/tables" {
            if let Some(al) = &imp.alias {
                for ex in META_TABLES_EXPORTS {
                    scope.insert(format!("{}/{ex}", al.text), canon_meta_table(ex));
                }
            }
            for ex in META_TABLES_EXPORTS {
                if hidden.contains(ex) {
                    continue;
                }
                if imp.members.is_empty() {
                    if imp.alias.is_none() {
                        scope.insert((*ex).to_string(), canon_meta_table(ex));
                    }
                } else if let Some(mem) = imp.members.iter().find(|mm| mm.name.text == *ex) {
                    let bound = mem
                        .as_name
                        .as_ref()
                        .map(|a| a.text.clone())
                        .unwrap_or_else(|| (*ex).to_string());
                    scope.insert(bound, canon_meta_table(ex));
                }
            }
        } else {
            let from_mod: Vec<&TableDefInfo> =
                all_tables.iter().filter(|td| td.mod_name == path).collect();
            if let Some(al) = &imp.alias {
                for td in &from_mod {
                    scope.insert(format!("{}/{}", al.text, td.name), td.key.clone());
                }
            }
            for td in &from_mod {
                if hidden.contains(td.name.as_str()) {
                    continue;
                }
                if imp.members.is_empty() {
                    if imp.alias.is_none() {
                        scope.insert(td.name.clone(), td.key.clone());
                    }
                } else if let Some(mem) = imp.members.iter().find(|mm| mm.name.text == td.name) {
                    let bound = mem
                        .as_name
                        .as_ref()
                        .map(|a| a.text.clone())
                        .unwrap_or_else(|| td.name.clone());
                    scope.insert(bound, td.key.clone());
                }
            }
        }
    }
    scope
}

fn resolve_in_scope(scope: &HashMap<String, String>, raw: &str) -> Option<String> {
    let slashed = raw.replace('.', "/");
    if let Some(k) = scope.get(&slashed) {
        return Some(k.clone());
    }
    if let Some(k) = scope.get(raw) {
        return Some(k.clone());
    }
    if slashed.starts_with("meta/tables/") {
        return Some(slashed);
    }
    None
}

// ---------------------------------------------------------------------------
// 3. Zero-Keyword Typed Attributes (`meta/attr` & `meta/attr-defaults`)
// ---------------------------------------------------------------------------

fn is_keyed_update_body(body: &str) -> bool {
    let t = body.trim();
    if t.is_empty() {
        return false;
    }
    let bytes = t.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'!' | b'/' | b'<' | b'>' if depth == 0 => {
                if bytes.get(i + 1) == Some(&b'=') {
                    i += 2;
                    continue;
                }
            }
            b'=' if depth == 0 => {
                let next = bytes.get(i + 1).copied();
                if next != Some(b'=') && next != Some(b'>') {
                    return true;
                }
                i += 2;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    false
}

#[crate::grows_stack]
fn subst_default_placeholder(def_term: &Term, term: &mut Term) {
    match term {
        Term::Var(vp) if vp.quals.is_empty() && vp.name.text == "__cinch_attr_def__" => {
            *term = def_term.clone();
        }
        Term::Record { spread, fields, .. } => {
            if let Some(sp) = spread {
                subst_default_placeholder(def_term, sp);
            }
            for f in fields {
                if let RecordFieldInit::Field { value: Some(v), .. } = f {
                    subst_default_placeholder(def_term, v);
                }
            }
        }
        Term::App(f, args, _) => {
            subst_default_placeholder(def_term, f);
            for a in args {
                subst_default_placeholder(def_term, a);
            }
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => {
            for x in xs {
                subst_default_placeholder(def_term, x);
            }
        }
        _ => {}
    }
}

fn parse_generated_decls(src: &str, fixities: &FixityTable) -> Result<Vec<Decl>> {
    let toks = crate::lexer::lex(src)?;
    let laid_out = crate::layout::layout(toks)?;
    let parsed = crate::parser::parse_module(&laid_out, fixities)?;
    Ok(parsed.module.decls)
}

fn parse_attr_payload_term(
    sp: Span,
    tad: &TypedAttrDef,
    args: Option<&str>,
    fixities: &FixityTable,
) -> Result<Term> {
    let trimmed = args.map(str::trim).unwrap_or("");
    if trimmed.is_empty() {
        return Ok(tad
            .defaults
            .clone()
            .unwrap_or(Term::Unit(sp)));
    }
    let body_txt = trimmed.strip_prefix('=').map(str::trim).unwrap_or(trimmed);
    if let Some(def_e) = &tad.defaults {
        if is_keyed_update_body(body_txt) {
            let src = format!("__attr_val = {{ ..__cinch_attr_def__, {body_txt} }}\n");
            let decls = parse_generated_decls(&src, fixities).map_err(|e| {
                Error::at(
                    sp,
                    format!("invalid record-update attribute payload `{body_txt}`: {}", e.message),
                )
            })?;
            if let Some(Decl::Equation { eq, .. }) = decls.into_iter().next() {
                let mut rhs = eq.body.clone();
                subst_default_placeholder(def_e, &mut rhs);
                return Ok(rhs);
            }
            return Err(Error::at(
                sp,
                format!("invalid record-update attribute payload `{body_txt}`"),
            ));
        }
    }
    let src = format!("__attr_val = ({body_txt})\n");
    let decls = parse_generated_decls(&src, fixities).map_err(|e| {
        Error::at(
            sp,
            format!("invalid attribute payload `{body_txt}`: {}", e.message),
        )
    })?;
    if let Some(Decl::Equation { eq, .. }) = decls.into_iter().next() {
        return Ok(eq.body.clone());
    }
    Err(Error::at(
        sp,
        format!("invalid attribute payload `{body_txt}`"),
    ))
}

struct SiteAttr {
    mod_name: String,
    span: Span,
    raw_name: String,
    args: Option<String>,
    site_kind: &'static str,
    target_sym: String,
    member: Option<String>,
}

fn decl_site_kind_and_name(d: &Decl) -> Option<(&'static str, String)> {
    match d {
        Decl::ValueSig { name, .. } => Some(("OnFunction", name.text.clone())),
        Decl::Equation { eq, .. } => Some(("OnFunction", eq.name.text.clone())),
        Decl::Foreign(f) => Some(("OnFunction", f.name.text.clone())),
        Decl::Prim(p) => Some(("OnFunction", p.name.text.clone())),
        Decl::Data(dd) => Some(("OnType", dd.name.text.clone())),
        Decl::Codata(cd) => Some(("OnType", cd.name.text.clone())),
        Decl::TypeAlias(ta) => Some(("OnType", ta.name.text.clone())),
        Decl::OpaqueType(ot) => Some(("OnType", ot.name.text.clone())),
        Decl::OpenData(od) => Some(("OnType", od.name.text.clone())),
        Decl::TypeFamily(tf) => Some(("OnType", tf.name.text.clone())),
        Decl::Instance(inst) => Some((
            "OnInstance",
            inst.name
                .as_ref()
                .map(|n| n.text.clone())
                .unwrap_or_else(|| "<instance>".to_string()),
        )),
        Decl::Module(sub) => Some(("OnModule", sub.name.text.clone())),
        Decl::Attributed { inner, .. } => decl_site_kind_and_name(inner),
        _ => None,
    }
}

fn drain_matching_attrs(
    mod_name: &str,
    scope: &HashMap<String, String>,
    attr_keys: &HashSet<String>,
    attrs: &mut Vec<Attribute>,
    site_kind: &'static str,
    target_sym: &str,
    member: Option<&str>,
    out: &mut Vec<SiteAttr>,
) {
    let mut kept = Vec::with_capacity(attrs.len());
    for a in attrs.drain(..) {
        let raw_name = a.name();
        if let Some(tkey) = resolve_in_scope(scope, &raw_name) {
            if attr_keys.contains(&tkey) {
                out.push(SiteAttr {
                    mod_name: mod_name.to_string(),
                    span: a.span,
                    raw_name,
                    args: a.args.clone(),
                    site_kind,
                    target_sym: target_sym.to_string(),
                    member: member.map(ToOwned::to_owned),
                });
                continue;
            }
        }
        kept.push(a);
    }
    *attrs = kept;
}

#[crate::grows_stack]
fn harvest_decl_typed_attrs(
    mname: &str,
    scope: &HashMap<String, String>,
    attr_keys: &HashSet<String>,
    decl: &mut Decl,
    out: &mut Vec<SiteAttr>,
) {
    match decl {
        Decl::Attributed { attrs, inner } => {
            if let Some((skind, dname)) = decl_site_kind_and_name(inner) {
                let sym = format!("{mname}/{dname}");
                drain_matching_attrs(mname, scope, attr_keys, attrs, skind, &sym, None, out);
            }
            harvest_decl_typed_attrs(mname, scope, attr_keys, inner, out);
        }
        Decl::Data(dd) => {
            let sym = format!("{mname}/{}", dd.name.text);
            match &mut dd.body {
                DataBody::Ctors(ctors) => {
                    for c in ctors {
                        let cname = c.name.text.clone();
                        drain_matching_attrs(
                            mname,
                            scope,
                            attr_keys,
                            &mut c.attrs,
                            "OnConstructor",
                            &sym,
                            Some(&cname),
                            out,
                        );
                    }
                }
                DataBody::Record { fields, .. } => {
                    for fd in fields {
                        if let Some(fi) = fd.as_field_mut() {
                            let fname = fi.name.text.clone();
                            drain_matching_attrs(
                                mname,
                                scope,
                                attr_keys,
                                &mut fi.attrs,
                                "OnField",
                                &sym,
                                Some(&fname),
                                out,
                            );
                        }
                    }
                }
            }
        }
        Decl::OpenData(od) => {
            let sym = format!("{mname}/{}", od.name.text);
            for c in &mut od.ctors {
                let cname = c.name.text.clone();
                drain_matching_attrs(
                    mname,
                    scope,
                    attr_keys,
                    &mut c.attrs,
                    "OnConstructor",
                    &sym,
                    Some(&cname),
                    out,
                );
            }
        }
        Decl::Extend(ext) => {
            let raw_t = con_path_string(&ext.target);
            let sym = if raw_t.contains('/') {
                raw_t
            } else {
                format!("{mname}/{raw_t}")
            };
            for c in &mut ext.ctors {
                let cname = c.name.text.clone();
                drain_matching_attrs(
                    mname,
                    scope,
                    attr_keys,
                    &mut c.attrs,
                    "OnConstructor",
                    &sym,
                    Some(&cname),
                    out,
                );
            }
        }
        Decl::Codata(cd) => {
            let sym = format!("{mname}/{}", cd.name.text);
            for fd in &mut cd.fields {
                if let Some(fi) = fd.as_field_mut() {
                    let fname = fi.name.text.clone();
                    drain_matching_attrs(
                        mname,
                        scope,
                        attr_keys,
                        &mut fi.attrs,
                        "OnField",
                        &sym,
                        Some(&fname),
                        out,
                    );
                }
            }
        }
        _ => {}
    }
}

fn mk_unit_witness_decls(sp: Span, wname: &str, call_term: Term) -> Vec<Decl> {
    let unit_ty = Type::Con(
        ConPath {
            segments: vec![Name::new("Unit", sp)],
        },
        sp,
    );
    vec![
        Decl::ValueSig {
            name: Name::new(wname, sp),
            modifier: None,
            ty: unit_ty,
            span: sp,
        },
        Decl::Equation {
            modifier: None,
            eq: Arc::new(Equation {
                attrs: Vec::new(),
                name: Name::new(wname, sp),
                pats: Vec::new(),
                guard: None,
                body: call_term,
                locals: Vec::new(),
                span: sp,
            }),
        },
    ]
}

// ---------------------------------------------------------------------------
// 4. Pure Compile-Time Relational & `query` Evaluator
// ---------------------------------------------------------------------------

struct EvalCtx<'a> {
    store: &'a BTreeMap<String, Vec<RelVal>>,
    mod_scopes: &'a HashMap<String, HashMap<String, String>>,
    fn_defs: &'a HashMap<String, Vec<Equation>>,
    query_defs: &'a HashMap<String, QueryDefInfo>,
    query_memo: HashMap<(String, Vec<RelVal>), RelVal>,
    query_active: HashSet<(String, Vec<RelVal>)>,
}

impl<'a> EvalCtx<'a> {
    fn eval(&mut self, fuel: usize, mod_name: &str, env: &[(String, RelVal)], term: &Term) -> RelVal {
        if fuel == 0 {
            return RelVal::Unit;
        }
        let f1 = fuel - 1;
        match term {
            Term::Unit(_) => RelVal::Unit,
            Term::Int(digits, _) => {
                if let Ok(n) = digits.replace('_', "").parse::<i128>() {
                    RelVal::Int(n)
                } else {
                    RelVal::Int(0)
                }
            }
            Term::Str(s, _) => RelVal::Str(s.clone()),
            Term::Char(s, _) => RelVal::Char(s.chars().next().unwrap_or('\0')),
            Term::Sym(s, _) => RelVal::Sym(s.clone()),
            Term::Optic(segs, _) => {
                if let [OpticSeg::Field(n)] = segs.as_slice() {
                    RelVal::FieldGetter(n.text.clone())
                } else {
                    RelVal::Unit
                }
            }
            Term::Neg(inner, _) => match self.eval(f1, mod_name, env, inner) {
                RelVal::Int(n) => RelVal::Int(-n),
                RelVal::Nat(n) => RelVal::Int(-(n as i128)),
                other => other,
            },
            Term::Ann(inner, _, _)
            | Term::TypeApp(inner, _, _)
            | Term::CpsWrap(inner, _) => self.eval(f1, mod_name, env, inner),
            Term::Tuple(xs, _) => RelVal::Tuple(
                xs.iter()
                    .map(|x| self.eval(f1, mod_name, env, x))
                    .collect(),
            ),
            Term::List(xs, _) => RelVal::List(
                xs.iter()
                    .map(|x| self.eval(f1, mod_name, env, x))
                    .collect(),
            ),
            Term::Con(cp) => {
                let cname = con_path_string(cp);
                match last_seg(&cname) {
                    "True" => RelVal::Bool(true),
                    "False" => RelVal::Bool(false),
                    "None" => RelVal::Option(None),
                    "Nil" => RelVal::List(Vec::new()),
                    _ => RelVal::Con(cname, Vec::new()),
                }
            }
            Term::Var(vp) => {
                let raw = var_path_string(vp);
                if vp.quals.is_empty() {
                    if let Some((_, v)) = env.iter().rev().find(|(k, _)| k == &vp.name.text) {
                        return v.clone();
                    }
                }
                if let Some(sc) = self.mod_scopes.get(mod_name) {
                    if let Some(tkey) = resolve_in_scope(sc, &raw) {
                        if let Some(rows) = self.store.get(&tkey) {
                            return RelVal::List(rows.clone());
                        }
                    }
                }
                let local_key = format!("{mod_name}/{raw}");
                if self.query_defs.contains_key(&local_key) {
                    return self.eval_query_call(f1, &local_key, Vec::new());
                }
                if self.query_defs.contains_key(&raw) {
                    return self.eval_query_call(f1, &raw, Vec::new());
                }
                if let Some(eqs) = self.fn_defs.get(&local_key).or_else(|| self.fn_defs.get(&raw)) {
                    if eqs.len() == 1 && eqs[0].pats.is_empty() {
                        let owner = if self.fn_defs.contains_key(&local_key) {
                            mod_name.to_string()
                        } else {
                            raw.rsplit_once('/').map(|(m, _)| m.to_string()).unwrap_or_else(|| mod_name.to_string())
                        };
                        return self.eval_eq_body(f1, &owner, env, &eqs[0]);
                    }
                    return RelVal::Builtin(
                        if self.fn_defs.contains_key(&local_key) {
                            format!("__userfn:{local_key}")
                        } else {
                            format!("__userfn:{raw}")
                        },
                        Vec::new(),
                    );
                }
                RelVal::Builtin(raw, Vec::new())
            }
            Term::Proj(base, field, _) => {
                let bv = self.eval(f1, mod_name, env, base);
                project_field(&bv, &field.text)
            }
            Term::Record { con, spread, fields, .. } => {
                let mut map: Vec<(String, RelVal)> = Vec::new();
                let mut rcon = con.as_ref().map(con_path_string);
                if let Some(sp_e) = spread {
                    if let RelVal::Record { con: sc, fields: sfs } = self.eval(f1, mod_name, env, sp_e) {
                        if rcon.is_none() {
                            rcon = sc;
                        }
                        map = sfs;
                    }
                }
                for fi in fields {
                    if let RecordFieldInit::Field { path, value, .. } = fi {
                        if let [OpticSeg::Field(fname)] = path.as_slice() {
                            let fv = match value {
                                Some(ve) => self.eval(f1, mod_name, env, ve),
                                None => env
                                    .iter()
                                    .rev()
                                    .find(|(k, _)| k == &fname.text)
                                    .map(|(_, v)| v.clone())
                                    .unwrap_or(RelVal::Unit),
                            };
                            if let Some(slot) = map.iter_mut().find(|(k, _)| k == &fname.text) {
                                slot.1 = fv;
                            } else {
                                map.push((fname.text.clone(), fv));
                            }
                        }
                    }
                }
                RelVal::Record { con: rcon, fields: map }
            }
            Term::Lam(pats, body, _) => RelVal::Closure {
                pats: pats.clone(),
                body: body.clone(),
                env: env.to_vec(),
                mod_name: mod_name.to_string(),
            },
            Term::If { cond, then, els, .. } => {
                match self.eval(f1, mod_name, env, cond) {
                    RelVal::Bool(true) => self.eval(f1, mod_name, env, then),
                    _ => self.eval(f1, mod_name, env, els),
                }
            }
            Term::Case(scrut, alts, _) => {
                let sv = self.eval(f1, mod_name, env, scrut);
                for alt in alts {
                    if let Some(arm) = alt.as_arm() {
                        let mut binds = Vec::new();
                        if match_pat(&arm.pat, &sv, &mut binds) {
                            let mut env1 = env.to_vec();
                            env1.extend(binds);
                            if let Some(g) = &arm.guard {
                                if self.eval(f1, mod_name, &env1, g) != RelVal::Bool(true) {
                                    continue;
                                }
                            }
                            return self.eval(f1, mod_name, &env1, &arm.body);
                        }
                    }
                }
                RelVal::Unit
            }
            Term::Let(decls, body, _) | Term::Letrec(decls, body, _) => {
                let env1 = self.bind_local_decls(f1, mod_name, env, decls);
                self.eval(f1, mod_name, &env1, body)
            }
            Term::Do { stmts, .. } => {
                let rows = self.eval_do_stmts(f1, mod_name, env, stmts);
                RelVal::List(rows)
            }
            Term::QuoteBlock { kind, body, span } => match (kind, body) {
                (QuoteKind::Decls, QuoteBody::Decls(ds)) => RelVal::DeclsAst(ds.clone()),
                (QuoteKind::Instance, QuoteBody::Instance(inst)) => {
                    RelVal::DeclsAst(vec![Decl::Instance((**inst).clone())])
                }
                (QuoteKind::Value, QuoteBody::Value(val)) => RelVal::DeclsAst(vec![Decl::Equation {
                    modifier: None,
                    eq: Arc::new(Equation {
                        attrs: Vec::new(),
                        name: Name::new("__quoted_val", *span),
                        pats: Vec::new(),
                        guard: None,
                        body: (**val).clone(),
                        locals: Vec::new(),
                        span: *span,
                    }),
                }]),
                _ => RelVal::DeclsAst(Vec::new()),
            },
            Term::App(_, _, _) => {
                let (head, args) = flatten_call(term);
                if let Some(hname) = head_var_name(head) {
                    if hname == "__cinch_local_query__" && args.len() == 1 {
                        return self.eval(f1, mod_name, env, args[0]);
                    }
                    let local_q = format!("{mod_name}/{hname}");
                    if self.query_defs.contains_key(&local_q) {
                        let avs: Vec<RelVal> =
                            args.iter().map(|a| self.eval(f1, mod_name, env, a)).collect();
                        return self.eval_query_call(f1, &local_q, avs);
                    }
                    if self.query_defs.contains_key(&hname) {
                        let avs: Vec<RelVal> =
                            args.iter().map(|a| self.eval(f1, mod_name, env, a)).collect();
                        return self.eval_query_call(f1, &hname, avs);
                    }
                }
                let mut cur = self.eval(f1, mod_name, env, head);
                for a in args {
                    let av = self.eval(f1, mod_name, env, a);
                    cur = self.apply_val(f1, mod_name, cur, av);
                }
                cur
            }
            _ => RelVal::Unit,
        }
    }

    fn eval_eq_body(&mut self, fuel: usize, mod_name: &str, env: &[(String, RelVal)], eq: &Equation) -> RelVal {
        let env1 = if eq.locals.is_empty() {
            env.to_vec()
        } else {
            self.bind_local_decls(fuel, mod_name, env, &eq.locals)
        };
        self.eval(fuel, mod_name, &env1, &eq.body)
    }

    fn bind_local_decls(
        &mut self,
        fuel: usize,
        mod_name: &str,
        env: &[(String, RelVal)],
        decls: &[LocalDecl],
    ) -> Vec<(String, RelVal)> {
        let mut env1 = env.to_vec();
        for ld in decls {
            match ld {
                LocalDecl::Eq { name, pats, body, .. } => {
                    let inner_body = match body {
                        Term::App(h, args, _)
                            if head_var_name(h).as_deref() == Some("__cinch_local_query__")
                                && args.len() == 1 =>
                        {
                            &args[0]
                        }
                        other => other,
                    };
                    let val = if pats.is_empty() {
                        self.eval(fuel, mod_name, &env1, inner_body)
                    } else {
                        RelVal::Closure {
                            pats: pats.clone(),
                            body: Box::new(inner_body.clone()),
                            env: env1.clone(),
                            mod_name: mod_name.to_string(),
                        }
                    };
                    env1.push((name.text.clone(), val));
                }
                LocalDecl::Bind { pat, body, .. } | LocalDecl::Lazy { pat, body, .. } => {
                    let v = self.eval(fuel, mod_name, &env1, body);
                    let mut binds = Vec::new();
                    if match_pat(pat, &v, &mut binds) {
                        env1.extend(binds);
                    }
                }
                LocalDecl::Sig { .. } => {}
            }
        }
        env1
    }

    fn eval_do_stmts(
        &mut self,
        fuel: usize,
        mod_name: &str,
        env: &[(String, RelVal)],
        stmts: &[DoStmt],
    ) -> Vec<RelVal> {
        if fuel == 0 || stmts.is_empty() {
            return Vec::new();
        }
        match &stmts[0] {
            DoStmt::Bind { pat, term, .. } => {
                let sv = self.eval(fuel - 1, mod_name, env, term);
                let items = coerce_val_to_rows(sv);
                let mut out = Vec::new();
                for item in items {
                    let mut binds = Vec::new();
                    if match_pat(pat, &item, &mut binds) {
                        let mut env1 = env.to_vec();
                        env1.extend(binds);
                        for r in self.eval_do_stmts(fuel - 1, mod_name, &env1, &stmts[1..]) {
                            out.push(r);
                        }
                    }
                }
                out
            }
            DoStmt::Let { decls, .. } => {
                let env1 = self.bind_local_decls(fuel - 1, mod_name, env, decls);
                self.eval_do_stmts(fuel - 1, mod_name, &env1, &stmts[1..])
            }
            DoStmt::Expr { term, .. } => {
                let v = self.eval(fuel - 1, mod_name, env, term);
                let rows = coerce_val_to_rows(v);
                if stmts.len() == 1 {
                    rows
                } else if rows.is_empty() {
                    Vec::new()
                } else {
                    let mut out = Vec::new();
                    for _ in rows {
                        out.extend(self.eval_do_stmts(fuel - 1, mod_name, env, &stmts[1..]));
                    }
                    out
                }
            }
            _ => Vec::new(),
        }
    }

    /// Cycle-safe demand-driven tabulated evaluation of a compile-time `query` function.
    fn eval_query_call(&mut self, fuel: usize, qkey: &str, args: Vec<RelVal>) -> RelVal {
        let Some(qdef) = self.query_defs.get(qkey).cloned() else {
            return RelVal::List(Vec::new());
        };
        let cell = (qkey.to_string(), args);
        let init_bottom = match qdef.summary {
            QuerySummaryKind::Rel => RelVal::List(Vec::new()),
            _ => RelVal::Option(None),
        };
        if self.query_active.contains(&cell) {
            return self
                .query_memo
                .get(&cell)
                .cloned()
                .unwrap_or(init_bottom);
        }

        let is_outermost = self.query_active.is_empty();
        if !self.query_memo.contains_key(&cell) {
            self.query_memo.insert(cell.clone(), init_bottom);
        }

        if !is_outermost {
            self.query_active.insert(cell.clone());
            let next = self.eval_one_query_step(fuel, &qdef, &cell.1);
            self.query_active.remove(&cell);
            self.merge_query_memo(&qdef.summary, &cell, next);
            return self.query_memo.get(&cell).cloned().unwrap_or(RelVal::Unit);
        }

        // Outermost demand: iterate all demanded cells in `query_memo` to fixed point!
        for _round in 0..128 {
            let keys: Vec<(String, Vec<RelVal>)> = self.query_memo.keys().cloned().collect();
            let mut changed = false;
            for k in keys {
                let Some(qd) = self.query_defs.get(&k.0).cloned() else {
                    continue;
                };
                self.query_active.insert(k.clone());
                let cand = self.eval_one_query_step(fuel, &qd, &k.1);
                self.query_active.remove(&k);
                if self.merge_query_memo(&qd.summary, &k, cand) {
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.query_memo.get(&cell).cloned().unwrap_or(RelVal::Unit)
    }

    fn eval_one_query_step(&mut self, fuel: usize, qdef: &QueryDefInfo, args: &[RelVal]) -> RelVal {
        let mut env = Vec::new();
        for (p, a) in qdef.pats.iter().zip(args.iter()) {
            let mut binds = Vec::new();
            if match_pat(p, a, &mut binds) {
                env.extend(binds);
            } else {
                return match qdef.summary {
                    QuerySummaryKind::Rel => RelVal::List(Vec::new()),
                    _ => RelVal::Option(None),
                };
            }
        }
        if !qdef.locals.is_empty() {
            env = self.bind_local_decls(fuel, &qdef.mod_name, &env, &qdef.locals);
        }
        self.eval(fuel, &qdef.mod_name, &env, &qdef.body)
    }

    fn merge_query_memo(
        &mut self,
        summary: &QuerySummaryKind,
        cell: &(String, Vec<RelVal>),
        cand: RelVal,
    ) -> bool {
        match summary {
            QuerySummaryKind::Rel => {
                let new_rows = coerce_val_to_rows(cand);
                let entry = self
                    .query_memo
                    .entry(cell.clone())
                    .or_insert_with(|| RelVal::List(Vec::new()));
                if let RelVal::List(cur) = entry {
                    let mut grew = false;
                    for r in new_rows {
                        if push_unique_val(cur, r) {
                            grew = true;
                        }
                    }
                    grew
                } else {
                    false
                }
            }
            QuerySummaryKind::Min => {
                let RelVal::Option(Some(nv)) = cand else {
                    return false;
                };
                match self.query_memo.get(cell) {
                    Some(RelVal::Option(Some(ov)))
                        if cmp_rel_val(&nv, ov) != std::cmp::Ordering::Less =>
                    {
                        false
                    }
                    _ => {
                        self.query_memo
                            .insert(cell.clone(), RelVal::Option(Some(nv)));
                        true
                    }
                }
            }
            QuerySummaryKind::Max => {
                let RelVal::Option(Some(nv)) = cand else {
                    return false;
                };
                match self.query_memo.get(cell) {
                    Some(RelVal::Option(Some(ov)))
                        if cmp_rel_val(&nv, ov) != std::cmp::Ordering::Greater =>
                    {
                        false
                    }
                    _ => {
                        self.query_memo
                            .insert(cell.clone(), RelVal::Option(Some(nv)));
                        true
                    }
                }
            }
            QuerySummaryKind::Fold | QuerySummaryKind::FoldWiden(_, _) => {
                let RelVal::Option(Some(nv)) = cand else {
                    return false;
                };
                match self.query_memo.get(cell) {
                    Some(RelVal::Option(Some(ov))) if *ov == nv => false,
                    _ => {
                        self.query_memo
                            .insert(cell.clone(), RelVal::Option(Some(nv)));
                        true
                    }
                }
            }
        }
    }

    fn apply_val(&mut self, fuel: usize, mod_name: &str, func: RelVal, arg: RelVal) -> RelVal {
        if fuel == 0 {
            return RelVal::Unit;
        }
        match func {
            RelVal::FieldGetter(col) => project_field(&arg, &col),
            RelVal::Con(cname, mut args) => {
                if last_seg(&cname) == "Some" && args.is_empty() {
                    return RelVal::Option(Some(Box::new(arg)));
                }
                if last_seg(&cname) == "ModulePath" && args.is_empty() {
                    if let RelVal::Str(s) = arg {
                        return RelVal::ModPath(s);
                    }
                }
                if last_seg(&cname) == "Span" && args.len() == 1 {
                    if let (RelVal::Int(l), RelVal::Int(c)) = (&args[0], &arg) {
                        return RelVal::SpanVal((*l).max(0) as u64, (*c).max(0) as u64);
                    }
                }
                args.push(arg);
                RelVal::Con(cname, args)
            }
            RelVal::Closure {
                pats,
                body,
                mut env,
                mod_name: cmod,
            } => {
                if pats.is_empty() {
                    return self.eval(fuel - 1, &cmod, &env, &body);
                }
                let mut binds = Vec::new();
                if !match_pat(&pats[0], &arg, &mut binds) {
                    return RelVal::Unit;
                }
                env.extend(binds);
                if pats.len() == 1 {
                    self.eval(fuel - 1, &cmod, &env, &body)
                } else {
                    RelVal::Closure {
                        pats: pats[1..].to_vec(),
                        body,
                        env,
                        mod_name: cmod,
                    }
                }
            }
            RelVal::Builtin(name, mut args) => {
                args.push(arg);
                self.eval_builtin(fuel - 1, mod_name, &name, args)
            }
            _ => RelVal::Unit,
        }
    }

    fn eval_builtin(
        &mut self,
        fuel: usize,
        mod_name: &str,
        name: &str,
        args: Vec<RelVal>,
    ) -> RelVal {
        if let Some(ufn_key) = name.strip_prefix("__userfn:") {
            if let Some(eqs) = self.fn_defs.get(ufn_key).cloned() {
                let arity = eqs.first().map(|e| e.pats.len()).unwrap_or(0);
                if args.len() < arity {
                    return RelVal::Builtin(name.to_string(), args);
                }
                let owner = ufn_key
                    .rsplit_once('/')
                    .map(|(m, _)| m)
                    .unwrap_or(mod_name);
                for eq in &eqs {
                    let mut binds = Vec::new();
                    let mut ok = true;
                    for (p, a) in eq.pats.iter().zip(args.iter()) {
                        if !match_pat(p, a, &mut binds) {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        if let Some(g) = &eq.guard {
                            if self.eval(fuel, owner, &binds, g) != RelVal::Bool(true) {
                                continue;
                            }
                        }
                        let mut res = self.eval_eq_body(fuel, owner, &binds, eq);
                        for extra in &args[arity..] {
                            res = self.apply_val(fuel, mod_name, res, extra.clone());
                        }
                        return res;
                    }
                }
                return RelVal::Unit;
            }
        }

        let short = last_seg(name);
        match (short, args.as_slice()) {
            ("pure" | "singleton", [v]) => RelVal::List(vec![v.clone()]),
            ("empty", _) => RelVal::List(Vec::new()),
            ("guard", [RelVal::Bool(true)]) => RelVal::List(vec![RelVal::Unit]),
            ("guard", [RelVal::Bool(false)]) => RelVal::List(Vec::new()),
            ("into-query" | "each" | "from-list" | "to-list", [src]) => {
                RelVal::List(coerce_val_to_rows(src.clone()))
            }
            ("to-set", [src]) => {
                let mut dedup = Vec::new();
                for r in coerce_val_to_rows(src.clone()) {
                    push_unique_val(&mut dedup, r);
                }
                RelVal::List(dedup)
            }
            ("<>" | "union", [a, b]) => {
                if let (RelVal::Str(s1), RelVal::Str(s2)) = (a, b) {
                    return RelVal::Str(format!("{s1}{s2}"));
                }
                let mut out = coerce_val_to_rows(a.clone());
                out.extend(coerce_val_to_rows(b.clone()));
                RelVal::List(out)
            }
            ("by", [proj, want, src]) => {
                let rows = coerce_val_to_rows(src.clone());
                let mut out = Vec::new();
                for r in rows {
                    let pv = self.apply_val(fuel, mod_name, proj.clone(), r.clone());
                    if &pv == want {
                        out.push(r);
                    }
                }
                RelVal::List(out)
            }
            ("any?", [src]) => RelVal::Bool(!coerce_val_to_rows(src.clone()).is_empty()),
            ("none?", [src]) => RelVal::Bool(coerce_val_to_rows(src.clone()).is_empty()),
            ("count", [src]) => {
                let mut distinct = Vec::new();
                for row in coerce_val_to_rows(src.clone()) {
                    push_unique_val(&mut distinct, row);
                }
                RelVal::Int(distinct.len() as i128)
            }
            ("length" | "length-nat", [src]) => {
                RelVal::Int(coerce_val_to_rows(src.clone()).len() as i128)
            }
            ("one", [src]) => {
                let rows = coerce_val_to_rows(src.clone());
                RelVal::Option(rows.into_iter().next().map(Box::new))
            }
            ("min", [src]) => {
                let rows = coerce_val_to_rows(src.clone());
                let best = rows
                    .into_iter()
                    .min_by(|a, b| cmp_rel_val(a, b));
                RelVal::Option(best.map(Box::new))
            }
            ("max", [src]) => {
                let rows = coerce_val_to_rows(src.clone());
                let best = rows
                    .into_iter()
                    .max_by(|a, b| cmp_rel_val(a, b));
                RelVal::Option(best.map(Box::new))
            }
            ("group-by", [kfn, src]) => {
                let rows = coerce_val_to_rows(src.clone());
                let mut groups: Vec<(RelVal, Vec<RelVal>)> = Vec::new();
                for r in rows {
                    let kv = self.apply_val(fuel, mod_name, kfn.clone(), r.clone());
                    if let Some((_, bucket)) = groups.iter_mut().find(|(gk, _)| gk == &kv) {
                        bucket.push(r);
                    } else {
                        groups.push((kv, vec![r]));
                    }
                }
                groups.sort_by(|(a, _), (b, _)| cmp_rel_val(a, b));
                RelVal::List(
                    groups
                        .into_iter()
                        .map(|(k, vs)| RelVal::Tuple(vec![k, RelVal::List(vs)]))
                        .collect(),
                )
            }
            ("sort-by", [kfn, src]) => {
                let rows = coerce_val_to_rows(src.clone());
                let mut keyed: Vec<(RelVal, RelVal)> = rows
                    .into_iter()
                    .map(|r| {
                        let kv = self.apply_val(fuel, mod_name, kfn.clone(), r.clone());
                        (kv, r)
                    })
                    .collect();
                keyed.sort_by(|(ka, _), (kb, _)| cmp_rel_val(ka, kb));
                RelVal::List(keyed.into_iter().map(|(_, r)| r).collect())
            }
            ("not", [RelVal::Bool(b)]) => RelVal::Bool(!b),
            ("==", [a, b]) => RelVal::Bool(a == b),
            ("/=", [a, b]) => RelVal::Bool(a != b),
            ("<", [a, b]) => RelVal::Bool(cmp_rel_val(a, b) == std::cmp::Ordering::Less),
            ("<=", [a, b]) => RelVal::Bool(cmp_rel_val(a, b) != std::cmp::Ordering::Greater),
            (">", [a, b]) => RelVal::Bool(cmp_rel_val(a, b) == std::cmp::Ordering::Greater),
            (">=", [a, b]) => RelVal::Bool(cmp_rel_val(a, b) != std::cmp::Ordering::Less),
            ("+", [RelVal::Int(a), RelVal::Int(b)]) => RelVal::Int(a + b),
            ("-", [RelVal::Int(a), RelVal::Int(b)]) => RelVal::Int(a - b),
            ("*", [RelVal::Int(a), RelVal::Int(b)]) => RelVal::Int(a * b),
            (":", [x, RelVal::List(xs)]) => {
                let mut v = Vec::with_capacity(xs.len() + 1);
                v.push(x.clone());
                v.extend(xs.iter().cloned());
                RelVal::List(v)
            }
            ("fst", [RelVal::Tuple(xs)]) if xs.len() >= 2 => xs[0].clone(),
            ("snd", [RelVal::Tuple(xs)]) if xs.len() >= 2 => xs[1].clone(),
            ("map", [f, RelVal::List(xs)]) => {
                let mapped = xs
                    .iter()
                    .map(|x| self.apply_val(fuel, mod_name, f.clone(), x.clone()))
                    .collect();
                RelVal::List(mapped)
            }
            ("filter", [f, RelVal::List(xs)]) => {
                let mut out = Vec::new();
                for x in xs {
                    if self.apply_val(fuel, mod_name, f.clone(), x.clone()) == RelVal::Bool(true) {
                        out.push(x.clone());
                    }
                }
                RelVal::List(out)
            }
            ("elem", [needle, RelVal::List(xs)]) => RelVal::Bool(xs.iter().any(|x| x == needle)),
            ("reverse", [RelVal::List(xs)]) => {
                let mut r = xs.clone();
                r.reverse();
                RelVal::List(r)
            }
            _ => RelVal::Builtin(name.to_string(), args),
        }
    }
}

fn coerce_val_to_rows(v: RelVal) -> Vec<RelVal> {
    match v {
        RelVal::List(xs) => xs,
        RelVal::Option(Some(x)) => vec![*x],
        RelVal::Option(None) => Vec::new(),
        _ => Vec::new(),
    }
}

fn project_field(v: &RelVal, field: &str) -> RelVal {
    if let RelVal::Record { fields, .. } = v {
        if let Some((_, fv)) = fields.iter().find(|(k, _)| k == field) {
            return fv.clone();
        }
    }
    RelVal::Unit
}

fn match_pat(pat: &Pat, val: &RelVal, binds: &mut Vec<(String, RelVal)>) -> bool {
    match pat {
        Pat::Wild(_) => true,
        Pat::Unit(_) => matches!(val, RelVal::Unit),
        Pat::Var(n, _) => {
            if n.text != "_" {
                binds.push((n.text.clone(), val.clone()));
            }
            true
        }
        Pat::As(n, inner, _) => {
            binds.push((n.text.clone(), val.clone()));
            match_pat(inner, val, binds)
        }
        Pat::Int(d, _) => d
            .replace('_', "")
            .parse::<i128>()
            .is_ok_and(|n| val == &RelVal::Int(n)),
        Pat::Str(s, _) => matches!(val, RelVal::Str(vs) if vs == s),
        Pat::Sym(s, _) => matches!(val, RelVal::Sym(vs) if vs == s),
        Pat::Tuple(ps, _) => match val {
            RelVal::Tuple(vs) if ps.len() == vs.len() => ps
                .iter()
                .zip(vs.iter())
                .all(|(p, v)| match_pat(p, v, binds)),
            _ => false,
        },
        Pat::List(ps, _) => match val {
            RelVal::List(vs) if ps.len() == vs.len() => ps
                .iter()
                .zip(vs.iter())
                .all(|(p, v)| match_pat(p, v, binds)),
            _ => false,
        },
        Pat::Cons(hp, tp, _) => match val {
            RelVal::List(vs) if !vs.is_empty() => {
                match_pat(hp, &vs[0], binds)
                    && match_pat(tp, &RelVal::List(vs[1..].to_vec()), binds)
            }
            _ => false,
        },
        Pat::Con(cp, ps, _) => {
            let cp_str = con_path_string(cp);
            let cname = last_seg(&cp_str);
            match (cname, val) {
                ("True", RelVal::Bool(true)) | ("False", RelVal::Bool(false)) => ps.is_empty(),
                ("None", RelVal::Option(None)) => ps.is_empty(),
                ("Some", RelVal::Option(Some(inner))) if ps.len() == 1 => {
                    match_pat(&ps[0], inner, binds)
                }
                ("Nil", RelVal::List(vs)) => ps.is_empty() && vs.is_empty(),
                (_, RelVal::Con(vc, vargs)) => {
                    last_seg(vc) == cname
                        && ps.len() == vargs.len()
                        && ps
                            .iter()
                            .zip(vargs.iter())
                            .all(|(p, v)| match_pat(p, v, binds))
                }
                _ => false,
            }
        }
        Pat::Record { fields, .. } => match val {
            RelVal::Record { fields: vfs, .. } => fields.iter().all(|pf| match pf {
                PatRecordField::Field(fnm, sub_opt) => {
                    let Some((_, fv)) = vfs.iter().find(|(k, _)| k == &fnm.text) else {
                        return false;
                    };
                    match sub_opt {
                        Some(sp) => match_pat(sp, fv, binds),
                        None => {
                            binds.push((fnm.text.clone(), fv.clone()));
                            true
                        }
                    }
                }
                PatRecordField::Splice(_, _) => false,
            }),
            _ => false,
        },
        Pat::Splice(_, _) => false,
    }
}

// ---------------------------------------------------------------------------
// 5. Reflection Table Population & JSON Table Loading
// ---------------------------------------------------------------------------

fn populate_meta_reflection(modules: &[Module], store: &mut BTreeMap<String, Vec<RelVal>>) {
    for ex in META_TABLES_EXPORTS {
        store.entry(canon_meta_table(ex)).or_default();
    }
    for m in modules {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let mname = &m.name.text;
        let mrow = RelVal::Record {
            con: Some("MetaModules".into()),
            fields: vec![
                ("path".into(), RelVal::ModPath(mname.clone())),
                (
                    "span".into(),
                    RelVal::SpanVal(m.span.line() as u64, m.span.col() as u64),
                ),
            ],
        };
        push_unique_val(store.entry(canon_meta_table("modules")).or_default(), mrow);
        populate_decl_reflection(mname, &m.decls, store);
    }
}

fn populate_decl_reflection(
    mname: &str,
    decls: &[Decl],
    store: &mut BTreeMap<String, Vec<RelVal>>,
) {
    for d in decls {
        match d {
            Decl::Attributed { inner, .. } => {
                populate_decl_reflection(mname, std::slice::from_ref(inner), store);
            }
            Decl::Data(dd) => {
                let sym = format!("{mname}/{}", dd.name.text);
                let kind = match &dd.body {
                    DataBody::Record { .. } => "record",
                    DataBody::Ctors(_) => "data",
                };
                let trow = RelVal::Record {
                    con: Some("MetaTypes".into()),
                    fields: vec![
                        ("symbol".into(), RelVal::Sym(sym.clone())),
                        ("module".into(), RelVal::ModPath(mname.to_string())),
                        ("name".into(), RelVal::Str(dd.name.text.clone())),
                        ("kind".into(), RelVal::Str(kind.into())),
                        (
                            "arity".into(),
                            RelVal::Nat(dd.params.len() as u128),
                        ),
                        (
                            "span".into(),
                            RelVal::SpanVal(dd.span.line() as u64, dd.span.col() as u64),
                        ),
                    ],
                };
                push_unique_val(store.entry(canon_meta_table("types")).or_default(), trow);
                match &dd.body {
                    DataBody::Record { fields, .. } => {
                        for (idx, fd) in fields.iter().enumerate() {
                            if let Some(fi) = fd.as_field() {
                                let frow = RelVal::Record {
                                    con: Some("MetaFields".into()),
                                    fields: vec![
                                        ("parent".into(), RelVal::Sym(sym.clone())),
                                        ("name".into(), RelVal::Str(fi.name.text.clone())),
                                        ("index".into(), RelVal::Nat(idx as u128)),
                                        (
                                            "span".into(),
                                            RelVal::SpanVal(
                                                fi.span.line() as u64,
                                                fi.span.col() as u64,
                                            ),
                                        ),
                                    ],
                                };
                                push_unique_val(
                                    store.entry(canon_meta_table("fields")).or_default(),
                                    frow,
                                );
                            }
                        }
                    }
                    DataBody::Ctors(ctors) => {
                        for (idx, c) in ctors.iter().enumerate() {
                            let crow = RelVal::Record {
                                con: Some("MetaCtors".into()),
                                fields: vec![
                                    ("parent".into(), RelVal::Sym(sym.clone())),
                                    (
                                        "symbol".into(),
                                        RelVal::Sym(format!("{mname}/{}", c.name.text)),
                                    ),
                                    ("name".into(), RelVal::Str(c.name.text.clone())),
                                    ("index".into(), RelVal::Nat(idx as u128)),
                                    (
                                        "span".into(),
                                        RelVal::SpanVal(
                                            c.span.line() as u64,
                                            c.span.col() as u64,
                                        ),
                                    ),
                                ],
                            };
                            push_unique_val(
                                store.entry(canon_meta_table("ctors")).or_default(),
                                crow,
                            );
                        }
                    }
                }
            }
            Decl::Equation { eq, .. } => {
                let sym = format!("{mname}/{}", eq.name.text);
                let frow = RelVal::Record {
                    con: Some("MetaFunctions".into()),
                    fields: vec![
                        ("symbol".into(), RelVal::Sym(sym)),
                        ("module".into(), RelVal::ModPath(mname.to_string())),
                        ("name".into(), RelVal::Str(eq.name.text.clone())),
                        (
                            "span".into(),
                            RelVal::SpanVal(eq.span.line() as u64, eq.span.col() as u64),
                        ),
                    ],
                };
                push_unique_val(
                    store.entry(canon_meta_table("functions")).or_default(),
                    frow,
                );
            }
            _ => {}
        }
    }
}

fn json_to_rel_val(j: &serde_json::Value) -> RelVal {
    match j {
        serde_json::Value::Null => RelVal::Option(None),
        serde_json::Value::Bool(b) => RelVal::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                RelVal::Int(i as i128)
            } else if let Some(u) = n.as_u64() {
                RelVal::Int(u as i128)
            } else {
                RelVal::Int(0)
            }
        }
        serde_json::Value::String(s) => RelVal::Str(s.clone()),
        serde_json::Value::Array(arr) => RelVal::List(arr.iter().map(json_to_rel_val).collect()),
        serde_json::Value::Object(obj) => RelVal::Record {
            con: None,
            fields: obj
                .iter()
                .map(|(k, v)| (k.clone(), json_to_rel_val(v)))
                .collect(),
        },
    }
}

fn load_json_table_rows(
    scx: &StagingCx,
    mod_name: &str,
    rel_path: &str,
    sp: Span,
) -> Result<Vec<RelVal>> {
    let mut candidates = Vec::new();
    if let Some(src_file) = scx.files.get(mod_name) {
        if let Some(parent) = Path::new(src_file).parent() {
            candidates.push(parent.join(rel_path));
        }
    }
    candidates.push(scx.workdir.join(rel_path));
    candidates.push(Path::new(rel_path).to_path_buf());

    for cand in &candidates {
        if let Ok(bytes) = std::fs::read(cand) {
            let parsed: serde_json::Value = serde_json::from_slice(&bytes).map_err(|e| {
                Error::at(
                    sp,
                    format!("table/from-json `{rel_path}`: invalid JSON: {e}"),
                )
            })?;
            let serde_json::Value::Array(items) = parsed else {
                return Err(Error::at(
                    sp,
                    format!("table/from-json `{rel_path}`: top-level JSON value must be an array"),
                ));
            };
            return Ok(items.iter().map(json_to_rel_val).collect());
        }
    }
    Err(Error::at(
        sp,
        format!("table/from-json: cannot read `{rel_path}`"),
    ))
}

// ---------------------------------------------------------------------------
// 6. Comprehension Optimizer (`RelPlan`) & Runtime `query` Lowering
// ---------------------------------------------------------------------------

fn extract_field_getter(term: &Term) -> Option<String> {
    match term {
        Term::Optic(segs, _) => match segs.as_slice() {
            [OpticSeg::Field(n)] => Some(n.text.clone()),
            _ => None,
        },
        Term::Lam(pats, body, _) if pats.len() == 1 => {
            if let (Pat::Var(v, _), Term::Proj(base, field, _)) = (&pats[0], body.as_ref()) {
                if let Term::Var(vp) = base.as_ref() {
                    if vp.quals.is_empty() && vp.name.text == v.text {
                        return Some(field.text.clone());
                    }
                }
            }
            None
        }
        _ => None,
    }
}

/// Match `by (.col) want src` or `src |> by (.col) want`.
fn match_by_call(term: &Term) -> Option<(Span, String, Term, Term)> {
    let (head, args) = flatten_call(term);
    if is_named_call("by", head) && args.len() == 3 {
        let col = extract_field_getter(args[0])?;
        return Some((term.span(), col, args[1].clone(), args[2].clone()));
    }
    None
}

fn match_guard_stmt(stmt: &DoStmt) -> Option<(Span, Term)> {
    let DoStmt::Expr { term, span } = stmt else {
        return None;
    };
    let (head, args) = flatten_call(term);
    if is_named_call("guard", head) && args.len() == 1 {
        Some((*span, args[0].clone()))
    } else {
        None
    }
}

fn match_pure_stmt(stmt: &DoStmt) -> Option<(Span, Term)> {
    let DoStmt::Expr { term, span } = stmt else {
        return None;
    };
    let (head, args) = flatten_call(term);
    if (is_named_call("pure", head) || is_named_call("singleton", head)) && args.len() == 1 {
        Some((*span, args[0].clone()))
    } else {
        None
    }
}

/// Split `a && b` (which `parser::resolve_chain` desugared into `if a then b else False`)
/// into flat conjuncts.
#[crate::grows_stack]
fn split_conjuncts(cond: &Term, out: &mut Vec<Term>) {
    if let Term::If {
        cond: c,
        then: t,
        els: e,
        ..
    } = cond
    {
        if matches!(e.as_ref(), Term::Con(cp) if last_seg(&con_path_string(cp)) == "False") {
            split_conjuncts(c, out);
            split_conjuncts(t, out);
            return;
        }
    }
    let (head, args) = flatten_call(cond);
    if is_named_call("&&", head) && args.len() == 2 {
        split_conjuncts(args[0], out);
        split_conjuncts(args[1], out);
        return;
    }
    out.push(cond.clone());
}

fn flatten_do_guards(stmts: &[DoStmt]) -> Vec<DoStmt> {
    let mut out = Vec::with_capacity(stmts.len());
    for s in stmts {
        if let Some((sp, cond)) = match_guard_stmt(s) {
            let mut parts = Vec::new();
            split_conjuncts(&cond, &mut parts);
            for p in parts {
                out.push(DoStmt::Expr {
                    term: mk_app(q_helper("guard", sp), vec![p], sp),
                    span: sp,
                });
            }
        } else {
            out.push(s.clone());
        }
    }
    out
}

#[crate::grows_stack]
fn collect_free_vars(term: &Term, out: &mut Vec<String>) {
    match term {
        Term::Var(vp) => out.push(var_path_string(vp)),
        Term::Proj(b, _, _)
        | Term::Neg(b, _)
        | Term::Ann(b, _, _)
        | Term::TypeApp(b, _, _)
        | Term::CpsWrap(b, _) => collect_free_vars(b, out),
        Term::App(f, args, _) => {
            collect_free_vars(f, out);
            for a in args {
                collect_free_vars(a, out);
            }
        }
        Term::If { cond, then, els, .. } => {
            collect_free_vars(cond, out);
            collect_free_vars(then, out);
            collect_free_vars(els, out);
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => {
            for x in xs {
                collect_free_vars(x, out);
            }
        }
        Term::Record { spread, fields, .. } => {
            if let Some(sp) = spread {
                collect_free_vars(sp, out);
            }
            for fi in fields {
                if let RecordFieldInit::Field { path, value, .. } = fi {
                    match value {
                        Some(v) => collect_free_vars(v, out),
                        None => {
                            if let [OpticSeg::Field(n)] = path.as_slice() {
                                out.push(n.text.clone());
                            }
                        }
                    }
                }
            }
        }
        Term::Lam(pats, body, _) => {
            let mut bound = HashSet::new();
            for p in pats {
                collect_pat_vars(p, &mut bound);
            }
            let mut inner = Vec::new();
            collect_free_vars(body, &mut inner);
            for v in inner {
                if !bound.contains(&v) {
                    out.push(v);
                }
            }
        }
        Term::Let(ds, body, _) | Term::Letrec(ds, body, _) => {
            let mut bound = HashSet::new();
            for ld in ds {
                match ld {
                    LocalDecl::Eq { name, body: lb, .. } => {
                        bound.insert(name.text.clone());
                        collect_free_vars(lb, out);
                    }
                    LocalDecl::Bind { pat, body: lb, .. }
                    | LocalDecl::Lazy { pat, body: lb, .. } => {
                        collect_pat_vars(pat, &mut bound);
                        collect_free_vars(lb, out);
                    }
                    LocalDecl::Sig { .. } => {}
                }
            }
            let mut inner = Vec::new();
            collect_free_vars(body, &mut inner);
            for v in inner {
                if !bound.contains(&v) {
                    out.push(v);
                }
            }
        }
        Term::Case(scrut, alts, _) => {
            collect_free_vars(scrut, out);
            for alt in alts {
                if let Some(arm) = alt.as_arm() {
                    let mut bound = HashSet::new();
                    collect_pat_vars(&arm.pat, &mut bound);
                    let mut inner = Vec::new();
                    if let Some(g) = &arm.guard {
                        collect_free_vars(g, &mut inner);
                    }
                    collect_free_vars(&arm.body, &mut inner);
                    for v in inner {
                        if !bound.contains(&v) {
                            out.push(v);
                        }
                    }
                }
            }
        }
        Term::Do { stmts, .. } => collect_free_vars_do(stmts, out),
        _ => {}
    }
}

fn collect_free_vars_do(stmts: &[DoStmt], out: &mut Vec<String>) {
    let Some((first, rest)) = stmts.split_first() else {
        return;
    };
    match first {
        DoStmt::Bind { pat, term, .. } | DoStmt::Using { pat, term, .. } => {
            collect_free_vars(term, out);
            let mut bound = HashSet::new();
            collect_pat_vars(pat, &mut bound);
            let mut inner = Vec::new();
            collect_free_vars_do(rest, &mut inner);
            for v in inner {
                if !bound.contains(&v) {
                    out.push(v);
                }
            }
        }
        DoStmt::Expr { term, .. } => {
            collect_free_vars(term, out);
            collect_free_vars_do(rest, out);
        }
        DoStmt::Let { decls, .. } => {
            let mut bound = HashSet::new();
            for ld in decls {
                match ld {
                    LocalDecl::Eq { name, body, .. } => {
                        bound.insert(name.text.clone());
                        collect_free_vars(body, out);
                    }
                    LocalDecl::Bind { pat, body, .. } | LocalDecl::Lazy { pat, body, .. } => {
                        collect_pat_vars(pat, &mut bound);
                        collect_free_vars(body, out);
                    }
                    LocalDecl::Sig { .. } => {}
                }
            }
            let mut inner = Vec::new();
            collect_free_vars_do(rest, &mut inner);
            for v in inner {
                if !bound.contains(&v) {
                    out.push(v);
                }
            }
        }
        DoStmt::Splice { body, .. } => {
            collect_free_vars(body, out);
            collect_free_vars_do(rest, out);
        }
    }
}

fn collect_pat_vars(pat: &Pat, out: &mut HashSet<String>) {
    match pat {
        Pat::Var(n, _) => {
            if n.text != "_" {
                out.insert(n.text.clone());
            }
        }
        Pat::As(n, inner, _) => {
            out.insert(n.text.clone());
            collect_pat_vars(inner, out);
        }
        Pat::Tuple(ps, _) | Pat::List(ps, _) | Pat::Con(_, ps, _) => {
            for p in ps {
                collect_pat_vars(p, out);
            }
        }
        Pat::Cons(h, t, _) => {
            collect_pat_vars(h, out);
            collect_pat_vars(t, out);
        }
        Pat::Record { fields, .. } => {
            for pf in fields {
                if let PatRecordField::Field(fnm, sub) = pf {
                    match sub {
                        Some(sp) => collect_pat_vars(sp, out),
                        None => {
                            out.insert(fnm.text.clone());
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

fn is_local_var_cand(s: &str) -> bool {
    !s.contains('/') && !s.contains('.')
}

fn expr_only_uses(earlier: &HashSet<String>, term: &Term, forbidden: &str) -> bool {
    let mut fvs = Vec::new();
    collect_free_vars(term, &mut fvs);
    !fvs.iter().any(|v| v == forbidden)
        && fvs
            .iter()
            .all(|v| earlier.contains(v) || !is_local_var_cand(v))
}

fn match_eq_call(term: &Term) -> Option<(&Term, &Term)> {
    let (head, args) = flatten_call(term);
    if is_named_call("==", head) && args.len() == 2 {
        Some((args[0], args[1]))
    } else {
        None
    }
}

fn match_equi_for_binder(
    binder: &str,
    earlier: &HashSet<String>,
    stmt: &DoStmt,
) -> Option<(String, Term)> {
    let (_, cond) = match_guard_stmt(stmt)?;
    let (lhs, rhs) = match_eq_call(&cond)?;
    if let Term::Proj(base, col, _) = lhs {
        if let Term::Var(vp) = base.as_ref() {
            if vp.quals.is_empty() && vp.name.text == binder && expr_only_uses(earlier, rhs, binder)
            {
                return Some((col.text.clone(), rhs.clone()));
            }
        }
    }
    if let Term::Proj(base, col, _) = rhs {
        if let Term::Var(vp) = base.as_ref() {
            if vp.quals.is_empty() && vp.name.text == binder && expr_only_uses(earlier, lhs, binder)
            {
                return Some((col.text.clone(), lhs.clone()));
            }
        }
    }
    None
}

/// 3-way cyclic Leapfrog WCOJ triangle recognition:
/// `[b1 <- r1, b2 <- r2, b3 <- r3, ...guards..., pure out]`
fn try_wcoj_triangle(sp: Span, stmts: &[DoStmt]) -> Option<Term> {
    if stmts.len() < 4 {
        return None;
    }
    let (
        DoStmt::Bind { pat: Pat::Var(n1, _), term: raw1, fallible: false, .. },
        DoStmt::Bind { pat: Pat::Var(n2, _), term: raw2, fallible: false, .. },
        DoStmt::Bind { pat: Pat::Var(n3, _), term: raw3, fallible: false, .. },
    ) = (&stmts[0], &stmts[1], &stmts[2])
    else {
        return None;
    };
    let (b1, b2, b3) = (n1.text.as_str(), n2.text.as_str(), n3.text.as_str());
    if b1 == b2 || b2 == b3 || b1 == b3 {
        return None;
    }
    let (_, out_expr) = match_pure_stmt(stmts.last()?)?;
    let guard_slice = &stmts[3..stmts.len() - 1];

    let unwrap_by_eq = |binder: &str, src: &Term| -> (Term, Vec<((String, String), (String, String))>) {
        if let Some((_, col, Term::Proj(ob, ocol, _), base_src)) = match_by_call(src) {
            if let Term::Var(ovp) = ob.as_ref() {
                if ovp.quals.is_empty() {
                    return (
                        base_src,
                        vec![(
                            (binder.to_string(), col),
                            (ovp.name.text.clone(), ocol.text),
                        )],
                    );
                }
            }
        }
        (src.clone(), Vec::new())
    };

    let (r1, pre1) = unwrap_by_eq(b1, raw1);
    let (r2, pre2) = unwrap_by_eq(b2, raw2);
    let (r3, pre3) = unwrap_by_eq(b3, raw3);
    let mut eqs = Vec::new();
    eqs.extend(pre1);
    eqs.extend(pre2);
    eqs.extend(pre3);
    let pre_len = eqs.len();
    if pre_len + guard_slice.len() != 3 {
        return None;
    }
    for gs in guard_slice {
        let (_, cond) = match_guard_stmt(gs)?;
        let (lhs, rhs) = match_eq_call(&cond)?;
        if let (Term::Proj(lb, lc, _), Term::Proj(rb, rc, _)) = (lhs, rhs) {
            if let (Term::Var(lvp), Term::Var(rvp)) = (lb.as_ref(), rb.as_ref()) {
                if lvp.quals.is_empty() && rvp.quals.is_empty() {
                    eqs.push((
                        (lvp.name.text.clone(), lc.text.clone()),
                        (rvp.name.text.clone(), rc.text.clone()),
                    ));
                }
            }
        }
    }
    if eqs.len() != 3 {
        return None;
    }

    let find_pair = |x: &str, y: &str| -> Option<(String, String)> {
        for ((a, ca), (b, cb)) in &eqs {
            if a == x && b == y {
                return Some((ca.clone(), cb.clone()));
            }
            if a == y && b == x {
                return Some((cb.clone(), ca.clone()));
            }
        }
        None
    };

    let (d1, s2) = find_pair(b1, b2)?;
    let (d2, d3) = find_pair(b2, b3)?;
    let (s1, s3) = find_pair(b1, b3)?;
    if s1 == d1 || s2 == d2 || s3 == d3 {
        return None;
    }

    let mapping = [
        (b1, s1.as_str(), "__wcoj_a"),
        (b1, d1.as_str(), "__wcoj_b"),
        (b2, s2.as_str(), "__wcoj_b"),
        (b2, d2.as_str(), "__wcoj_c"),
        (b3, s3.as_str(), "__wcoj_a"),
        (b3, d3.as_str(), "__wcoj_c"),
    ];
    let binders = [b1, b2, b3];
    let clean_out = rewrite_triangle_out(&mapping, &binders, &out_expr)?;

    let to_list = |e: Term| mk_app(q_helper("to-list", sp), vec![e], sp);
    let lam = Term::Lam(
        vec![
            Pat::Var(Name::new("__wcoj_a", sp), sp),
            Pat::Var(Name::new("__wcoj_b", sp), sp),
            Pat::Var(Name::new("__wcoj_c", sp), sp),
        ],
        Box::new(clean_out),
        sp,
    );
    Some(mk_app(
        q_helper("solve-wcoj-triangles", sp),
        vec![
            mk_field_optic(&s1, sp),
            mk_field_optic(&d1, sp),
            to_list(r1),
            mk_field_optic(&s2, sp),
            mk_field_optic(&d2, sp),
            to_list(r2),
            mk_field_optic(&s3, sp),
            mk_field_optic(&d3, sp),
            to_list(r3),
            lam,
        ],
        sp,
    ))
}

#[crate::grows_stack]
fn rewrite_triangle_out(
    mapping: &[(&str, &str, &str)],
    binders: &[&str],
    term: &Term,
) -> Option<Term> {
    match term {
        Term::Proj(base, col, sp) => {
            if let Term::Var(vp) = base.as_ref() {
                if vp.quals.is_empty() {
                    if let Some((_, _, rep)) = mapping
                        .iter()
                        .find(|(mb, mc, _)| *mb == vp.name.text && *mc == col.text)
                    {
                        return Some(mk_var(None, rep, *sp));
                    }
                    if binders.contains(&vp.name.text.as_str()) {
                        return None;
                    }
                }
            }
            Some(Term::Proj(
                Box::new(rewrite_triangle_out(mapping, binders, base)?),
                col.clone(),
                *sp,
            ))
        }
        Term::Var(vp) => {
            if vp.quals.is_empty() && binders.contains(&vp.name.text.as_str()) {
                None
            } else {
                Some(term.clone())
            }
        }
        Term::App(f, args, sp) => {
            let f1 = rewrite_triangle_out(mapping, binders, f)?;
            let mut args1 = Vec::with_capacity(args.len());
            for a in args {
                args1.push(rewrite_triangle_out(mapping, binders, a)?);
            }
            Some(Term::App(Box::new(f1), args1, *sp))
        }
        Term::Tuple(xs, sp) => {
            let mut xs1 = Vec::with_capacity(xs.len());
            for x in xs {
                xs1.push(rewrite_triangle_out(mapping, binders, x)?);
            }
            Some(Term::Tuple(xs1, *sp))
        }
        Term::List(xs, sp) => {
            let mut xs1 = Vec::with_capacity(xs.len());
            for x in xs {
                xs1.push(rewrite_triangle_out(mapping, binders, x)?);
            }
            Some(Term::List(xs1, *sp))
        }
        Term::Record { con, spread, fields, span } => {
            let spread1 = match spread {
                Some(s) => Some(Box::new(rewrite_triangle_out(mapping, binders, s)?)),
                None => None,
            };
            let mut fields1 = Vec::with_capacity(fields.len());
            for fi in fields {
                match fi {
                    RecordFieldInit::Field { path, value: Some(v), span: fsp } => {
                        fields1.push(RecordFieldInit::Field {
                            path: path.clone(),
                            value: Some(rewrite_triangle_out(mapping, binders, v)?),
                            span: *fsp,
                        });
                    }
                    RecordFieldInit::Field { path, value: None, span: fsp } => {
                        if let [OpticSeg::Field(n)] = path.as_slice() {
                            if binders.contains(&n.text.as_str()) {
                                return None;
                            }
                        }
                        fields1.push(RecordFieldInit::Field {
                            path: path.clone(),
                            value: None,
                            span: *fsp,
                        });
                    }
                    RecordFieldInit::Splice(_, _) => return None,
                }
            }
            Some(Term::Record {
                con: con.clone(),
                spread: spread1,
                fields: fields1,
                span: *span,
            })
        }
        _ => {
            let mut fvs = Vec::new();
            collect_free_vars(term, &mut fvs);
            if fvs.iter().any(|v| binders.contains(&v.as_str())) {
                None
            } else {
                Some(term.clone())
            }
        }
    }
}

fn lift_and_push_stmts(mut bound: HashSet<String>, stmts: &[DoStmt]) -> Vec<DoStmt> {
    let Some((first, rest)) = stmts.split_first() else {
        return Vec::new();
    };
    if let DoStmt::Bind {
        pat: Pat::Var(bname, psp),
        term: rhs,
        fallible: false,
        span: bsp,
    } = first
    {
        let binder = bname.text.clone();
        let mut upgraded_rhs = rhs.clone();
        let mut remaining: Vec<DoStmt> = rest.to_vec();

        if match_by_call(&upgraded_rhs).is_none() && remaining.len() >= 2 {
            let mut picked_idx = None;
            for idx in 0..remaining.len() - 1 {
                if let Some((col, key_e)) = match_equi_for_binder(&binder, &bound, &remaining[idx])
                {
                    upgraded_rhs = mk_app(
                        q_helper("by", *bsp),
                        vec![mk_field_optic(&col, *bsp), key_e, upgraded_rhs],
                        *bsp,
                    );
                    picked_idx = Some(idx);
                    break;
                }
            }
            if let Some(idx) = picked_idx {
                remaining.remove(idx);
            }
        }

        bound.insert(binder);
        let mut ready = Vec::new();
        let mut deferred = Vec::new();
        let mut stop_push = false;
        let last_idx = remaining.len().saturating_sub(1);
        for (idx, s) in remaining.into_iter().enumerate() {
            if idx == last_idx || stop_push {
                deferred.push(s);
                continue;
            }
            if let Some((_, cond)) = match_guard_stmt(&s) {
                let mut fvs = Vec::new();
                collect_free_vars(&cond, &mut fvs);
                let all_bound = fvs
                    .iter()
                    .filter(|v| is_local_var_cand(v))
                    .all(|v| bound.contains(v));
                if all_bound {
                    ready.push(s);
                } else {
                    deferred.push(s);
                }
            } else {
                stop_push = true;
                deferred.push(s);
            }
        }

        let mut out = Vec::with_capacity(1 + ready.len() + deferred.len());
        out.push(DoStmt::Bind {
            pat: Pat::Var(bname.clone(), *psp),
            term: upgraded_rhs,
            fallible: false,
            span: *bsp,
        });
        out.extend(ready);
        out.extend(lift_and_push_stmts(bound, &deferred));
        return out;
    }

    if let DoStmt::Bind { pat, .. } | DoStmt::Using { pat, .. } = first {
        collect_pat_vars(pat, &mut bound);
    }
    let mut out = Vec::with_capacity(stmts.len());
    out.push(first.clone());
    out.extend(lift_and_push_stmts(bound, rest));
    out
}

#[crate::grows_stack]
fn optimize_rel_term(allow_wcoj: bool, term: &Term) -> Term {
    match term {
        Term::Do {
            provider,
            stmts,
            span,
        } => {
            let inner_stmts: Vec<DoStmt> = stmts
                .iter()
                .map(|s| match s {
                    DoStmt::Bind {
                        pat,
                        term: t,
                        fallible,
                        span: bsp,
                    } => DoStmt::Bind {
                        pat: pat.clone(),
                        term: optimize_rel_term(allow_wcoj, t),
                        fallible: *fallible,
                        span: *bsp,
                    },
                    DoStmt::Expr { term: t, span: esp } => DoStmt::Expr {
                        term: optimize_rel_term(allow_wcoj, t),
                        span: *esp,
                    },
                    DoStmt::Let { decls, span: lsp } => DoStmt::Let {
                        decls: decls
                            .iter()
                            .map(|ld| match ld {
                                LocalDecl::Eq {
                                    name,
                                    pats,
                                    body,
                                    span: s,
                                } => LocalDecl::Eq {
                                    name: name.clone(),
                                    pats: pats.clone(),
                                    body: optimize_rel_term(allow_wcoj, body),
                                    span: *s,
                                },
                                LocalDecl::Bind { pat, body, span: s } => LocalDecl::Bind {
                                    pat: pat.clone(),
                                    body: optimize_rel_term(allow_wcoj, body),
                                    span: *s,
                                },
                                LocalDecl::Lazy { pat, body, span: s } => LocalDecl::Lazy {
                                    pat: pat.clone(),
                                    body: optimize_rel_term(allow_wcoj, body),
                                    span: *s,
                                },
                                other => other.clone(),
                            })
                            .collect(),
                        span: *lsp,
                    },
                    other => other.clone(),
                })
                .collect();

            let flat = flatten_do_guards(&inner_stmts);
            let is_rel = provider
                .as_ref()
                .is_some_and(|cp| matches!(last_seg(&con_path_string(cp)), "Query" | "QuerySequencing"))
                || flat.iter().any(|s| match_guard_stmt(s).is_some())
                || flat.last().is_some_and(|s| match_pure_stmt(s).is_some());

            if !is_rel {
                return Term::Do {
                    provider: provider.clone(),
                    stmts: inner_stmts,
                    span: *span,
                };
            }
            if allow_wcoj {
                if let Some(wcoj) = try_wcoj_triangle(*span, &flat) {
                    return wcoj;
                }
            }
            let lifted = lift_and_push_stmts(HashSet::new(), &flat);
            Term::Do {
                provider: provider.clone(),
                stmts: lifted,
                span: *span,
            }
        }
        Term::App(f, args, sp) => Term::App(
            Box::new(optimize_rel_term(allow_wcoj, f)),
            args.iter()
                .map(|a| optimize_rel_term(allow_wcoj, a))
                .collect(),
            *sp,
        ),
        Term::Lam(ps, b, sp) => {
            Term::Lam(ps.clone(), Box::new(optimize_rel_term(allow_wcoj, b)), *sp)
        }
        Term::Let(ds, b, sp) => Term::Let(
            ds.iter()
                .map(|ld| match ld {
                    LocalDecl::Eq {
                        name,
                        pats,
                        body,
                        span: s,
                    } => LocalDecl::Eq {
                        name: name.clone(),
                        pats: pats.clone(),
                        body: optimize_rel_term(allow_wcoj, body),
                        span: *s,
                    },
                    LocalDecl::Bind { pat, body, span: s } => LocalDecl::Bind {
                        pat: pat.clone(),
                        body: optimize_rel_term(allow_wcoj, body),
                        span: *s,
                    },
                    other => other.clone(),
                })
                .collect(),
            Box::new(optimize_rel_term(allow_wcoj, b)),
            *sp,
        ),
        Term::Letrec(ds, b, sp) => Term::Letrec(
            ds.iter()
                .map(|ld| match ld {
                    LocalDecl::Eq {
                        name,
                        pats,
                        body,
                        span: s,
                    } => LocalDecl::Eq {
                        name: name.clone(),
                        pats: pats.clone(),
                        body: optimize_rel_term(allow_wcoj, body),
                        span: *s,
                    },
                    LocalDecl::Bind { pat, body, span: s } => LocalDecl::Bind {
                        pat: pat.clone(),
                        body: optimize_rel_term(allow_wcoj, body),
                        span: *s,
                    },
                    other => other.clone(),
                })
                .collect(),
            Box::new(optimize_rel_term(allow_wcoj, b)),
            *sp,
        ),
        Term::If {
            cond,
            then,
            els,
            cond_attrs,
            then_attrs,
            else_attrs,
            span,
        } => Term::If {
            cond: Box::new(optimize_rel_term(allow_wcoj, cond)),
            then: Box::new(optimize_rel_term(allow_wcoj, then)),
            els: Box::new(optimize_rel_term(allow_wcoj, els)),
            cond_attrs: cond_attrs.clone(),
            then_attrs: then_attrs.clone(),
            else_attrs: else_attrs.clone(),
            span: *span,
        },
        Term::Case(scrut, alts, sp) => Term::Case(
            Box::new(optimize_rel_term(allow_wcoj, scrut)),
            alts.iter()
                .map(|a| match a {
                    Alt::Arm(arm) => Alt::Arm(AltArm {
                        attrs: arm.attrs.clone(),
                        pat: arm.pat.clone(),
                        guard: arm.guard.as_ref().map(|g| optimize_rel_term(allow_wcoj, g)),
                        guard_attrs: arm.guard_attrs.clone(),
                        body: optimize_rel_term(allow_wcoj, &arm.body),
                        span: arm.span,
                    }),
                    other => other.clone(),
                })
                .collect(),
            *sp,
        ),
        _ => term.clone(),
    }
}

fn return_type_head(ty: &Type) -> &str {
    match ty {
        Type::Forall(_, b, _)
        | Type::Constraint(_, b, _)
        | Type::Fun { res: b, .. }
        | Type::DepFun(_, _, _, b, _)
        | Type::Comp(_, b, _) => return_type_head(b),
        Type::App(h, _, _) => return_type_head(h),
        Type::Con(cp, _) => cp.segments.last().map(|s| s.text.as_str()).unwrap_or(""),
        _ => "",
    }
}

#[crate::grows_stack]
fn find_fold_widen_args(term: &Term) -> Option<(Term, Term)> {
    let (head, args) = flatten_call(term);
    if is_named_call("fold-widen", head) && args.len() >= 2 {
        return Some((args[0].clone(), args[1].clone()));
    }
    match term {
        Term::App(f, a, _) => find_fold_widen_args(f).or_else(|| a.iter().find_map(find_fold_widen_args)),
        Term::If { cond, then, els, .. } => find_fold_widen_args(cond)
            .or_else(|| find_fold_widen_args(then))
            .or_else(|| find_fold_widen_args(els)),
        Term::Case(_, alts, _) => alts
            .iter()
            .find_map(|a| a.as_arm().and_then(|arm| find_fold_widen_args(&arm.body))),
        Term::Let(_, b, _) | Term::Letrec(_, b, _) => find_fold_widen_args(b),
        _ => None,
    }
}

#[crate::grows_stack]
fn term_mentions_call(want: &str, term: &Term) -> bool {
    match term {
        Term::Var(vp) => last_seg(&var_path_string(vp)) == want,
        Term::App(f, args, _) => {
            term_mentions_call(want, f) || args.iter().any(|a| term_mentions_call(want, a))
        }
        Term::Lam(_, b, _)
        | Term::Ann(b, _, _)
        | Term::Neg(b, _)
        | Term::Proj(b, _, _)
        | Term::TypeApp(b, _, _) => term_mentions_call(want, b),
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            ds.iter().any(|ld| match ld {
                LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } => term_mentions_call(want, body),
                LocalDecl::Sig { .. } => false,
            }) || term_mentions_call(want, b)
        }
        Term::If { cond, then, els, .. } => {
            term_mentions_call(want, cond)
                || term_mentions_call(want, then)
                || term_mentions_call(want, els)
        }
        Term::Case(scrut, alts, _) => {
            term_mentions_call(want, scrut)
                || alts
                    .iter()
                    .any(|a| a.as_arm().is_some_and(|arm| term_mentions_call(want, &arm.body)))
        }
        Term::Do { stmts, .. } => stmts.iter().any(|s| match s {
            DoStmt::Bind { term: t, .. }
            | DoStmt::Using { term: t, .. }
            | DoStmt::Expr { term: t, .. } => term_mentions_call(want, t),
            _ => false,
        }),
        _ => false,
    }
}

fn classify_query_summary(sig: Option<&Type>, body: &Term) -> QuerySummaryKind {
    if let Some((thr, wfn)) = find_fold_widen_args(body) {
        return QuerySummaryKind::FoldWiden(thr, wfn);
    }
    let ret_head = sig.map(return_type_head);
    if ret_head == Some("Query") {
        QuerySummaryKind::Rel
    } else if ret_head == Some("Option") {
        if term_mentions_call("max", body) && !term_mentions_call("min", body) {
            QuerySummaryKind::Max
        } else {
            QuerySummaryKind::Min
        }
    } else if term_mentions_call("fold", body) {
        QuerySummaryKind::Fold
    } else if term_mentions_call("max", body) {
        QuerySummaryKind::Max
    } else if term_mentions_call("min", body) {
        QuerySummaryKind::Min
    } else {
        QuerySummaryKind::Rel
    }
}

#[crate::grows_stack]
fn subst_var_term(target: &str, replacement: &Term, term: &Term) -> Term {
    match term {
        Term::Var(vp) => {
            if vp.quals.is_empty() && vp.name.text == target {
                replacement.clone()
            } else {
                term.clone()
            }
        }
        Term::App(f, args, sp) => Term::App(
            Box::new(subst_var_term(target, replacement, f)),
            args.iter()
                .map(|a| subst_var_term(target, replacement, a))
                .collect(),
            *sp,
        ),
        Term::Neg(x, sp) => Term::Neg(Box::new(subst_var_term(target, replacement, x)), *sp),
        Term::Proj(b, col, sp) => {
            Term::Proj(Box::new(subst_var_term(target, replacement, b)), col.clone(), *sp)
        }
        Term::Ann(x, ty, sp) => {
            Term::Ann(Box::new(subst_var_term(target, replacement, x)), ty.clone(), *sp)
        }
        Term::TypeApp(x, ta, sp) => {
            Term::TypeApp(Box::new(subst_var_term(target, replacement, x)), ta.clone(), *sp)
        }
        Term::If {
            cond,
            then,
            els,
            cond_attrs,
            then_attrs,
            else_attrs,
            span,
        } => Term::If {
            cond: Box::new(subst_var_term(target, replacement, cond)),
            then: Box::new(subst_var_term(target, replacement, then)),
            els: Box::new(subst_var_term(target, replacement, els)),
            cond_attrs: cond_attrs.clone(),
            then_attrs: then_attrs.clone(),
            else_attrs: else_attrs.clone(),
            span: *span,
        },
        Term::Lam(pats, body, sp) => {
            let mut bound = HashSet::new();
            for p in pats {
                collect_pat_vars(p, &mut bound);
            }
            if bound.contains(target) {
                term.clone()
            } else {
                Term::Lam(
                    pats.clone(),
                    Box::new(subst_var_term(target, replacement, body)),
                    *sp,
                )
            }
        }
        Term::Tuple(xs, sp) => Term::Tuple(
            xs.iter().map(|x| subst_var_term(target, replacement, x)).collect(),
            *sp,
        ),
        Term::List(xs, sp) => Term::List(
            xs.iter().map(|x| subst_var_term(target, replacement, x)).collect(),
            *sp,
        ),
        Term::Record { con, spread, fields, span } => Term::Record {
            con: con.clone(),
            spread: spread
                .as_ref()
                .map(|s| Box::new(subst_var_term(target, replacement, s))),
            fields: fields
                .iter()
                .map(|fi| match fi {
                    RecordFieldInit::Field { path, value: Some(v), span: fsp } => {
                        RecordFieldInit::Field {
                            path: path.clone(),
                            value: Some(subst_var_term(target, replacement, v)),
                            span: *fsp,
                        }
                    }
                    RecordFieldInit::Field { path, value: None, span: fsp } => {
                        if let [OpticSeg::Field(n)] = path.as_slice() {
                            if n.text == target {
                                return RecordFieldInit::Field {
                                    path: path.clone(),
                                    value: Some(replacement.clone()),
                                    span: *fsp,
                                };
                            }
                        }
                        fi.clone()
                    }
                    other => other.clone(),
                })
                .collect(),
            span: *span,
        },
        Term::Case(scrut, alts, sp) => Term::Case(
            Box::new(subst_var_term(target, replacement, scrut)),
            alts.iter()
                .map(|a| match a {
                    Alt::Arm(arm) => {
                        let mut bound = HashSet::new();
                        collect_pat_vars(&arm.pat, &mut bound);
                        if bound.contains(target) {
                            Alt::Arm(arm.clone())
                        } else {
                            Alt::Arm(AltArm {
                                attrs: arm.attrs.clone(),
                                pat: arm.pat.clone(),
                                guard: arm
                                    .guard
                                    .as_ref()
                                    .map(|g| subst_var_term(target, replacement, g)),
                                guard_attrs: arm.guard_attrs.clone(),
                                body: subst_var_term(target, replacement, &arm.body),
                                span: arm.span,
                            })
                        }
                    }
                    other => other.clone(),
                })
                .collect(),
            *sp,
        ),
        Term::Let(ds, body, sp) => {
            let mut shadowed = false;
            let ds1 = ds
                .iter()
                .map(|ld| match ld {
                    LocalDecl::Eq { name, pats, body: lb, span: s } => {
                        if name.text == target {
                            shadowed = true;
                        }
                        let mut pb = HashSet::new();
                        for p in pats {
                            collect_pat_vars(p, &mut pb);
                        }
                        LocalDecl::Eq {
                            name: name.clone(),
                            pats: pats.clone(),
                            body: if pb.contains(target) {
                                lb.clone()
                            } else {
                                subst_var_term(target, replacement, lb)
                            },
                            span: *s,
                        }
                    }
                    LocalDecl::Bind { pat, body: lb, span: s } => {
                        let mut pb = HashSet::new();
                        collect_pat_vars(pat, &mut pb);
                        if pb.contains(target) {
                            shadowed = true;
                        }
                        LocalDecl::Bind {
                            pat: pat.clone(),
                            body: subst_var_term(target, replacement, lb),
                            span: *s,
                        }
                    }
                    other => other.clone(),
                })
                .collect();
            let b1 = if shadowed {
                (**body).clone()
            } else {
                subst_var_term(target, replacement, body)
            };
            Term::Let(ds1, Box::new(b1), *sp)
        }
        Term::Do { provider, stmts, span } => {
            let mut shadowed = false;
            let mut out = Vec::with_capacity(stmts.len());
            for s in stmts {
                if shadowed {
                    out.push(s.clone());
                    continue;
                }
                match s {
                    DoStmt::Bind { pat, term: t, fallible, span: bsp } => {
                        let t1 = subst_var_term(target, replacement, t);
                        let mut pb = HashSet::new();
                        collect_pat_vars(pat, &mut pb);
                        if pb.contains(target) {
                            shadowed = true;
                        }
                        out.push(DoStmt::Bind {
                            pat: pat.clone(),
                            term: t1,
                            fallible: *fallible,
                            span: *bsp,
                        });
                    }
                    DoStmt::Expr { term: t, span: esp } => out.push(DoStmt::Expr {
                        term: subst_var_term(target, replacement, t),
                        span: *esp,
                    }),
                    other => out.push(other.clone()),
                }
            }
            Term::Do {
                provider: provider.clone(),
                stmts: out,
                span: *span,
            }
        }
        _ => term.clone(),
    }
}

fn split_union_branches(term: &Term, out: &mut Vec<Term>) {
    let (head, args) = flatten_call(term);
    if (is_named_call("<>", head) || is_named_call("union", head)) && args.len() == 2 {
        split_union_branches(args[0], out);
        split_union_branches(args[1], out);
    } else {
        out.push(term.clone());
    }
}

fn join_union_branches(sp: Span, branches: &[Term]) -> Term {
    match branches {
        [] => q_helper("empty", sp),
        [single] => single.clone(),
        [first, rest @ ..] => rest.iter().fold(first.clone(), |acc, b| {
            mk_app(q_helper("union", sp), vec![acc, b.clone()], sp)
        }),
    }
}

/// Bancilhon multi-premise semi-naive delta expansion for nullary `query` definitions.
fn try_bancilhon_nullary(sp: Span, qname: &str, body: &Term) -> Option<(Term, Term)> {
    let mut branches = Vec::new();
    split_union_branches(body, &mut branches);
    let mut base_bs = Vec::new();
    let mut rec_bs = Vec::new();
    for b in branches {
        let mut fvs = Vec::new();
        collect_free_vars(&b, &mut fvs);
        if fvs.iter().any(|v| v == qname) {
            rec_bs.push(b);
        } else {
            base_bs.push(b);
        }
    }
    if base_bs.is_empty() || rec_bs.is_empty() {
        return None;
    }

    let mut delta_variants = Vec::new();
    for rb in &rec_bs {
        let Term::Do {
            provider,
            stmts,
            span: dsp,
        } = rb
        else {
            return None;
        };
        let rec_indices: Vec<usize> = stmts
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match s {
                DoStmt::Bind { term: rhs, .. } => {
                    let mut fvs = Vec::new();
                    collect_free_vars(rhs, &mut fvs);
                    fvs.iter().any(|v| v == qname).then_some(i)
                }
                _ => None,
            })
            .collect();
        if rec_indices.is_empty() {
            return None;
        }
        for &delta_stmt_idx in &rec_indices {
            let rewritten: Vec<DoStmt> = stmts
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let rep_name = if i == delta_stmt_idx {
                        "__rel_delta"
                    } else {
                        "__rel_tot"
                    };
                    match s {
                        DoStmt::Bind {
                            pat,
                            term: rhs,
                            fallible,
                            span: bsp,
                        } => DoStmt::Bind {
                            pat: pat.clone(),
                            term: subst_var_term(qname, &mk_var(None, rep_name, *bsp), rhs),
                            fallible: *fallible,
                            span: *bsp,
                        },
                        DoStmt::Expr { term: t, span: esp } => DoStmt::Expr {
                            term: subst_var_term(qname, &mk_var(None, "__rel_tot", *esp), t),
                            span: *esp,
                        },
                        other => other.clone(),
                    }
                })
                .collect();
            delta_variants.push(Term::Do {
                provider: provider.clone(),
                stmts: rewritten,
                span: *dsp,
            });
        }
    }

    let base_e = join_union_branches(sp, &base_bs);
    let step_body = join_union_branches(sp, &delta_variants);
    let step_lam = Term::Lam(
        vec![
            Pat::Var(Name::new("__rel_tot", sp), sp),
            Pat::Var(Name::new("__rel_delta", sp), sp),
        ],
        Box::new(step_body),
        sp,
    );
    Some((base_e, step_lam))
}

fn pack_query_params(
    sp: Span,
    pats: &[Pat],
) -> (Vec<Pat>, Term, Pat, Vec<(String, Pat)>, Term) {
    let mut fresh_pats = Vec::with_capacity(pats.len());
    let mut pnames = Vec::with_capacity(pats.len());
    let mut non_var_pairs = Vec::new();

    for (i, p) in pats.iter().enumerate() {
        match p {
            Pat::Var(nm, psp) if nm.text != "_" => {
                fresh_pats.push(Pat::Var(nm.clone(), *psp));
                pnames.push(nm.text.clone());
            }
            _ => {
                let fnm = format!("__qp_{i}");
                fresh_pats.push(Pat::Var(Name::new(&fnm, p.span()), p.span()));
                non_var_pairs.push((fnm.clone(), p.clone()));
                pnames.push(fnm);
            }
        }
    }

    if pnames.len() == 1 {
        let single = &pnames[0];
        let seed_e = mk_var(None, single, sp);
        let key_pat = Pat::Var(Name::new(single, sp), sp);
        let curried = mk_var(None, "__rel_ora", sp);
        (fresh_pats, seed_e, key_pat, non_var_pairs, curried)
    } else {
        let tup_expr = Term::Tuple(pnames.iter().map(|n| mk_var(None, n, sp)).collect(), sp);
        let tup_pat = Pat::Tuple(
            pnames
                .iter()
                .map(|n| Pat::Var(Name::new(n, sp), sp))
                .collect(),
            sp,
        );
        let curried = Term::Lam(
            pnames
                .iter()
                .map(|n| Pat::Var(Name::new(n, sp), sp))
                .collect(),
            Box::new(mk_app(mk_var(None, "__rel_ora", sp), vec![tup_expr.clone()], sp)),
            sp,
        );
        (fresh_pats, tup_expr, tup_pat, non_var_pairs, curried)
    }
}

fn wrap_pat_matches(sp: Span, pairs: &[(String, Pat)], mut body: Term) -> Term {
    for (nm, pat) in pairs.iter().rev() {
        body = Term::Case(
            Box::new(mk_var(None, nm, sp)),
            vec![Alt::Arm(AltArm {
                attrs: Vec::new(),
                pat: pat.clone(),
                guard: None,
                guard_attrs: Vec::new(),
                body,
                span: sp,
            })],
            sp,
        );
    }
    body
}

fn max_iters_lit(sp: Span) -> Term {
    Term::Int("65536".into(), sp)
}

fn wrap_locals_into_body(sp: Span, locals: &[LocalDecl], body: Term) -> Term {
    if locals.is_empty() {
        body
    } else {
        Term::Letrec(locals.to_vec(), Box::new(body), sp)
    }
}

fn rewrite_query_bare_pure(sp: Span, pats: &[Pat], body: &Term) -> Term {
    let mut bound = HashSet::new();
    for p in pats {
        collect_pat_vars(p, &mut bound);
    }
    if bound.contains("pure") {
        body.clone()
    } else {
        subst_var_term("pure", &q_helper("singleton", sp), body)
    }
}

fn lower_single_query_def(qd: &QueryDefInfo) -> (Vec<Pat>, Term) {
    let sp = qd.span;
    let raw_full = rewrite_query_bare_pure(
        sp,
        &qd.pats,
        &wrap_locals_into_body(sp, &qd.locals, qd.body.clone()),
    );
    let opt_body = optimize_rel_term(true, &raw_full);
    if qd.pats.is_empty() {
        if let Some((base_e, step_lam)) = try_bancilhon_nullary(sp, &qd.name, &opt_body) {
            return (
                Vec::new(),
                mk_app(
                    q_helper("solve-nullary-seminaive", sp),
                    vec![max_iters_lit(sp), base_e, step_lam],
                    sp,
                ),
            );
        }
        let step_lam = Term::Lam(
            vec![Pat::Var(Name::new("__rel_ora", sp), sp)],
            Box::new(subst_var_term(&qd.name, &mk_var(None, "__rel_ora", sp), &opt_body)),
            sp,
        );
        return (
            Vec::new(),
            mk_app(
                q_helper("solve-nullary-fixpoint", sp),
                vec![max_iters_lit(sp), step_lam],
                sp,
            ),
        );
    }

    let (outer_pats, seed_e, key_pat, non_vars, curried_ora) = pack_query_params(sp, &qd.pats);
    let body1 = subst_var_term(&qd.name, &curried_ora, &opt_body);
    let body2 = wrap_pat_matches(sp, &non_vars, body1);
    let step_lam = Term::Lam(
        vec![Pat::Var(Name::new("__rel_ora", sp), sp), key_pat],
        Box::new(body2),
        sp,
    );
    let solver_call = match &qd.summary {
        QuerySummaryKind::Rel => mk_app(
            q_helper("solve-unary-fixpoint", sp),
            vec![max_iters_lit(sp), seed_e, step_lam],
            sp,
        ),
        QuerySummaryKind::Min => mk_app(
            q_helper("solve-unary-min", sp),
            vec![max_iters_lit(sp), seed_e, step_lam],
            sp,
        ),
        QuerySummaryKind::Max => mk_app(
            q_helper("solve-unary-max", sp),
            vec![max_iters_lit(sp), seed_e, step_lam],
            sp,
        ),
        QuerySummaryKind::Fold => mk_app(
            q_helper("solve-unary-fold", sp),
            vec![max_iters_lit(sp), seed_e, step_lam],
            sp,
        ),
        QuerySummaryKind::FoldWiden(thr, wfn) => mk_app(
            q_helper("solve-unary-fold-widen", sp),
            vec![max_iters_lit(sp), thr.clone(), wfn.clone(), seed_e, step_lam],
            sp,
        ),
    };
    (outer_pats, solver_call)
}

fn lower_mutual_pair(
    qa: &QueryDefInfo,
    qb: &QueryDefInfo,
) -> ((Vec<Pat>, Term), (Vec<Pat>, Term)) {
    let spa = qa.span;
    let spb = qb.span;
    let ba0 = optimize_rel_term(
        true,
        &rewrite_query_bare_pure(
            spa,
            &qa.pats,
            &wrap_locals_into_body(spa, &qa.locals, qa.body.clone()),
        ),
    );
    let bb0 = optimize_rel_term(
        true,
        &rewrite_query_bare_pure(
            spb,
            &qb.pats,
            &wrap_locals_into_body(spb, &qb.locals, qb.body.clone()),
        ),
    );

    if qa.pats.is_empty() && qb.pats.is_empty() {
        let step_a = Term::Lam(
            vec![
                Pat::Var(Name::new("__ora_a", spa), spa),
                Pat::Var(Name::new("__ora_b", spa), spa),
            ],
            Box::new(subst_var_term(
                &qb.name,
                &mk_var(None, "__ora_b", spa),
                &subst_var_term(&qa.name, &mk_var(None, "__ora_a", spa), &ba0),
            )),
            spa,
        );
        let step_b = Term::Lam(
            vec![
                Pat::Var(Name::new("__ora_a", spb), spb),
                Pat::Var(Name::new("__ora_b", spb), spb),
            ],
            Box::new(subst_var_term(
                &qb.name,
                &mk_var(None, "__ora_b", spb),
                &subst_var_term(&qa.name, &mk_var(None, "__ora_a", spb), &bb0),
            )),
            spb,
        );
        let pair_a = mk_app(
            q_helper("solve-mutual-nullary", spa),
            vec![max_iters_lit(spa), step_a.clone(), step_b.clone()],
            spa,
        );
        let pair_b = mk_app(
            q_helper("solve-mutual-nullary", spb),
            vec![max_iters_lit(spb), step_a, step_b],
            spb,
        );
        let proj_a = Term::Case(
            Box::new(pair_a),
            vec![Alt::Arm(AltArm {
                attrs: Vec::new(),
                pat: Pat::Tuple(
                    vec![Pat::Var(Name::new("__ra", spa), spa), Pat::Wild(spa)],
                    spa,
                ),
                guard: None,
                guard_attrs: Vec::new(),
                body: mk_var(None, "__ra", spa),
                span: spa,
            })],
            spa,
        );
        let proj_b = Term::Case(
            Box::new(pair_b),
            vec![Alt::Arm(AltArm {
                attrs: Vec::new(),
                pat: Pat::Tuple(
                    vec![Pat::Wild(spb), Pat::Var(Name::new("__rb", spb), spb)],
                    spb,
                ),
                guard: None,
                guard_attrs: Vec::new(),
                body: mk_var(None, "__rb", spb),
                span: spb,
            })],
            spb,
        );
        return ((Vec::new(), proj_a), (Vec::new(), proj_b));
    }

    if !qa.pats.is_empty() && !qb.pats.is_empty() {
        let (out_pa, seed_a, kpat_a, nva, cur_a_raw) = pack_query_params(spa, &qa.pats);
        let (out_pb, seed_b, kpat_b, nvb, cur_b_raw) = pack_query_params(spb, &qb.pats);
        let cur_a = subst_var_term("__rel_ora", &mk_var(None, "__ora_a", spa), &cur_a_raw);
        let cur_b = subst_var_term("__rel_ora", &mk_var(None, "__ora_b", spb), &cur_b_raw);
        let ba1 = wrap_pat_matches(
            spa,
            &nva,
            subst_var_term(&qb.name, &cur_b, &subst_var_term(&qa.name, &cur_a, &ba0)),
        );
        let bb1 = wrap_pat_matches(
            spb,
            &nvb,
            subst_var_term(&qb.name, &cur_b, &subst_var_term(&qa.name, &cur_a, &bb0)),
        );
        let step_a = Term::Lam(
            vec![
                Pat::Var(Name::new("__ora_a", spa), spa),
                Pat::Var(Name::new("__ora_b", spa), spa),
                kpat_a,
            ],
            Box::new(ba1),
            spa,
        );
        let step_b = Term::Lam(
            vec![
                Pat::Var(Name::new("__ora_a", spb), spb),
                Pat::Var(Name::new("__ora_b", spb), spb),
                kpat_b,
            ],
            Box::new(bb1),
            spb,
        );
        let call_a = mk_app(
            q_helper("solve-mutual-unary-a", spa),
            vec![max_iters_lit(spa), seed_a, step_a.clone(), step_b.clone()],
            spa,
        );
        let call_b = mk_app(
            q_helper("solve-mutual-unary-b", spb),
            vec![max_iters_lit(spb), seed_b, step_a, step_b],
            spb,
        );
        return ((out_pa, call_a), (out_pb, call_b));
    }

    (lower_single_query_def(qa), lower_single_query_def(qb))
}

#[crate::grows_stack]
fn lower_local_decls(decls: &[LocalDecl]) -> Result<Vec<LocalDecl>> {
    let mut sigs: HashMap<String, Type> = HashMap::new();
    let mut q_sig_names: HashSet<String> = HashSet::new();
    for ld in decls {
        if let LocalDecl::Sig { name, ty, .. } = ld {
            let clean = if let Some(rest) = name.text.strip_prefix("$query$") {
                q_sig_names.insert(rest.to_string());
                rest.to_string()
            } else {
                name.text.clone()
            };
            sigs.insert(clean, ty.clone());
        }
    }
    let mut qdefs: Vec<QueryDefInfo> = Vec::new();
    for ld in decls {
        if let LocalDecl::Eq {
            name,
            pats,
            body,
            span,
        } = ld
        {
            let unwrapped = match body {
                Term::App(h, args, _)
                    if head_var_name(h).as_deref() == Some("__cinch_local_query__")
                        && args.len() == 1 =>
                {
                    Some(&args[0])
                }
                other if q_sig_names.contains(&name.text) => Some(other),
                _ => None,
            };
            if let Some(raw_inner) = unwrapped {
                let inner = lower_term_local_queries(raw_inner)?;
                let sig = sigs.get(&name.text).cloned();
                let summary = classify_query_summary(sig.as_ref(), &inner);
                qdefs.push(QueryDefInfo {
                    mod_name: "<local>".into(),
                    name: name.text.clone(),
                    key: name.text.clone(),
                    span: *span,
                    sig,
                    pats: pats.clone(),
                    locals: Vec::new(),
                    body: inner,
                    summary,
                });
            }
        }
    }

    let mut lowered_map: HashMap<String, (Vec<Pat>, Term)> = HashMap::new();
    if !qdefs.is_empty() {
        let qkeys: Vec<String> = qdefs.iter().map(|q| q.key.clone()).collect();
        let mut edges = Vec::new();
        for q in &qdefs {
            let resolve_q = |raw: &str| qkeys.iter().find(|k| k.as_str() == raw).cloned();
            extract_rel_edges(&q.key, &resolve_q, Polarity::Pos, "query", &q.body, &mut edges);
        }
        let sccs = stratify_graph(&qkeys, &edges);
        check_stratification("E-QUERY-STRATIFY", &sccs, &edges)?;
        for scc in &sccs {
            let members: Vec<&QueryDefInfo> = scc
                .nodes
                .iter()
                .filter_map(|k| qdefs.iter().find(|q| &q.key == k))
                .collect();
            match members.as_slice() {
                [single] => {
                    lowered_map.insert(single.key.clone(), lower_single_query_def(single));
                }
                [qa, qb] => {
                    let (ca, cb) = lower_mutual_pair(qa, qb);
                    lowered_map.insert(qa.key.clone(), ca);
                    lowered_map.insert(qb.key.clone(), cb);
                }
                many => {
                    for q in many {
                        lowered_map.insert(q.key.clone(), lower_single_query_def(q));
                    }
                }
            }
        }
    }

    let mut out = Vec::with_capacity(decls.len());
    for ld in decls {
        match ld {
            LocalDecl::Sig { name, ty, span } => {
                let mut clean_name = name.clone();
                if let Some(rest) = name.text.strip_prefix("$query$") {
                    clean_name.text = rest.to_string();
                }
                out.push(LocalDecl::Sig {
                    name: clean_name,
                    ty: ty.clone(),
                    span: *span,
                });
            }
            LocalDecl::Eq {
                name,
                pats,
                body,
                span,
            } => {
                if let Some((lpats, lbody)) = lowered_map.remove(&name.text) {
                    out.push(LocalDecl::Eq {
                        name: name.clone(),
                        pats: lpats,
                        body: lbody,
                        span: *span,
                    });
                } else {
                    out.push(LocalDecl::Eq {
                        name: name.clone(),
                        pats: pats.clone(),
                        body: optimize_rel_term(true, &lower_term_local_queries(body)?),
                        span: *span,
                    });
                }
            }
            LocalDecl::Bind { pat, body, span } => out.push(LocalDecl::Bind {
                pat: pat.clone(),
                body: optimize_rel_term(true, &lower_term_local_queries(body)?),
                span: *span,
            }),
            LocalDecl::Lazy { pat, body, span } => out.push(LocalDecl::Lazy {
                pat: pat.clone(),
                body: optimize_rel_term(true, &lower_term_local_queries(body)?),
                span: *span,
            }),
        }
    }
    Ok(out)
}

#[crate::grows_stack]
fn lower_term_local_queries(term: &Term) -> Result<Term> {
    match term {
        Term::App(f, args, sp) => {
            if head_var_name(f).as_deref() == Some("__cinch_local_query__") && args.len() == 1 {
                return lower_term_local_queries(&args[0]);
            }
            let f1 = lower_term_local_queries(f)?;
            let mut a1 = Vec::with_capacity(args.len());
            for a in args {
                a1.push(lower_term_local_queries(a)?);
            }
            Ok(Term::App(Box::new(f1), a1, *sp))
        }
        Term::Let(ds, b, sp) => Ok(Term::Let(
            lower_local_decls(ds)?,
            Box::new(lower_term_local_queries(b)?),
            *sp,
        )),
        Term::Letrec(ds, b, sp) => Ok(Term::Letrec(
            lower_local_decls(ds)?,
            Box::new(lower_term_local_queries(b)?),
            *sp,
        )),
        Term::Lam(ps, b, sp) => Ok(Term::Lam(
            ps.clone(),
            Box::new(lower_term_local_queries(b)?),
            *sp,
        )),
        Term::If {
            cond,
            then,
            els,
            cond_attrs,
            then_attrs,
            else_attrs,
            span,
        } => Ok(Term::If {
            cond: Box::new(lower_term_local_queries(cond)?),
            then: Box::new(lower_term_local_queries(then)?),
            els: Box::new(lower_term_local_queries(els)?),
            cond_attrs: cond_attrs.clone(),
            then_attrs: then_attrs.clone(),
            else_attrs: else_attrs.clone(),
            span: *span,
        }),
        Term::Case(scrut, alts, sp) => {
            let s1 = lower_term_local_queries(scrut)?;
            let mut alts1 = Vec::with_capacity(alts.len());
            for a in alts {
                match a {
                    Alt::Arm(arm) => alts1.push(Alt::Arm(AltArm {
                        attrs: arm.attrs.clone(),
                        pat: arm.pat.clone(),
                        guard: arm.guard.as_ref().map(lower_term_local_queries).transpose()?,
                        guard_attrs: arm.guard_attrs.clone(),
                        body: lower_term_local_queries(&arm.body)?,
                        span: arm.span,
                    })),
                    other => alts1.push(other.clone()),
                }
            }
            Ok(Term::Case(Box::new(s1), alts1, *sp))
        }
        Term::Do {
            provider,
            stmts,
            span,
        } => {
            let mut s1 = Vec::with_capacity(stmts.len());
            for s in stmts {
                match s {
                    DoStmt::Bind {
                        pat,
                        term: t,
                        fallible,
                        span: bsp,
                    } => s1.push(DoStmt::Bind {
                        pat: pat.clone(),
                        term: lower_term_local_queries(t)?,
                        fallible: *fallible,
                        span: *bsp,
                    }),
                    DoStmt::Expr { term: t, span: esp } => s1.push(DoStmt::Expr {
                        term: lower_term_local_queries(t)?,
                        span: *esp,
                    }),
                    DoStmt::Let { decls, span: lsp } => s1.push(DoStmt::Let {
                        decls: lower_local_decls(decls)?,
                        span: *lsp,
                    }),
                    other => s1.push(other.clone()),
                }
            }
            Ok(Term::Do {
                provider: provider.clone(),
                stmts: s1,
                span: *span,
            })
        }
        _ => Ok(term.clone()),
    }
}

fn collect_module_query_defs(m: &Module) -> Vec<QueryDefInfo> {
    let mname = &m.name.text;
    let mut sigs = HashMap::new();
    collect_mod_sigs(&m.decls, &mut sigs);

    let mut qnames: HashSet<String> = HashSet::new();
    for d in &m.decls {
        let mut inner = d;
        while let Decl::Attributed { inner: sub, .. } = inner {
            inner = sub;
        }
        match inner {
            Decl::ValueSig {
                name,
                modifier: Some(md),
                ..
            } if md.text == "query" => {
                qnames.insert(name.text.clone());
            }
            Decl::Equation {
                modifier: Some(md),
                eq,
            } if md.text == "query" => {
                qnames.insert(eq.name.text.clone());
            }
            _ => {}
        }
    }

    // Group equations by query name (supporting multi-clause query functions).
    let mut grouped: Vec<(String, Vec<Arc<Equation>>)> = Vec::new();
    for d in &m.decls {
        let mut inner = d;
        while let Decl::Attributed { inner: sub, .. } = inner {
            inner = sub;
        }
        if let Decl::Equation { eq, .. } = inner {
            if qnames.contains(&eq.name.text) {
                if let Some((_, bucket)) = grouped.iter_mut().find(|(n, _)| n == &eq.name.text) {
                    bucket.push(Arc::clone(eq));
                } else {
                    grouped.push((eq.name.text.clone(), vec![Arc::clone(eq)]));
                }
            }
        }
    }

    let mut out = Vec::new();
    for (nm, eqs) in grouped {
        let sp = eqs[0].span;
        let (pats, locals, body) = if eqs.len() == 1 {
            (
                eqs[0].pats.clone(),
                eqs[0].locals.clone(),
                eqs[0].body.clone(),
            )
        } else {
            let arity = eqs[0].pats.len();
            let vars: Vec<String> = (0..arity).map(|i| format!("__qclause_{i}")).collect();
            let scrut = if arity == 1 {
                mk_var(None, &vars[0], sp)
            } else {
                Term::Tuple(vars.iter().map(|v| mk_var(None, v, sp)).collect(), sp)
            };
            let alts = eqs
                .iter()
                .map(|e| {
                    let pat = if arity == 1 {
                        e.pats[0].clone()
                    } else {
                        Pat::Tuple(e.pats.clone(), e.span)
                    };
                    Alt::Arm(AltArm {
                        attrs: Vec::new(),
                        pat,
                        guard: e.guard.clone(),
                        guard_attrs: Vec::new(),
                        body: wrap_locals_into_body(e.span, &e.locals, e.body.clone()),
                        span: e.span,
                    })
                })
                .collect();
            (
                vars.iter()
                    .map(|v| Pat::Var(Name::new(v, sp), sp))
                    .collect(),
                Vec::new(),
                Term::Case(Box::new(scrut), alts, sp),
            )
        };
        let sig = sigs.get(&nm).cloned();
        let summary = classify_query_summary(sig.as_ref(), &body);
        out.push(QueryDefInfo {
            mod_name: mname.clone(),
            name: nm.clone(),
            key: format!("{mname}/{nm}"),
            span: sp,
            sig,
            pats,
            locals,
            body,
            summary,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// 7. `.rodata` `XIDT` CSR Binary Hash-Index Encoder & Reification
// ---------------------------------------------------------------------------

fn fnv64_bytes(bytes: &[u8]) -> u64 {
    let mut h = FNV64_OFFSET;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV64_PRIME);
    }
    if h == 0 { 1 } else { h }
}

fn hash_rel_scalar(sc: CsrKeyScalar, v: &RelVal) -> Option<u64> {
    match (sc, v) {
        (CsrKeyScalar::Str, RelVal::Str(s)) => Some(fnv64_bytes(s.as_bytes())),
        (CsrKeyScalar::Symbol, RelVal::Sym(s) | RelVal::Str(s)) => Some(fnv64_bytes(s.as_bytes())),
        (CsrKeyScalar::Bool, RelVal::Bool(b)) => {
            Some(fnv64_bytes(&((*b as u64).to_le_bytes())))
        }
        (CsrKeyScalar::Char, RelVal::Char(c)) => {
            Some(fnv64_bytes(&((*c as u32 as i64).to_le_bytes())))
        }
        (CsrKeyScalar::Int | CsrKeyScalar::I64, RelVal::Int(n)) => {
            i64::try_from(*n).ok().map(|i| fnv64_bytes(&i.to_le_bytes()))
        }
        (CsrKeyScalar::Int | CsrKeyScalar::I64, RelVal::Nat(n)) => {
            i64::try_from(*n).ok().map(|i| fnv64_bytes(&i.to_le_bytes()))
        }
        (CsrKeyScalar::Nat | CsrKeyScalar::U64, RelVal::Nat(n)) => {
            u64::try_from(*n).ok().map(|u| fnv64_bytes(&u.to_le_bytes()))
        }
        (CsrKeyScalar::Nat | CsrKeyScalar::U64, RelVal::Int(n)) if *n >= 0 => {
            u64::try_from(*n).ok().map(|u| fnv64_bytes(&u.to_le_bytes()))
        }
        _ => None,
    }
}

fn infer_col_scalar(col_ty: Option<&Type>, rows: &[RelVal], col: &str) -> Option<CsrKeyScalar> {
    if let Some(Type::Con(cp, _)) = col_ty {
        match last_seg(&con_path_string(cp)) {
            "String" => return Some(CsrKeyScalar::Str),
            "Int" => return Some(CsrKeyScalar::Int),
            "Nat" => return Some(CsrKeyScalar::Nat),
            "Bool" => return Some(CsrKeyScalar::Bool),
            "Char" => return Some(CsrKeyScalar::Char),
            "Symbol" => return Some(CsrKeyScalar::Symbol),
            "I64" => return Some(CsrKeyScalar::I64),
            "U64" => return Some(CsrKeyScalar::U64),
            _ => {}
        }
    }
    if let Some(RelVal::Record { fields, .. }) = rows.first() {
        if let Some((_, fv)) = fields.iter().find(|(k, _)| k == col) {
            return match fv {
                RelVal::Str(_) => Some(CsrKeyScalar::Str),
                RelVal::Int(_) => Some(CsrKeyScalar::Int),
                RelVal::Nat(_) => Some(CsrKeyScalar::Nat),
                RelVal::Bool(_) => Some(CsrKeyScalar::Bool),
                RelVal::Char(_) => Some(CsrKeyScalar::Char),
                RelVal::Sym(_) => Some(CsrKeyScalar::Symbol),
                _ => None,
            };
        }
    }
    None
}

fn encode_xidt_slab(col: &str, sc: CsrKeyScalar, rows: &[RelVal]) -> Option<Vec<u8>> {
    let n = rows.len();
    let mut groups: Vec<(u64, Vec<u32>)> = Vec::new();
    for (idx, row) in rows.iter().enumerate() {
        let RelVal::Record { fields, .. } = row else {
            return None;
        };
        let (_, fv) = fields.iter().find(|(k, _)| k == col)?;
        let kh = hash_rel_scalar(sc, fv)?;
        if let Some((_, bucket)) = groups.iter_mut().find(|(gh, _)| *gh == kh) {
            bucket.push(idx as u32);
        } else {
            groups.push((kh, vec![idx as u32]));
        }
    }

    let want = if n < 2 { 4 } else { n * 2 };
    let bcount = want.next_power_of_two().max(4);
    let mask = (bcount - 1) as u64;
    let total_bytes = 16 + bcount * 16 + n * 4;
    let mut slab = vec![0u8; total_bytes];

    slab[0..4].copy_from_slice(&CSR_MAGIC_U32.to_le_bytes());
    slab[4..8].copy_from_slice(&(mask as u32).to_le_bytes());
    slab[8..12].copy_from_slice(&(bcount as u32).to_le_bytes());
    slab[12..16].copy_from_slice(&(n as u32).to_le_bytes());

    let csr_base = 16 + bcount * 16;
    let mut cur_start = 0u32;
    for (kh, ids) in &groups {
        let clen = ids.len() as u32;
        let mut slot = (*kh & mask) as usize;
        for _ in 0..bcount {
            let off = 16 + slot * 16;
            let existing = u64::from_le_bytes(slab[off..off + 8].try_into().unwrap());
            if existing == 0 {
                slab[off..off + 8].copy_from_slice(&kh.to_le_bytes());
                slab[off + 8..off + 12].copy_from_slice(&cur_start.to_le_bytes());
                slab[off + 12..off + 16].copy_from_slice(&clen.to_le_bytes());
                break;
            }
            slot = ((slot as u64 + 1) & mask) as usize;
        }
        for (j, &rid) in ids.iter().enumerate() {
            let roff = csr_base + (cur_start as usize + j) * 4;
            slab[roff..roff + 4].copy_from_slice(&rid.to_le_bytes());
        }
        cur_start += clen;
    }
    Some(slab)
}

fn bytes_to_rodata_term(sp: Span, slab: &[u8]) -> Term {
    let lits = slab
        .iter()
        .map(|b| Term::Int(b.to_string(), sp))
        .collect();
    mk_app(
        mk_var(Some("__cinch_rel_b"), "from-u8s", sp),
        vec![Term::List(lits, sp)],
        sp,
    )
}

fn collect_rec_schemas(
    modules: &[Module],
) -> (HashMap<String, Vec<(String, Type)>>, HashMap<String, String>) {
    let mut by_name: HashMap<String, Vec<(String, Type)>> = HashMap::new();
    let mut by_fset: HashMap<String, String> = HashMap::new();
    for m in modules {
        let mname = &m.name.text;
        for d in &m.decls {
            let mut inner = d;
            while let Decl::Attributed { inner: sub, .. } = inner {
                inner = sub;
            }
            if let Decl::Data(dd) = inner {
                if let DataBody::Record { ctor, fields } = &dd.body {
                    let rctor = ctor
                        .as_ref()
                        .map(|c| c.text.clone())
                        .unwrap_or_else(|| dd.name.text.clone());
                    let mut fpairs = Vec::new();
                    let mut fnames = Vec::new();
                    for fd in fields {
                        if let Some(fi) = fd.as_field() {
                            fpairs.push((fi.name.text.clone(), fi.ty.clone()));
                            fnames.push(fi.name.text.clone());
                        }
                    }
                    fnames.sort();
                    let csv = fnames.join(",");
                    by_name.insert(format!("{mname}/{}", dd.name.text), fpairs.clone());
                    by_name.insert(dd.name.text.clone(), fpairs);
                    by_fset.insert(format!("{mname}::{csv}"), rctor.clone());
                    by_fset.insert(csv, rctor);
                }
            }
        }
    }
    (by_name, by_fset)
}

#[crate::grows_stack]
fn reify_rel_val(
    sp: Span,
    mname: &str,
    hint_ty: Option<&Type>,
    rec_fsets: &HashMap<String, String>,
    val: &RelVal,
) -> Option<Term> {
    match val {
        RelVal::Unit => Some(Term::Unit(sp)),
        RelVal::Bool(true) => Some(mk_con(None, "True", sp)),
        RelVal::Bool(false) => Some(mk_con(None, "False", sp)),
        RelVal::Int(n) => {
            if *n >= 0 {
                Some(Term::Int(n.to_string(), sp))
            } else {
                Some(Term::Neg(Box::new(Term::Int((-n).to_string(), sp)), sp))
            }
        }
        RelVal::Nat(n) => Some(Term::Int(n.to_string(), sp)),
        RelVal::Char(c) => Some(Term::Char(c.to_string(), sp)),
        RelVal::Str(s) => Some(Term::Str(s.clone(), sp)),
        RelVal::Sym(s) => Some(Term::Sym(s.clone(), sp)),
        RelVal::ModPath(p) => Some(mk_app(
            mk_con(Some("__cinch_rel_r"), "ModulePath", sp),
            vec![Term::Str(p.clone(), sp)],
            sp,
        )),
        RelVal::SpanVal(l, c) => Some(mk_app(
            mk_con(Some("__cinch_rel_r"), "Span", sp),
            vec![Term::Int(l.to_string(), sp), Term::Int(c.to_string(), sp)],
            sp,
        )),
        RelVal::Option(None) => Some(mk_con(None, "None", sp)),
        RelVal::Option(Some(inner)) => {
            let inner_ty = hint_ty.and_then(|t| match flatten_type_app(t).1.as_slice() {
                [ity] => Some(*ity),
                _ => None,
            });
            let ie = reify_rel_val(sp, mname, inner_ty, rec_fsets, inner)?;
            Some(mk_app(mk_con(None, "Some", sp), vec![ie], sp))
        }
        RelVal::List(xs) => {
            let el_ty = hint_ty.and_then(|t| match flatten_type_app(t).1.as_slice() {
                [ety] => Some(*ety),
                _ => None,
            });
            let mut out = Vec::with_capacity(xs.len());
            for x in xs {
                out.push(reify_rel_val(sp, mname, el_ty, rec_fsets, x)?);
            }
            Some(Term::List(out, sp))
        }
        RelVal::Tuple(xs) => {
            let tys: Vec<Option<&Type>> = match hint_ty {
                Some(Type::Tuple(ts, _)) => ts.iter().map(Some).collect(),
                _ => Vec::new(),
            };
            let mut out = Vec::with_capacity(xs.len());
            for (i, x) in xs.iter().enumerate() {
                out.push(reify_rel_val(sp, mname, tys.get(i).copied().flatten(), rec_fsets, x)?);
            }
            Some(Term::Tuple(out, sp))
        }
        RelVal::Con(cname, args) => {
            let head = Term::Con(mk_con_path(cname, sp));
            if args.is_empty() {
                Some(head)
            } else {
                let mut out = Vec::with_capacity(args.len());
                for a in args {
                    out.push(reify_rel_val(sp, mname, None, rec_fsets, a)?);
                }
                Some(mk_app(head, out, sp))
            }
        }
        RelVal::Record { con, fields } => {
            let mut attached_payload_ty: Option<&Type> = None;
            let rctor_opt: Option<ConPath> = if let Some(ht) = hint_ty {
                let (th, targs) = flatten_type_app(ht);
                if let Type::Con(cp, _) = th {
                    if last_seg(&con_path_string(cp)) == "Attached" {
                        attached_payload_ty = targs.first().copied();
                        Some(mk_con_path("__cinch_rel_a/Attached", sp))
                    } else if targs.is_empty() {
                        Some(cp.clone())
                    } else {
                        con.as_deref().map(|c| mk_con_path(c, sp))
                    }
                } else {
                    con.as_deref().map(|c| mk_con_path(c, sp))
                }
            } else if let Some(c) = con {
                Some(mk_con_path(c, sp))
            } else {
                let mut fnames: Vec<&str> = fields.iter().map(|(k, _)| k.as_str()).collect();
                fnames.sort_unstable();
                let csv = fnames.join(",");
                if csv == "member,module,span,target,value" {
                    Some(mk_con_path("__cinch_rel_a/Attached", sp))
                } else {
                    rec_fsets
                        .get(&format!("{mname}::{csv}"))
                        .or_else(|| rec_fsets.get(&csv))
                        .map(|rn| mk_con_path(rn, sp))
                }
            };

            let mut finits = Vec::with_capacity(fields.len());
            for (k, fv) in fields {
                let fty = if k == "value" {
                    attached_payload_ty
                } else {
                    None
                };
                let ve = reify_rel_val(sp, mname, fty, rec_fsets, fv)?;
                finits.push(RecordFieldInit::Field {
                    path: vec![OpticSeg::Field(Name::new(k, sp))],
                    value: Some(ve),
                    span: sp,
                });
            }
            Some(Term::Record {
                con: rctor_opt,
                spread: None,
                fields: finits,
                span: sp,
            })
        }
        _ => None,
    }
}

#[crate::grows_stack]
fn collect_indexed_columns(
    resolve_tbl: &dyn Fn(&str) -> Option<String>,
    term: &Term,
    out: &mut Vec<(String, String)>,
) {
    if let Some((_, col, _, Term::Var(vp))) = match_by_call(term) {
        let raw = var_path_string(&vp);
        if let Some(tkey) = resolve_tbl(&raw) {
            let pair = (tkey, col);
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    match term {
        Term::App(f, args, _) => {
            collect_indexed_columns(resolve_tbl, f, out);
            for a in args {
                collect_indexed_columns(resolve_tbl, a, out);
            }
        }
        Term::Lam(_, b, _)
        | Term::Ann(b, _, _)
        | Term::Neg(b, _)
        | Term::Proj(b, _, _)
        | Term::TypeApp(b, _, _) => collect_indexed_columns(resolve_tbl, b, out),
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            for ld in ds {
                if let LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } = ld
                {
                    collect_indexed_columns(resolve_tbl, body, out);
                }
            }
            collect_indexed_columns(resolve_tbl, b, out);
        }
        Term::If { cond, then, els, .. } => {
            collect_indexed_columns(resolve_tbl, cond, out);
            collect_indexed_columns(resolve_tbl, then, out);
            collect_indexed_columns(resolve_tbl, els, out);
        }
        Term::Case(scrut, alts, _) => {
            collect_indexed_columns(resolve_tbl, scrut, out);
            for a in alts {
                if let Some(arm) = a.as_arm() {
                    collect_indexed_columns(resolve_tbl, &arm.body, out);
                }
            }
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => {
            for x in xs {
                collect_indexed_columns(resolve_tbl, x, out);
            }
        }
        Term::Do { stmts, .. } => {
            for s in stmts {
                match s {
                    DoStmt::Bind { term: t, .. }
                    | DoStmt::Using { term: t, .. }
                    | DoStmt::Expr { term: t, .. } => {
                        collect_indexed_columns(resolve_tbl, t, out);
                    }
                    DoStmt::Let { decls, .. } => {
                        for ld in decls {
                            if let LocalDecl::Eq { body, .. }
                            | LocalDecl::Bind { body, .. }
                            | LocalDecl::Lazy { body, .. } = ld
                            {
                                collect_indexed_columns(resolve_tbl, body, out);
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

fn lookup_table_csr_col(
    tkey: &str,
    col: &str,
    specs: &[IndexedTableSpec],
) -> Option<CsrKeyScalar> {
    specs
        .iter()
        .find(|s| s.tbl_key == tkey)
        .and_then(|it| it.cols.iter().find(|(c, _)| c == col).map(|(_, sc)| *sc))
}

fn match_one_call(term: &Term) -> Option<(Span, Term)> {
    let (head, args) = flatten_call(term);
    if is_named_call("one", head) && args.len() == 1 {
        Some((term.span(), args[0].clone()))
    } else {
        None
    }
}

fn match_single_by_do(term: &Term) -> Option<(Span, String, Term, VarPath, String, Term)> {
    let Term::Do { stmts, .. } = term else {
        return None;
    };
    if stmts.len() != 2 {
        return None;
    }
    let DoStmt::Bind {
        pat: Pat::Var(binder, _),
        term: by_e,
        fallible: false,
        ..
    } = &stmts[0]
    else {
        return None;
    };
    let (bsp, col, want_e, Term::Var(tbl_vp)) = match_by_call(by_e)? else {
        return None;
    };
    let (_, out_e) = match_pure_stmt(&stmts[1])?;
    Some((bsp, col, want_e, tbl_vp, binder.text.clone(), out_e))
}

#[crate::grows_stack]
fn rewrite_csr_probes(
    resolve_tbl: &dyn Fn(&str) -> Option<String>,
    specs: &[IndexedTableSpec],
    term: &Term,
) -> Term {
    if let Some((osp, inner)) = match_one_call(term) {
        if let Some((bsp, col, want_e, tbl_vp, binder, out_e)) = match_single_by_do(&inner) {
            let raw_tbl = var_path_string(&tbl_vp);
            if let Some(tkey) = resolve_tbl(&raw_tbl) {
                if let Some(sc) = lookup_table_csr_col(&tkey, &col, specs) {
                    let want1 = rewrite_csr_probes(resolve_tbl, specs, &want_e);
                    let out1 = rewrite_csr_probes(resolve_tbl, specs, &out_e);
                    let kh = mk_app(t_helper(sc.hash_helper(), bsp), vec![want1.clone()], bsp);
                    let map_fn = Term::Lam(
                        vec![Pat::Var(Name::new(&binder, osp), osp)],
                        Box::new(out1),
                        osp,
                    );
                    return mk_app(
                        q_helper("one-by-csr", osp),
                        vec![
                            Term::Str(col.clone(), bsp),
                            kh,
                            mk_field_optic(&col, bsp),
                            want1,
                            map_fn,
                            Term::Var(tbl_vp),
                        ],
                        osp,
                    );
                }
            }
        }
        if let Some((bsp, col, want_e, Term::Var(tbl_vp))) = match_by_call(&inner) {
            let raw_tbl = var_path_string(&tbl_vp);
            if let Some(tkey) = resolve_tbl(&raw_tbl) {
                if let Some(sc) = lookup_table_csr_col(&tkey, &col, specs) {
                    let want1 = rewrite_csr_probes(resolve_tbl, specs, &want_e);
                    let kh = mk_app(t_helper(sc.hash_helper(), bsp), vec![want1.clone()], bsp);
                    let id_fn = Term::Lam(
                        vec![Pat::Var(Name::new("__r", osp), osp)],
                        Box::new(mk_var(None, "__r", osp)),
                        osp,
                    );
                    return mk_app(
                        q_helper("one-by-csr", osp),
                        vec![
                            Term::Str(col.clone(), bsp),
                            kh,
                            mk_field_optic(&col, bsp),
                            want1,
                            id_fn,
                            Term::Var(tbl_vp),
                        ],
                        osp,
                    );
                }
            }
        }
    }

    if let Some((bsp, col, want_e, Term::Var(tbl_vp))) = match_by_call(term) {
        let raw_tbl = var_path_string(&tbl_vp);
        if let Some(tkey) = resolve_tbl(&raw_tbl) {
            if let Some(sc) = lookup_table_csr_col(&tkey, &col, specs) {
                let want1 = rewrite_csr_probes(resolve_tbl, specs, &want_e);
                let kh = mk_app(t_helper(sc.hash_helper(), bsp), vec![want1.clone()], bsp);
                return mk_app(
                    q_helper("by-csr", bsp),
                    vec![
                        Term::Str(col.clone(), bsp),
                        kh,
                        mk_field_optic(&col, bsp),
                        want1,
                        Term::Var(tbl_vp),
                    ],
                    bsp,
                );
            }
        }
    }

    match term {
        Term::App(f, args, sp) => Term::App(
            Box::new(rewrite_csr_probes(resolve_tbl, specs, f)),
            args.iter()
                .map(|a| rewrite_csr_probes(resolve_tbl, specs, a))
                .collect(),
            *sp,
        ),
        Term::Lam(ps, b, sp) => Term::Lam(
            ps.clone(),
            Box::new(rewrite_csr_probes(resolve_tbl, specs, b)),
            *sp,
        ),
        Term::Let(ds, b, sp) => Term::Let(
            ds.iter()
                .map(|ld| match ld {
                    LocalDecl::Eq {
                        name,
                        pats,
                        body,
                        span: s,
                    } => LocalDecl::Eq {
                        name: name.clone(),
                        pats: pats.clone(),
                        body: rewrite_csr_probes(resolve_tbl, specs, body),
                        span: *s,
                    },
                    LocalDecl::Bind { pat, body, span: s } => LocalDecl::Bind {
                        pat: pat.clone(),
                        body: rewrite_csr_probes(resolve_tbl, specs, body),
                        span: *s,
                    },
                    other => other.clone(),
                })
                .collect(),
            Box::new(rewrite_csr_probes(resolve_tbl, specs, b)),
            *sp,
        ),
        Term::Letrec(ds, b, sp) => Term::Letrec(
            ds.iter()
                .map(|ld| match ld {
                    LocalDecl::Eq {
                        name,
                        pats,
                        body,
                        span: s,
                    } => LocalDecl::Eq {
                        name: name.clone(),
                        pats: pats.clone(),
                        body: rewrite_csr_probes(resolve_tbl, specs, body),
                        span: *s,
                    },
                    LocalDecl::Bind { pat, body, span: s } => LocalDecl::Bind {
                        pat: pat.clone(),
                        body: rewrite_csr_probes(resolve_tbl, specs, body),
                        span: *s,
                    },
                    other => other.clone(),
                })
                .collect(),
            Box::new(rewrite_csr_probes(resolve_tbl, specs, b)),
            *sp,
        ),
        Term::If {
            cond,
            then,
            els,
            cond_attrs,
            then_attrs,
            else_attrs,
            span,
        } => Term::If {
            cond: Box::new(rewrite_csr_probes(resolve_tbl, specs, cond)),
            then: Box::new(rewrite_csr_probes(resolve_tbl, specs, then)),
            els: Box::new(rewrite_csr_probes(resolve_tbl, specs, els)),
            cond_attrs: cond_attrs.clone(),
            then_attrs: then_attrs.clone(),
            else_attrs: else_attrs.clone(),
            span: *span,
        },
        Term::Case(scrut, alts, sp) => Term::Case(
            Box::new(rewrite_csr_probes(resolve_tbl, specs, scrut)),
            alts.iter()
                .map(|a| match a {
                    Alt::Arm(arm) => Alt::Arm(AltArm {
                        attrs: arm.attrs.clone(),
                        pat: arm.pat.clone(),
                        guard: arm
                            .guard
                            .as_ref()
                            .map(|g| rewrite_csr_probes(resolve_tbl, specs, g)),
                        guard_attrs: arm.guard_attrs.clone(),
                        body: rewrite_csr_probes(resolve_tbl, specs, &arm.body),
                        span: arm.span,
                    }),
                    other => other.clone(),
                })
                .collect(),
            *sp,
        ),
        Term::Tuple(xs, sp) => Term::Tuple(
            xs.iter()
                .map(|x| rewrite_csr_probes(resolve_tbl, specs, x))
                .collect(),
            *sp,
        ),
        Term::List(xs, sp) => Term::List(
            xs.iter()
                .map(|x| rewrite_csr_probes(resolve_tbl, specs, x))
                .collect(),
            *sp,
        ),
        Term::Do {
            provider,
            stmts,
            span,
        } => Term::Do {
            provider: provider.clone(),
            stmts: stmts
                .iter()
                .map(|s| match s {
                    DoStmt::Bind {
                        pat,
                        term: t,
                        fallible,
                        span: bsp,
                    } => DoStmt::Bind {
                        pat: pat.clone(),
                        term: rewrite_csr_probes(resolve_tbl, specs, t),
                        fallible: *fallible,
                        span: *bsp,
                    },
                    DoStmt::Expr { term: t, span: esp } => DoStmt::Expr {
                        term: rewrite_csr_probes(resolve_tbl, specs, t),
                        span: *esp,
                    },
                    other => other.clone(),
                })
                .collect(),
            span: *span,
        },
        _ => term.clone(),
    }
}

#[crate::grows_stack]
fn term_uses_alias(alias: &str, term: &Term) -> bool {
    match term {
        Term::Var(vp) => vp.quals.first().is_some_and(|q| q.text == alias),
        Term::Con(cp) => cp.segments.first().is_some_and(|s| s.text == alias),
        Term::App(f, args, _) => {
            term_uses_alias(alias, f) || args.iter().any(|a| term_uses_alias(alias, a))
        }
        Term::Lam(_, b, _)
        | Term::Ann(b, _, _)
        | Term::Neg(b, _)
        | Term::Proj(b, _, _)
        | Term::TypeApp(b, _, _) => term_uses_alias(alias, b),
        Term::Let(ds, b, _) | Term::Letrec(ds, b, _) => {
            ds.iter().any(|ld| match ld {
                LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } => term_uses_alias(alias, body),
                LocalDecl::Sig { .. } => false,
            }) || term_uses_alias(alias, b)
        }
        Term::If { cond, then, els, .. } => {
            term_uses_alias(alias, cond)
                || term_uses_alias(alias, then)
                || term_uses_alias(alias, els)
        }
        Term::Case(scrut, alts, _) => {
            term_uses_alias(alias, scrut)
                || alts
                    .iter()
                    .any(|a| a.as_arm().is_some_and(|arm| term_uses_alias(alias, &arm.body)))
        }
        Term::Tuple(xs, _) | Term::List(xs, _) => xs.iter().any(|x| term_uses_alias(alias, x)),
        Term::Record { con, spread, fields, .. } => {
            con.as_ref()
                .is_some_and(|cp| cp.segments.first().is_some_and(|s| s.text == alias))
                || spread.as_ref().is_some_and(|s| term_uses_alias(alias, s))
                || fields.iter().any(|fi| match fi {
                    RecordFieldInit::Field { value: Some(v), .. } => term_uses_alias(alias, v),
                    _ => false,
                })
        }
        Term::Do { stmts, .. } => stmts.iter().any(|s| match s {
            DoStmt::Bind { term: t, .. }
            | DoStmt::Using { term: t, .. }
            | DoStmt::Expr { term: t, .. } => term_uses_alias(alias, t),
            DoStmt::Let { decls, .. } => decls.iter().any(|ld| match ld {
                LocalDecl::Eq { body, .. }
                | LocalDecl::Bind { body, .. }
                | LocalDecl::Lazy { body, .. } => term_uses_alias(alias, body),
                LocalDecl::Sig { .. } => false,
            }),
            _ => false,
        }),
        _ => false,
    }
}

fn decl_uses_alias(alias: &str, d: &Decl) -> bool {
    match d {
        Decl::Equation { eq, .. } => {
            term_uses_alias(alias, &eq.body)
                || eq.locals.iter().any(|ld| match ld {
                    LocalDecl::Eq { body, .. }
                    | LocalDecl::Bind { body, .. }
                    | LocalDecl::Lazy { body, .. } => term_uses_alias(alias, body),
                    LocalDecl::Sig { .. } => false,
                })
        }
        Decl::Instance(inst) => inst.methods.iter().any(|eq| term_uses_alias(alias, &eq.body)),
        Decl::Attributed { inner, .. } => decl_uses_alias(alias, inner),
        _ => false,
    }
}

fn ensure_rel_helper_imports(m: &mut Module) {
    let sp = m.span;
    let helpers = [
        ("data/query", "__cinch_rel_q"),
        ("data/table", "__cinch_rel_t"),
        ("data/array", "__cinch_rel_arr"),
        ("data/bytes", "__cinch_rel_b"),
        ("meta/attr", "__cinch_rel_a"),
        ("data/reflect", "__cinch_rel_r"),
    ];
    let mut new_imports = Vec::new();
    for (mod_path, alias) in helpers {
        if m.name.text == mod_path {
            continue;
        }
        let used = m.decls.iter().any(|d| decl_uses_alias(alias, d));
        let already = m
            .imports
            .iter()
            .any(|imp| imp.alias.as_ref().is_some_and(|a| a.text == alias));
        if used && !already {
            let imp = Import {
                path: ModPath {
                    segments: mod_path.split('/').map(|s| Name::new(s, sp)).collect(),
                },
                alias: Some(Name::new(alias, sp)),
                args: Vec::new(),
                members: Vec::new(),
                hidden: Vec::new(),
                span: sp,
            };
            m.imports.push(imp.clone());
            new_imports.push(Decl::Import(imp));
        }
    }
    if !new_imports.is_empty() {
        new_imports.append(&mut m.decls);
        m.decls = new_imports;
    }
}

// ---------------------------------------------------------------------------
// 8. Public Orchestrator: `transform_user_modules`
// ---------------------------------------------------------------------------

#[crate::grows_stack]
pub fn transform_user_modules(modules: &mut [Module], scx: &StagingCx) -> Result<()> {
    // 1. Discover all top-level `Table` bindings, `TypedAttrDef`s, pure functions & `query` defs.
    let mut tables: Vec<TableDefInfo> = Vec::new();
    let mut attr_defs: Vec<TypedAttrDef> = Vec::new();
    let mut fn_defs: HashMap<String, Vec<Equation>> = HashMap::new();
    let mut all_qdefs: Vec<QueryDefInfo> = Vec::new();

    for m in modules.iter() {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let mut sigs = HashMap::new();
        collect_mod_sigs(&m.decls, &mut sigs);
        discover_mod_tables(&m.name.text, &sigs, &m.decls, &mut tables, &mut attr_defs);
        all_qdefs.extend(collect_module_query_defs(m));

        for d in &m.decls {
            let mut inner = d;
            while let Decl::Attributed { inner: sub, .. } = inner {
                inner = sub;
            }
            if let Decl::Equation { modifier, eq } = inner {
                if modifier.as_ref().is_none_or(|md| md.text != "query") {
                    let key = format!("{}/{}", m.name.text, eq.name.text);
                    fn_defs.entry(key).or_default().push((**eq).clone());
                }
            }
        }
    }

    let qdef_map: HashMap<String, QueryDefInfo> = all_qdefs
        .iter()
        .map(|q| (q.key.clone(), q.clone()))
        .collect();
    let mod_scopes: HashMap<String, HashMap<String, String>> = modules
        .iter()
        .map(|m| (m.name.text.clone(), build_mod_table_scope(m, &tables)))
        .collect();

    // 2. Initialize compile-time relational store (`meta/tables/*` + `table/from-json` + `table/from-list`).
    let mut store: BTreeMap<String, Vec<RelVal>> = BTreeMap::new();
    populate_meta_reflection(modules, &mut store);

    for td in &tables {
        match &td.kind {
            TableKind::FromJson(rel_path) => {
                let rows = load_json_table_rows(scx, &td.mod_name, rel_path, td.span)?;
                store.insert(td.key.clone(), rows);
            }
            TableKind::FromList(list_e) => {
                let mut ecx = EvalCtx {
                    store: &store,
                    mod_scopes: &mod_scopes,
                    fn_defs: &fn_defs,
                    query_defs: &qdef_map,
                    query_memo: HashMap::new(),
                    query_active: HashSet::new(),
                };
                let rows = coerce_val_to_rows(ecx.eval(16_000, &td.mod_name, &[], list_e));
                store.insert(td.key.clone(), rows);
            }
            _ => {
                store.entry(td.key.clone()).or_default();
            }
        }
    }

    // 3. Harvest, validate (`AttrTarget`), parse, witness, strip & evaluate typed attributes.
    let attr_keys: HashSet<String> = attr_defs.iter().map(|a| a.key.clone()).collect();
    let mut site_attrs: Vec<SiteAttr> = Vec::new();
    if !attr_keys.is_empty() {
        for m in modules.iter_mut() {
            if is_stdlib_rel_mod(&m.name.text) {
                continue;
            }
            let mname = m.name.text.clone();
            let empty_scope = HashMap::new();
            let scope = mod_scopes.get(&mname).unwrap_or(&empty_scope);
            drain_matching_attrs(
                &mname,
                scope,
                &attr_keys,
                &mut m.inner_attrs,
                "OnModule",
                &mname,
                None,
                &mut site_attrs,
            );
            drain_matching_attrs(
                &mname,
                scope,
                &attr_keys,
                &mut m.attrs,
                "OnModule",
                &mname,
                None,
                &mut site_attrs,
            );
            for d in &mut m.decls {
                harvest_decl_typed_attrs(&mname, scope, &attr_keys, d, &mut site_attrs);
            }
        }
    }

    let mut witnesses_by_mod: HashMap<String, Vec<Decl>> = HashMap::new();
    let default_fixities = FixityTable::default();
    for (idx, site) in site_attrs.iter().enumerate() {
        let Some(scope) = mod_scopes.get(&site.mod_name) else {
            continue;
        };
        let Some(tkey) = resolve_in_scope(scope, &site.raw_name) else {
            continue;
        };
        let Some(tad) = attr_defs.iter().find(|a| a.key == tkey) else {
            continue;
        };
        if !tad.targets.is_empty() && !tad.targets.iter().any(|t| t == site.site_kind) {
            return Err(Error::at(
                site.span,
                format!(
                    "attribute `#[{}]` cannot attach to `{}` (allowed targets: {})",
                    site.raw_name,
                    site.site_kind,
                    tad.targets.join(", ")
                ),
            ));
        }
        let fixities = scx.fixities.get(&site.mod_name).unwrap_or(&default_fixities);
        let payload_term =
            parse_attr_payload_term(site.span, tad, site.args.as_deref(), fixities)?;
        let wname = format!("__cinch_attr_chk_{idx}");
        let chk_call = mk_app(
            mk_var(Some("__cinch_rel_a"), "check-payload", site.span),
            vec![
                mk_var_from_slash(&site.raw_name, site.span),
                payload_term.clone(),
            ],
            site.span,
        );
        witnesses_by_mod
            .entry(site.mod_name.clone())
            .or_default()
            .extend(mk_unit_witness_decls(site.span, &wname, chk_call));

        let mut ecx = EvalCtx {
            store: &store,
            mod_scopes: &mod_scopes,
            fn_defs: &fn_defs,
            query_defs: &qdef_map,
            query_memo: HashMap::new(),
            query_active: HashSet::new(),
        };
        let val_rv = ecx.eval(16_000, &site.mod_name, &[], &payload_term);
        let mem_rv = match &site.member {
            Some(ms) => RelVal::Option(Some(Box::new(RelVal::Str(ms.clone())))),
            None => RelVal::Option(None),
        };
        let row_rv = RelVal::Record {
            con: Some("__cinch_rel_a/Attached".into()),
            fields: vec![
                ("target".into(), RelVal::Sym(site.target_sym.clone())),
                ("module".into(), RelVal::ModPath(site.mod_name.clone())),
                (
                    "span".into(),
                    RelVal::SpanVal(site.span.line() as u64, site.span.col() as u64),
                ),
                ("member".into(), mem_rv),
                ("value".into(), val_rv),
            ],
        };
        push_unique_val(store.entry(tkey).or_default(), row_rv);
    }

    // 4. Collect & validate `meta insert` declarations (`E-META-TARGET` + `check-insert-types`).
    let mut inserts: Vec<MetaInsertInfo> = Vec::new();
    for m in modules.iter() {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let Some(scope) = mod_scopes.get(&m.name.text) else {
            continue;
        };
        for d in &m.decls {
            let mut inner = d;
            while let Decl::Attributed { inner: sub, .. } = inner {
                inner = sub;
            }
            if let Decl::Meta(MetaDecl::Insert { table, rows, span }) = inner {
                let tkey = match table {
                    Term::Var(vp) => resolve_in_scope(scope, &var_path_string(vp)),
                    Term::Con(cp) => resolve_in_scope(scope, &con_path_string(cp)),
                    _ => None,
                };
                inserts.push(MetaInsertInfo {
                    mod_name: m.name.text.clone(),
                    span: *span,
                    tbl_term: table.clone(),
                    tbl_key: tkey,
                    rows_term: rows.clone(),
                });
            }
        }
    }

    for (idx, mi) in inserts.iter().enumerate() {
        if mi.tbl_key.is_none() {
            return Err(Error::at(
                mi.span,
                "E-META-TARGET: `meta insert` target must name a static top-level `Table Open` binding",
            ));
        }
        let wname = format!("__cinch_ins_chk_{idx}");
        let chk_call = mk_app(
            q_helper("check-insert-types", mi.span),
            vec![mi.tbl_term.clone(), mi.rows_term.clone()],
            mi.span,
        );
        witnesses_by_mod
            .entry(mi.mod_name.clone())
            .or_default()
            .extend(mk_unit_witness_decls(mi.span, &wname, chk_call));
    }

    // Also emit typecheck witnesses for original `Table` initializers (so `Checker` verifies
    // phantom mode `Table Open` vs `Table Closed` and `open-keyed` key projections).
    for (idx, td) in tables.iter().enumerate() {
        if let Some(sig_ty) = &td.sig {
            let wname = format!("__cinch_tbl_init_chk_{idx}");
            witnesses_by_mod
                .entry(td.mod_name.clone())
                .or_default()
                .extend(vec![
                    Decl::ValueSig {
                        name: Name::new(&wname, td.span),
                        modifier: None,
                        ty: sig_ty.clone(),
                        span: td.span,
                    },
                    Decl::Equation {
                        modifier: None,
                        eq: Arc::new(Equation {
                            attrs: Vec::new(),
                            name: Name::new(&wname, td.span),
                            pats: Vec::new(),
                            guard: None,
                            body: td.orig_rhs.clone(),
                            locals: Vec::new(),
                            span: td.span,
                        }),
                    },
                ]);
        }
    }

    // 5. Build compile-time stratification graph (`E-META-STRATIFY`) & run strata to fixpoint.
    let q_keys: HashSet<String> = all_qdefs.iter().map(|q| q.key.clone()).collect();
    let resolve_meta_node = |mname: &str, raw: &str| -> Option<String> {
        if let Some(sc) = mod_scopes.get(mname) {
            if let Some(tk) = resolve_in_scope(sc, raw) {
                return Some(tk);
            }
        }
        let cand_q = format!("{mname}/{raw}");
        if q_keys.contains(raw) {
            Some(raw.to_string())
        } else if q_keys.contains(&cand_q) {
            Some(cand_q)
        } else {
            None
        }
    };

    let mut meta_edges: Vec<RelEdge> = Vec::new();
    for mi in &inserts {
        if let Some(tk) = &mi.tbl_key {
            let res = |raw: &str| resolve_meta_node(&mi.mod_name, raw);
            extract_rel_edges(tk, &res, Polarity::Pos, "meta insert", &mi.rows_term, &mut meta_edges);
        }
    }
    for td in &tables {
        if let TableKind::Close(src_e) = &td.kind {
            let res = |raw: &str| resolve_meta_node(&td.mod_name, raw);
            extract_rel_edges(&td.key, &res, Polarity::Pos, "table/close", src_e, &mut meta_edges);
        }
    }
    for qd in &all_qdefs {
        let res = |raw: &str| resolve_meta_node(&qd.mod_name, raw);
        extract_rel_edges(&qd.key, &res, Polarity::Pos, "query", &qd.body, &mut meta_edges);
    }

    let mut meta_nodes: Vec<String> = tables.iter().map(|t| t.key.clone()).collect();
    meta_nodes.extend(all_qdefs.iter().map(|q| q.key.clone()));
    meta_nodes.extend(inserts.iter().filter_map(|mi| mi.tbl_key.clone()));
    let meta_sccs = stratify_graph(&meta_nodes, &meta_edges);
    let meta_only_sccs: Vec<RelScc> = meta_sccs
        .iter()
        .filter(|scc| scc.nodes.iter().any(|n| !q_keys.contains(n)))
        .cloned()
        .collect();
    check_stratification("E-META-STRATIFY", &meta_only_sccs, &meta_edges)?;

    let is_insertable = |tk: &str| -> bool {
        if let Some(ex) = tk.strip_prefix("meta/tables/") {
            return matches!(
                ex,
                "diagnostics"
                    | "type-decls"
                    | "instance-decls"
                    | "value-decls"
                    | "hide-symbols"
                    | "allow-lints"
                    | "deny-lints"
                    | "tests"
                    | "artifacts"
                    | "open-variants"
            );
        }
        tables
            .iter()
            .find(|td| td.key == tk)
            .is_none_or(|td| td.is_open)
    };

    for scc in &meta_sccs {
        let scc_set: HashSet<&str> = scc.nodes.iter().map(String::as_str).collect();
        for round in 1..=META_ROUND_LIMIT {
            let mut growth_site = None;
            for mi in &inserts {
                let Some(tk) = &mi.tbl_key else { continue };
                if !scc_set.contains(tk.as_str()) || !is_insertable(tk) {
                    continue;
                }
                let rows = {
                    let mut ecx = EvalCtx {
                        store: &store,
                        mod_scopes: &mod_scopes,
                        fn_defs: &fn_defs,
                        query_defs: &qdef_map,
                        query_memo: HashMap::new(),
                        query_active: HashSet::new(),
                    };
                    coerce_val_to_rows(ecx.eval(24_000, &mi.mod_name, &[], &mi.rows_term))
                };
                let bucket = store.entry(tk.clone()).or_default();
                for r in rows {
                    if push_unique_val(bucket, r) {
                        growth_site = Some(mi.span);
                    }
                }
            }
            for td in &tables {
                if !scc_set.contains(td.key.as_str()) {
                    continue;
                }
                if let TableKind::Close(src_e) = &td.kind {
                    let rows = {
                        let mut ecx = EvalCtx {
                            store: &store,
                            mod_scopes: &mod_scopes,
                            fn_defs: &fn_defs,
                            query_defs: &qdef_map,
                            query_memo: HashMap::new(),
                            query_active: HashSet::new(),
                        };
                        coerce_val_to_rows(ecx.eval(24_000, &td.mod_name, &[], src_e))
                    };
                    let bucket = store.entry(td.key.clone()).or_default();
                    for r in rows {
                        if push_unique_val(bucket, r) {
                            growth_site = Some(td.span);
                        }
                    }
                }
            }
            let Some(site) = growth_site else { break };
            if round == META_ROUND_LIMIT {
                return Err(Error::at(
                    site,
                    format!(
                        "E-META-CONVERGENCE: {} still growing after {META_ROUND_LIMIT} rounds",
                        scc.nodes.join(", ")
                    ),
                ));
            }
        }
    }

    // 6. Check `table/open-keyed` duplicate-key conflicts (`E-META-CONFLICT`) & `diagnostics`.
    for td in &tables {
        if let TableKind::OpenKeyed(key_e) = &td.kind {
            let rows = store.get(&td.key).cloned().unwrap_or_default();
            let mut ecx = EvalCtx {
                store: &store,
                mod_scopes: &mod_scopes,
                fn_defs: &fn_defs,
                query_defs: &qdef_map,
                query_memo: HashMap::new(),
                query_active: HashSet::new(),
            };
            let kfn = ecx.eval(16_000, &td.mod_name, &[], key_e);
            let mut seen: Vec<(RelVal, RelVal)> = Vec::new();
            for r in rows {
                let kv = ecx.apply_val(8_000, &td.mod_name, kfn.clone(), r.clone());
                if let Some((_, prev_r)) = seen.iter().find(|(sk, _)| sk == &kv) {
                    if prev_r != &r {
                        return Err(Error::at(
                            td.span,
                            format!(
                                "E-META-CONFLICT: conflicting rows for key `{}` in keyed open table `{}`",
                                render_rel_val(&kv),
                                td.name
                            ),
                        ));
                    }
                } else {
                    seen.push((kv, r));
                }
            }
        }
    }

    if let Some(diags) = store.get(&canon_meta_table("diagnostics")) {
        for drow in diags {
            if let RelVal::Record { fields, .. } = drow {
                let is_err = fields
                    .iter()
                    .find(|(k, _)| k == "severity")
                    .is_none_or(|(_, v)| match v {
                        RelVal::Con(c, _) => last_seg(c) == "Error",
                        RelVal::Str(s) => s.eq_ignore_ascii_case("error"),
                        _ => true,
                    });
                if is_err {
                    let msg = fields
                        .iter()
                        .find_map(|(k, v)| match (k.as_str(), v) {
                            ("message", RelVal::Str(s)) => Some(s.clone()),
                            _ => None,
                        })
                        .unwrap_or_else(|| "compile-time diagnostic error".into());
                    let sp = fields
                        .iter()
                        .find_map(|(k, v)| match (k.as_str(), v) {
                            ("span", RelVal::SpanVal(l, c)) => {
                                Some(Span::new(*l as u32, *c as u32))
                            }
                            _ => None,
                        })
                        .unwrap_or_else(|| Span::new(1, 1));
                    return Err(Error::at(sp, msg));
                }
            }
        }
    }

    // Splice any declarations emitted into `meta/tables/{type-decls,instance-decls,value-decls}`.
    let mut spliced_by_mod: HashMap<String, Vec<Decl>> = HashMap::new();
    for sink in ["type-decls", "instance-decls", "value-decls"] {
        if let Some(rows) = store.get(&canon_meta_table(sink)) {
            for r in rows {
                if let RelVal::Record { fields, .. } = r {
                    let target_mod = fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
                        ("target-module" | "target_module" | "module", RelVal::ModPath(p) | RelVal::Str(p)) => {
                            Some(p.clone())
                        }
                        _ => None,
                    });
                    let decls_val = fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
                        ("decls" | "decl" | "instance-decl", RelVal::DeclsAst(ds)) => {
                            Some(ds.clone())
                        }
                        _ => None,
                    });
                    if let (Some(tm), Some(ds)) = (target_mod, decls_val) {
                        spliced_by_mod.entry(tm).or_default().extend(ds);
                    }
                }
            }
        }
    }

    // 7. Stratify (`E-QUERY-STRATIFY`) & lower runtime `query` functions (top-level & local).
    let mut q_lowered: HashMap<String, (Vec<Pat>, Term)> = HashMap::new();
    if !all_qdefs.is_empty() {
        let all_qkeys: Vec<String> = all_qdefs.iter().map(|q| q.key.clone()).collect();
        let mut q_edges = Vec::new();
        for q in &all_qdefs {
            let resolve_q = |raw: &str| -> Option<String> {
                let local = format!("{}/{raw}", q.mod_name);
                if all_qkeys.iter().any(|k| k == raw) {
                    Some(raw.to_string())
                } else if all_qkeys.iter().any(|k| k == &local) {
                    Some(local)
                } else {
                    None
                }
            };
            extract_rel_edges(&q.key, &resolve_q, Polarity::Pos, "query", &q.body, &mut q_edges);
        }
        let q_sccs = stratify_graph(&all_qkeys, &q_edges);
        check_stratification("E-QUERY-STRATIFY", &q_sccs, &q_edges)?;
        for scc in &q_sccs {
            let members: Vec<&QueryDefInfo> = scc
                .nodes
                .iter()
                .filter_map(|k| all_qdefs.iter().find(|q| &q.key == k))
                .collect();
            match members.as_slice() {
                [single] => {
                    q_lowered.insert(single.key.clone(), lower_single_query_def(single));
                }
                [qa, qb] => {
                    let (ca, cb) = lower_mutual_pair(qa, qb);
                    q_lowered.insert(qa.key.clone(), ca);
                    q_lowered.insert(qb.key.clone(), cb);
                }
                many => {
                    for q in many {
                        q_lowered.insert(q.key.clone(), lower_single_query_def(q));
                    }
                }
            }
        }
    }

    for m in modules.iter_mut() {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let mname = m.name.text.clone();
        let mut emitted_qkeys: HashSet<String> = HashSet::new();
        let mut new_decls = Vec::with_capacity(m.decls.len());
        for d in m.decls.drain(..) {
            match d {
                Decl::Meta(MetaDecl::Insert { .. }) => {
                    // Stripped after compile-time evaluation and witness generation.
                }
                Decl::ValueSig {
                    name,
                    modifier,
                    ty,
                    span,
                } => {
                    let mod1 = modifier.filter(|md| md.text != "query");
                    new_decls.push(Decl::ValueSig {
                        name,
                        modifier: mod1,
                        ty,
                        span,
                    });
                }
                Decl::Equation { modifier, eq } => {
                    let qkey = format!("{mname}/{}", eq.name.text);
                    if let Some((lpats, lbody)) = q_lowered.get(&qkey) {
                        if emitted_qkeys.insert(qkey) {
                            let lbody1 = lower_term_local_queries(lbody)?;
                            new_decls.push(Decl::Equation {
                                modifier: None,
                                eq: Arc::new(Equation {
                                    attrs: eq.attrs.clone(),
                                    name: eq.name.clone(),
                                    pats: lpats.clone(),
                                    guard: None,
                                    body: lbody1,
                                    locals: Vec::new(),
                                    span: eq.span,
                                }),
                            });
                        }
                    } else {
                        let locals1 = lower_local_decls(&eq.locals)?;
                        let body1 = optimize_rel_term(true, &lower_term_local_queries(&eq.body)?);
                        let mod1 = modifier.filter(|md| md.text != "query");
                        new_decls.push(Decl::Equation {
                            modifier: mod1,
                            eq: Arc::new(Equation {
                                attrs: eq.attrs.clone(),
                                name: eq.name.clone(),
                                pats: eq.pats.clone(),
                                guard: eq.guard.clone(),
                                body: body1,
                                locals: locals1,
                                span: eq.span,
                            }),
                        });
                    }
                }
                other => new_decls.push(other),
            }
        }
        m.decls = new_decls;
    }

    // 8. Discover projected columns across lowered modules, precompute `.rodata` `XIDT` CSR
    //    hash-index slabs, reify `Table` bindings, and fuse `by-csr` / `one-by-csr`!
    let (rec_schemas, rec_fsets) = collect_rec_schemas(modules);
    let mut proj_cols: Vec<(String, String)> = Vec::new();
    for td in &tables {
        if let TableKind::OpenKeyed(key_e) = &td.kind {
            if let Some(col) = extract_field_getter(key_e) {
                let pair = (td.key.clone(), col);
                if !proj_cols.contains(&pair) {
                    proj_cols.push(pair);
                }
            }
        }
    }
    for m in modules.iter() {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let Some(sc) = mod_scopes.get(&m.name.text) else {
            continue;
        };
        let res = |raw: &str| resolve_in_scope(sc, raw);
        for d in &m.decls {
            if let Decl::Equation { eq, .. } = d {
                collect_indexed_columns(&res, &eq.body, &mut proj_cols);
                for ld in &eq.locals {
                    if let LocalDecl::Eq { body, .. }
                    | LocalDecl::Bind { body, .. }
                    | LocalDecl::Lazy { body, .. } = ld
                    {
                        collect_indexed_columns(&res, body, &mut proj_cols);
                    }
                }
            }
        }
    }

    let mut rodata_map: HashMap<String, Term> = HashMap::new();
    let mut csr_specs: Vec<IndexedTableSpec> = Vec::new();
    for td in &tables {
        let rows = store.get(&td.key).cloned().unwrap_or_default();
        let sp = td.span;
        let mut row_terms = Vec::with_capacity(rows.len());
        let mut all_ok = true;
        for r in &rows {
            if let Some(rt) = reify_rel_val(sp, &td.mod_name, td.row_ty.as_ref(), &rec_fsets, r) {
                row_terms.push(rt);
            } else {
                all_ok = false;
                break;
            }
        }
        if !all_ok {
            continue;
        }
        let rec_fields: Vec<(String, Type)> = match &td.row_ty {
            Some(Type::Con(cp, _)) => {
                let rn = con_path_string(cp);
                rec_schemas
                    .get(&format!("{}/{rn}", td.mod_name))
                    .or_else(|| rec_schemas.get(&rn))
                    .cloned()
                    .unwrap_or_default()
            }
            _ => Vec::new(),
        };

        let mut idx_pairs = Vec::new();
        let mut csr_cols = Vec::new();
        for (tk, col) in &proj_cols {
            if tk != &td.key {
                continue;
            }
            let col_ty = rec_fields.iter().find(|(c, _)| c == col).map(|(_, t)| t);
            let Some(sc) = infer_col_scalar(col_ty, &rows, col) else {
                continue;
            };
            let Some(slab) = encode_xidt_slab(col, sc, &rows) else {
                continue;
            };
            idx_pairs.push(Term::Tuple(
                vec![Term::Str(col.clone(), sp), bytes_to_rodata_term(sp, &slab)],
                sp,
            ));
            csr_cols.push((col.clone(), sc));
        }

        let arr_e = mk_app(
            mk_var(Some("__cinch_rel_arr"), "from-list", sp),
            vec![Term::List(row_terms, sp)],
            sp,
        );
        let rodata_e = mk_app(
            t_helper("from-rodata", sp),
            vec![arr_e, Term::List(idx_pairs, sp)],
            sp,
        );
        rodata_map.insert(td.key.clone(), rodata_e);
        if !csr_cols.is_empty() {
            csr_specs.push(IndexedTableSpec {
                tbl_key: td.key.clone(),
                cols: csr_cols,
            });
        }
    }

    // 9. Rewrite table RHSs to `.rodata` terms, fuse `by-csr` / `one-by-csr`, splice generated
    //    declarations + witnesses, and ensure hygienic `__cinch_rel_*` helper imports!
    for m in modules.iter_mut() {
        if is_stdlib_rel_mod(&m.name.text) {
            continue;
        }
        let mname = m.name.text.clone();
        let empty_sc = HashMap::new();
        let sc = mod_scopes.get(&mname).unwrap_or(&empty_sc);
        let res = |raw: &str| resolve_in_scope(sc, raw);

        for d in &mut m.decls {
            let mut target = d;
            while let Decl::Attributed { inner: sub, .. } = target {
                target = sub;
            }
            if let Decl::Equation { eq, .. } = target {
                let tkey = format!("{mname}/{}", eq.name.text);
                let eq_mut = Arc::make_mut(eq);
                if let Some(ro_rhs) = rodata_map.get(&tkey) {
                    eq_mut.body = ro_rhs.clone();
                } else {
                    eq_mut.body = rewrite_csr_probes(&res, &csr_specs, &eq_mut.body);
                    for ld in &mut eq_mut.locals {
                        match ld {
                            LocalDecl::Eq { body, .. }
                            | LocalDecl::Bind { body, .. }
                            | LocalDecl::Lazy { body, .. } => {
                                *body = rewrite_csr_probes(&res, &csr_specs, body);
                            }
                            LocalDecl::Sig { .. } => {}
                        }
                    }
                }
            }
        }

        if let Some(spliced) = spliced_by_mod.remove(&mname) {
            m.decls.extend(spliced);
        }
        if let Some(wits) = witnesses_by_mod.remove(&mname) {
            m.decls.extend(wits);
        }
        ensure_rel_helper_imports(m);
    }

    Ok(())
}
