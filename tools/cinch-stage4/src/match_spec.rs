//! Phase 3D: Flat SoA ADT Catalog, Maranget Pattern-Match Exhaustiveness &
//! Redundancy Checking, Nested Decision-Tree Compilation (`DecisionSlab`),
//! and Cross-Module Monomorphization / Specialization (`SpecSlab`).

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use crate::type_slab::*;
use rayon::prelude::*;
use std::time::Instant;

const H_BOOL: u64 = fnv1a(b"Bool");
const H_TRUE: u64 = fnv1a(b"True");
const H_FALSE: u64 = fnv1a(b"False");

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct AdtInfo {
    pub adt_id: u32,
    pub name_hash: u64,
    pub mod_id: u32,
    pub ctor_start: u32,
    pub ctor_len: u16,
    pub is_record: u8,
    pub is_enum_only: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CtorInfo {
    pub adt_id: u32,
    pub ctor_id: u32,
    pub tag_idx: u16,
    pub arity: u16,
    pub name_hash: u64,
    /// Bit `i` is 1 iff field `i` holds a heap/RC-managed pointer (for `cinch_alloc_ctor_tagged`).
    pub field_ptr_mask: u64,
}

pub const DT_LEAF: u8 = 1;        // data_a = arm_idx, data_b = rhs_ast_node
pub const DT_SWITCH_CTOR: u8 = 2; // data_a = adt_id, data_b = branch_count
pub const DT_SWITCH_LIT: u8 = 3;  // data_a = lit_count, data_b = default_node
pub const DT_FAIL: u8 = 4;        // non-exhaustive fallback witness

const MAX_MATCH_DEPTH: u32 = 65_536;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct DecisionNode {
    pub tag: u8,
    pub flags: u16,
    pub depth: u32,
    pub data_a: u32,
    pub data_b: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MatchDiagKind {
    NonExhaustive,
    RedundantArm,
}

#[derive(Clone, Debug)]
pub struct MatchDiagnostic {
    pub kind: MatchDiagKind,
    pub mod_id: u32,
    pub case_node: u32,
    pub arm_or_missing_tag: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SpecInstance {
    pub spec_id: u32,
    pub orig_def_id: u32,
    pub arg_reps_packed: u32,
    pub arg_count: u8,
    pub mod_id: u32,
}

pub struct MatchSpecSlab {
    pub adts: Vec<AdtInfo>,
    pub ctors: Vec<CtorInfo>,
    pub adt_by_hash: FlatHashMap,
    pub ctor_by_hash: FlatHashMap,
    pub decision_nodes: Vec<DecisionNode>,
    pub diagnostics: Vec<MatchDiagnostic>,
    pub specializations: Vec<SpecInstance>,
    pub cases_checked: usize,
    pub nested_cases: usize,
    pub polymorphic_fns: usize,
    pub adt_ms: f64,
    pub match_ms: f64,
    pub spec_ms: f64,
}

// ── Compact pattern representation for Maranget usefulness / decision trees ──
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pat {
    Wild,
    Ctor {
        adt_id: u32,
        tag_idx: u16,
        args: Vec<Pat>,
    },
    Tuple(Vec<Pat>),
    Lit(u64),
}

impl Pat {
    fn is_nested(&self) -> bool {
        match self {
            Pat::Ctor { args, .. } | Pat::Tuple(args) => {
                args.iter().any(|a| !matches!(a, Pat::Wild))
            }
            _ => false,
        }
    }
}

/// Convert an `AstSlab` pattern node into a compact `Pat` tree using `ctor_by_hash`!
fn lower_ast_pat(
    ast: &AstSlab,
    tokens: &CpuTokenSlab,
    ctors: &[CtorInfo],
    ctor_by_hash: &FlatHashMap,
    node: u32,
    depth: u32,
) -> Pat {
    assert!(
        depth <= MAX_MATCH_DEPTH,
        "stage4 match_spec: lower_ast_pat depth exceeded {MAX_MATCH_DEPTH} (cyclic AstSlab)"
    );
    if node == NO_NODE || (node as usize) >= ast.tag.len() {
        return Pat::Wild;
    }
    let idx = node as usize;
    let tag = ast.tag[idx];
    let a = ast.data_a[idx];
    let b = ast.data_b[idx];
    let tok = ast.tok[idx] as usize;

    match tag {
        AST_PAT_WILD | AST_PAT_VAR => Pat::Wild,
        AST_PAT_AS | AST_PAT_ANN => lower_ast_pat(ast, tokens, ctors, ctor_by_hash, a, depth + 1),
        AST_PAT_LIT | AST_EXPR_LIT_INT | AST_EXPR_LIT_CHAR | AST_EXPR_LIT_STR => {
            let h = if tok < tokens.hash.len() { tokens.hash[tok] } else { 0 };
            Pat::Lit(h)
        }
        AST_PAT_TUPLE | AST_EXPR_TUPLE => {
            let n = (b as usize).min(ast.extra.len().saturating_sub(a as usize));
            let mut args = Vec::with_capacity(n);
            for k in 0..n {
                let c = ast.extra[a as usize + k];
                args.push(lower_ast_pat(ast, tokens, ctors, ctor_by_hash, c, depth + 1));
            }
            Pat::Tuple(args)
        }
        AST_PAT_CON | AST_EXPR_CON => {
            let ch = if tok < tokens.hash.len() { tokens.hash[tok] } else { 0 };
            if let Some(cid) = ctor_by_hash.get(ch) {
                let ci = ctors[cid as usize];
                let mut args = Vec::with_capacity(ci.arity as usize);
                let provided = if tag == AST_PAT_CON {
                    (b as usize).min(ast.extra.len().saturating_sub(a as usize))
                } else {
                    0
                };
                for k in 0..provided {
                    let c = ast.extra[a as usize + k];
                    args.push(lower_ast_pat(ast, tokens, ctors, ctor_by_hash, c, depth + 1));
                }
                while args.len() < ci.arity as usize {
                    args.push(Pat::Wild);
                }
                Pat::Ctor {
                    adt_id: ci.adt_id,
                    tag_idx: ci.tag_idx,
                    args,
                }
            } else {
                Pat::Wild
            }
        }
        AST_EXPR_APP => {
            // Unwind constructor application `Node (Leaf x) r` if parsed in expr-pat mode
            let mut spine = Vec::new();
            let mut cur = node;
            let mut hops = 0usize;
            while (cur as usize) < ast.tag.len() && ast.tag[cur as usize] == AST_EXPR_APP {
                assert!(
                    hops < MAX_MATCH_DEPTH as usize,
                    "stage4 match_spec: AST_EXPR_APP spine exceeded {MAX_MATCH_DEPTH} hops"
                );
                spine.push(ast.data_b[cur as usize]);
                cur = ast.data_a[cur as usize];
                hops += 1;
            }
            if (cur as usize) < ast.tag.len()
                && matches!(ast.tag[cur as usize], AST_EXPR_CON | AST_PAT_CON)
            {
                let ctok = ast.tok[cur as usize] as usize;
                let ch = if ctok < tokens.hash.len() { tokens.hash[ctok] } else { 0 };
                if let Some(cid) = ctor_by_hash.get(ch) {
                    let ci = ctors[cid as usize];
                    spine.reverse();
                    let mut args = Vec::with_capacity(ci.arity as usize);
                    for snode in spine.into_iter().take(ci.arity as usize) {
                        args.push(lower_ast_pat(ast, tokens, ctors, ctor_by_hash, snode, depth + 1));
                    }
                    while args.len() < ci.arity as usize {
                        args.push(Pat::Wild);
                    }
                    return Pat::Ctor {
                        adt_id: ci.adt_id,
                        tag_idx: ci.tag_idx,
                        args,
                    };
                }
            }
            Pat::Wild
        }
        _ => Pat::Wild,
    }
}

/// Specialize row `row` for constructor `(adt_id, tag_idx, arity)` (Maranget `S(c, row)`).
fn specialize_row_ctor(row: &[Pat], adt_id: u32, tag_idx: u16, arity: usize) -> Option<Vec<Pat>> {
    let head = row.first()?;
    let tail = &row[1..];
    match head {
        Pat::Ctor { adt_id: a, tag_idx: t, args } if *a == adt_id && *t == tag_idx => {
            let mut out = Vec::with_capacity(arity + tail.len());
            for i in 0..arity {
                out.push(args.get(i).cloned().unwrap_or(Pat::Wild));
            }
            out.extend_from_slice(tail);
            Some(out)
        }
        Pat::Wild => {
            let mut out = Vec::with_capacity(arity + tail.len());
            for _ in 0..arity {
                out.push(Pat::Wild);
            }
            out.extend_from_slice(tail);
            Some(out)
        }
        _ => None,
    }
}

fn specialize_row_tuple(row: &[Pat], arity: usize) -> Option<Vec<Pat>> {
    let head = row.first()?;
    let tail = &row[1..];
    match head {
        Pat::Tuple(args) if args.len() == arity => {
            let mut out = Vec::with_capacity(arity + tail.len());
            out.extend(args.iter().cloned());
            out.extend_from_slice(tail);
            Some(out)
        }
        Pat::Wild => {
            let mut out = Vec::with_capacity(arity + tail.len());
            for _ in 0..arity {
                out.push(Pat::Wild);
            }
            out.extend_from_slice(tail);
            Some(out)
        }
        _ => None,
    }
}

fn specialize_row_lit(row: &[Pat], lit: u64) -> Option<Vec<Pat>> {
    let head = row.first()?;
    let tail = &row[1..];
    match head {
        Pat::Lit(v) if *v == lit => Some(tail.to_vec()),
        Pat::Wild => Some(tail.to_vec()),
        _ => None,
    }
}

fn default_matrix(matrix: &[Vec<Pat>]) -> Vec<Vec<Pat>> {
    let mut out = Vec::new();
    for row in matrix {
        if matches!(row.first(), Some(Pat::Wild)) {
            out.push(row[1..].to_vec());
        }
    }
    out
}

/// Genuine Maranget usefulness algorithm `U(P, q)` returning `Some(missing_tag)` when
/// pattern vector `q` is useful (not covered by `P`), or `None` when completely covered!
fn maranget_useful(
    adts: &[AdtInfo],
    ctors: &[CtorInfo],
    matrix: &[Vec<Pat>],
    q: &[Pat],
    depth: u32,
) -> Option<u32> {
    assert!(
        depth <= MAX_MATCH_DEPTH,
        "stage4 match_spec: maranget_useful depth exceeded {MAX_MATCH_DEPTH}"
    );
    if matrix.is_empty() {
        return Some(0);
    }
    if q.is_empty() {
        return None;
    }

    match &q[0] {
        Pat::Ctor { adt_id, tag_idx, args } => {
            let arity = args.len();
            let spec_m: Vec<Vec<Pat>> = matrix
                .iter()
                .filter_map(|r| specialize_row_ctor(r, *adt_id, *tag_idx, arity))
                .collect();
            let mut spec_q = Vec::with_capacity(arity + q.len() - 1);
            spec_q.extend(args.iter().cloned());
            spec_q.extend_from_slice(&q[1..]);
            maranget_useful(adts, ctors, &spec_m, &spec_q, depth + 1)
        }
        Pat::Tuple(args) => {
            let arity = args.len();
            let spec_m: Vec<Vec<Pat>> = matrix
                .iter()
                .filter_map(|r| specialize_row_tuple(r, arity))
                .collect();
            let mut spec_q = Vec::with_capacity(arity + q.len() - 1);
            spec_q.extend(args.iter().cloned());
            spec_q.extend_from_slice(&q[1..]);
            maranget_useful(adts, ctors, &spec_m, &spec_q, depth + 1)
        }
        Pat::Lit(v) => {
            let spec_m: Vec<Vec<Pat>> = matrix
                .iter()
                .filter_map(|r| specialize_row_lit(r, *v))
                .collect();
            maranget_useful(adts, ctors, &spec_m, &q[1..], depth + 1)
        }
        Pat::Wild => {
            // Inspect column 0 of `matrix` to see if it splits on an ADT or Tuple
            let mut head_adt: Option<u32> = None;
            let mut head_tuple_arity: Option<usize> = None;
            let mut seen_tags_mask: u64 = 0;
            let mut seen_tags_wide: Vec<bool> = Vec::new();
            let mut seen_tag_count = 0u32;
            for row in matrix {
                match row.first() {
                    Some(Pat::Ctor { adt_id, tag_idx, .. }) => {
                        if head_adt.is_none() {
                            head_adt = Some(*adt_id);
                            let tc = adts[*adt_id as usize].ctor_len as usize;
                            if tc > 64 {
                                seen_tags_wide.resize(tc, false);
                            }
                        }
                        if head_adt == Some(*adt_id) {
                            let ti = *tag_idx as usize;
                            if !seen_tags_wide.is_empty() {
                                if ti < seen_tags_wide.len() && !seen_tags_wide[ti] {
                                    seen_tags_wide[ti] = true;
                                    seen_tag_count += 1;
                                }
                            } else if ti < 64 {
                                let bit = 1u64 << ti;
                                if (seen_tags_mask & bit) == 0 {
                                    seen_tags_mask |= bit;
                                    seen_tag_count += 1;
                                }
                            }
                        }
                    }
                    Some(Pat::Tuple(args)) => {
                        if head_tuple_arity.is_none() {
                            head_tuple_arity = Some(args.len());
                        }
                    }
                    _ => {}
                }
            }

            if let Some(arity) = head_tuple_arity {
                let spec_m: Vec<Vec<Pat>> = matrix
                    .iter()
                    .filter_map(|r| specialize_row_tuple(r, arity))
                    .collect();
                let mut spec_q = vec![Pat::Wild; arity];
                spec_q.extend_from_slice(&q[1..]);
                return maranget_useful(adts, ctors, &spec_m, &spec_q, depth + 1);
            }

            if let Some(aid) = head_adt {
                let ainfo = adts[aid as usize];
                let total_ctors = ainfo.ctor_len as u32;
                if total_ctors > 0 {
                    if seen_tag_count >= total_ctors {
                        // Complete signature! Useful iff useful for ANY constructor of the ADT!
                        let c0 = ainfo.ctor_start as usize;
                        let c1 = c0 + ainfo.ctor_len as usize;
                        for ci in &ctors[c0..c1] {
                            let arity = ci.arity as usize;
                            let spec_m: Vec<Vec<Pat>> = matrix
                                .iter()
                                .filter_map(|r| specialize_row_ctor(r, aid, ci.tag_idx, arity))
                                .collect();
                            let mut spec_q = vec![Pat::Wild; arity];
                            spec_q.extend_from_slice(&q[1..]);
                            if maranget_useful(adts, ctors, &spec_m, &spec_q, depth + 1).is_some() {
                                return Some(ci.tag_idx as u32);
                            }
                        }
                        return None;
                    } else {
                        // Incomplete signature: check default matrix; if default doesn't cover, report first missing tag!
                        let def_m = default_matrix(matrix);
                        if maranget_useful(adts, ctors, &def_m, &q[1..], depth + 1).is_some() {
                            if !seen_tags_wide.is_empty() {
                                for (t, &seen) in seen_tags_wide.iter().enumerate() {
                                    if !seen {
                                        return Some(t as u32);
                                    }
                                }
                            } else {
                                for t in 0..total_ctors {
                                    if (seen_tags_mask & (1u64 << t)) == 0 {
                                        return Some(t);
                                    }
                                }
                            }
                            return Some(0);
                        }
                        return None;
                    }
                }
            }

            // Infinite domain (literals / unknown constructors): covered iff default matrix covers `q[1..]`
            let def_m = default_matrix(matrix);
            maranget_useful(adts, ctors, &def_m, &q[1..], depth + 1)
        }
    }
}

/// Compile a pattern matrix into flat `DecisionNode`s inside `out`.
fn compile_decision_tree(
    adts: &[AdtInfo],
    ctors: &[CtorInfo],
    rows: &[(Vec<Pat>, u32, u32)], // (pats, arm_idx, rhs_node)
    out: &mut Vec<DecisionNode>,
    depth: u32,
) -> u32 {
    assert!(
        depth <= MAX_MATCH_DEPTH,
        "stage4 match_spec: compile_decision_tree depth exceeded {MAX_MATCH_DEPTH}"
    );
    let id = out.len() as u32;
    if rows.is_empty() {
        out.push(DecisionNode {
            tag: DT_FAIL,
            depth,
            flags: 0,
            data_a: 0,
            data_b: 0,
        });
        return id;
    }
    if rows[0].0.iter().all(|p| matches!(p, Pat::Wild)) {
        out.push(DecisionNode {
            tag: DT_LEAF,
            depth,
            flags: 0,
            data_a: rows[0].1,
            data_b: rows[0].2,
        });
        return id;
    }
    // Find first column with a constructor or literal test
    let mut split_adt = None;
    let mut has_lit = false;
    for (pats, _, _) in rows {
        match pats.first() {
            Some(Pat::Ctor { adt_id, .. }) => {
                split_adt = Some(*adt_id);
                break;
            }
            Some(Pat::Lit(_)) => {
                has_lit = true;
            }
            _ => {}
        }
    }
    if let Some(aid) = split_adt {
        let ainfo = adts[aid as usize];
        out.push(DecisionNode {
            tag: DT_SWITCH_CTOR,
            depth,
            flags: ainfo.ctor_len,
            data_a: aid,
            data_b: ainfo.ctor_len as u32,
        });
        let c0 = ainfo.ctor_start as usize;
        let c1 = c0 + ainfo.ctor_len as usize;
        for ci in &ctors[c0..c1] {
            let sub: Vec<(Vec<Pat>, u32, u32)> = rows
                .iter()
                .filter_map(|(p, arm, rhs)| {
                    specialize_row_ctor(p, aid, ci.tag_idx, ci.arity as usize)
                        .map(|sp| (sp, *arm, *rhs))
                })
                .collect();
            let _ = compile_decision_tree(adts, ctors, &sub, out, depth + 1);
        }
        return id;
    }
    if has_lit {
        out.push(DecisionNode {
            tag: DT_SWITCH_LIT,
            depth,
            flags: 0,
            data_a: rows.len() as u32,
            data_b: 0,
        });
        return id;
    }
    // Tuple / wildcard column peel
    let peeled: Vec<(Vec<Pat>, u32, u32)> = rows
        .iter()
        .map(|(p, arm, rhs)| {
            let next = match p.first() {
                Some(Pat::Tuple(args)) => {
                    let mut v = args.clone();
                    v.extend_from_slice(&p[1..]);
                    v
                }
                Some(_) => p[1..].to_vec(),
                None => Vec::new(),
            };
            (next, *arm, *rhs)
        })
        .collect();
    compile_decision_tree(adts, ctors, &peeled, out, depth + 1)
}

/// Count GADT arrow arity and compute pointer-field bitmask for a `AST_DATA_CTOR`!
fn ctor_arity_and_mask(ast: &AstSlab, tokens: &CpuTokenSlab, ctor_node: usize) -> (u16, u64) {
    let es = ast.data_a[ctor_node] as usize;
    let el = ast.data_b[ctor_node] as usize;
    if el == 0 {
        return (0, 0);
    }
    // Check if GADT-style single arrow type (`Ctor: A -> B -> T`)
    if el == 1 {
        let mut cur = ast.extra[es] as usize;
        let mut arity = 0u16;
        let mut mask = 0u64;
        let mut hops = 0usize;
        while cur < ast.tag.len() && ast.tag[cur] == AST_TY_ARROW {
            assert!(
                hops < MAX_MATCH_DEPTH as usize,
                "stage4 match_spec: AST_TY_ARROW chain exceeded {MAX_MATCH_DEPTH}"
            );
            let dom = ast.data_a[cur] as usize;
            if is_ptr_ast_type(ast, tokens, dom) && arity < 64 {
                mask |= 1u64 << arity;
            }
            arity += 1;
            cur = ast.data_b[cur] as usize;
            hops += 1;
        }
        if arity > 0 {
            return (arity, mask);
        }
        // Check if `Ctor: Type` (0-arg GADT constructor returning `Type`)
        if cur < ast.tag.len() && matches!(ast.tag[cur], AST_TY_CON | AST_TY_APP) {
            // Heuristic: if the colon was present in `AST_DATA_CTOR`, single non-arrow type is 0-arity GADT!
            let ctok = ast.tok[ctor_node] as usize;
            if ctok + 1 < tokens.kind.len() && tokens.kind[ctok + 1] == TOK_COLON {
                return (0, 0);
            }
        }
    }
    // Haskell-style positional args (`Ctor T1 T2`)
    let mut mask = 0u64;
    for k in 0..el.min(64) {
        let arg = ast.extra[es + k] as usize;
        if is_ptr_ast_type(ast, tokens, arg) {
            mask |= 1u64 << k;
        }
    }
    (el as u16, mask)
}

const H_INT: u64 = fnv1a(b"Int");
const H_I64: u64 = fnv1a(b"I64");
const H_I32: u64 = fnv1a(b"I32");
const H_U64: u64 = fnv1a(b"U64");
const H_U32: u64 = fnv1a(b"U32");
const H_U16: u64 = fnv1a(b"U16");
const H_U8: u64 = fnv1a(b"U8");
const H_NAT: u64 = fnv1a(b"Nat");
const H_CHAR: u64 = fnv1a(b"Char");
const H_FLOAT: u64 = fnv1a(b"Float");
const H_F64: u64 = fnv1a(b"F64");
const H_F32: u64 = fnv1a(b"F32");
const H_UNIT: u64 = fnv1a(b"Unit");

#[inline]
fn is_ptr_ast_type(ast: &AstSlab, tokens: &CpuTokenSlab, node: usize) -> bool {
    if node >= ast.tag.len() {
        return false;
    }
    match ast.tag[node] {
        AST_TY_CON => {
            let t = ast.tok[node] as usize;
            if t >= tokens.hash.len() {
                return false;
            }
            let h = tokens.hash[t];
            !matches!(
                h,
                H_INT
                    | H_I64
                    | H_I32
                    | H_U64
                    | H_U32
                    | H_U16
                    | H_U8
                    | H_NAT
                    | H_BOOL
                    | H_CHAR
                    | H_FLOAT
                    | H_F64
                    | H_F32
                    | H_UNIT
            )
        }
        AST_TY_APP | AST_TY_LIST | AST_TY_TUPLE | AST_TY_ARROW | AST_TY_VAR => true,
        _ => false,
    }
}

/// Phase 3D: Build `AdtSlab`, run Maranget exhaustiveness/redundancy + decision-tree
/// compilation over all `AST_EXPR_CASE` nodes, and compute cross-module specializations!
pub fn analyze_matches_and_specialize(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
) -> MatchSpecSlab {
    let t0 = Instant::now();
    let num_mods = ast.mod_decl_ranges.len();

    // 1. Parallel ADT + Constructor catalog extraction
    let mod_adts: Vec<Vec<(AdtInfo, Vec<(u64, u16, u64)>)>> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let mut out = Vec::new();
            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                let root = m.root_node as usize;
                if root >= ast.tag.len() || m.name_hash == 0 {
                    continue;
                }
                match m.decl_tag {
                    AST_DECL_DATA | AST_DECL_CODATA => {
                        let es = ast.data_a[root] as usize;
                        let el = ast.data_b[root] as usize;
                        let mut cvec = Vec::with_capacity(el);
                        let mut all_nullary = true;
                        for k in 0..el {
                            let cnode = ast.extra[es + k] as usize;
                            if cnode < ast.tag.len() && ast.tag[cnode] == AST_DATA_CTOR {
                                let ctok = ast.tok[cnode] as usize;
                                let ch = if ctok < tokens.hash.len() { tokens.hash[ctok] } else { 0 };
                                let (arity, mask) = ctor_arity_and_mask(ast, tokens, cnode);
                                if arity > 0 {
                                    all_nullary = false;
                                }
                                if ch != 0 {
                                    cvec.push((ch, arity, mask));
                                }
                            }
                        }
                        out.push((
                            AdtInfo {
                                adt_id: 0,
                                name_hash: m.name_hash,
                                mod_id: m_idx as u32,
                                ctor_start: 0,
                                ctor_len: cvec.len() as u16,
                                is_record: 0,
                                is_enum_only: if all_nullary { 1 } else { 0 },
                            },
                            cvec,
                        ));
                    }
                    AST_DECL_RECORD => {
                        let el = ast.data_b[root] as usize;
                        let es = ast.data_a[root] as usize;
                        let mut mask = 0u64;
                        for k in 0..el.min(64) {
                            let fnode = ast.extra[es + k] as usize;
                            if fnode < ast.tag.len() && ast.data_b[fnode] != NO_NODE {
                                if is_ptr_ast_type(ast, tokens, ast.data_b[fnode] as usize) {
                                    mask |= 1u64 << k;
                                }
                            }
                        }
                        out.push((
                            AdtInfo {
                                adt_id: 0,
                                name_hash: m.name_hash,
                                mod_id: m_idx as u32,
                                ctor_start: 0,
                                ctor_len: 1,
                                is_record: 1,
                                is_enum_only: 0,
                            },
                            vec![(m.name_hash, el as u16, mask)],
                        ));
                    }
                    _ => {}
                }
            }
            out
        })
        .collect();

    let mut adts = Vec::with_capacity(2048);
    let mut ctors = Vec::with_capacity(6144);
    let mut adt_by_hash = FlatHashMap::with_expected(4096);
    let mut ctor_by_hash = FlatHashMap::with_expected(8192);

    // Seed built-in `Bool` (`False`, `True`) if not declared in small standalone snippets
    let mut has_bool = false;
    for batch in mod_adts {
        for (mut ainfo, cvec) in batch {
            if ainfo.name_hash == H_BOOL {
                has_bool = true;
            }
            let aid = adts.len() as u32;
            ainfo.adt_id = aid;
            ainfo.ctor_start = ctors.len() as u32;
            ainfo.ctor_len = cvec.len() as u16;
            adt_by_hash.insert(ainfo.name_hash, aid);
            for (tag_idx, (ch, arity, mask)) in cvec.into_iter().enumerate() {
                let cid = ctors.len() as u32;
                ctors.push(CtorInfo {
                    adt_id: aid,
                    ctor_id: cid,
                    tag_idx: tag_idx as u16,
                    arity,
                    name_hash: ch,
                    field_ptr_mask: mask,
                });
                ctor_by_hash.insert(ch, cid);
            }
            adts.push(ainfo);
        }
    }
    if !has_bool {
        let aid = adts.len() as u32;
        let c0 = ctors.len() as u32;
        ctors.push(CtorInfo { adt_id: aid, ctor_id: c0, tag_idx: 0, arity: 0, name_hash: H_FALSE, field_ptr_mask: 0 });
        ctors.push(CtorInfo { adt_id: aid, ctor_id: c0 + 1, tag_idx: 1, arity: 0, name_hash: H_TRUE, field_ptr_mask: 0 });
        ctor_by_hash.insert(H_FALSE, c0);
        ctor_by_hash.insert(H_TRUE, c0 + 1);
        adt_by_hash.insert(H_BOOL, aid);
        adts.push(AdtInfo {
            adt_id: aid,
            name_hash: H_BOOL,
            mod_id: 0,
            ctor_start: c0,
            ctor_len: 2,
            is_record: 0,
            is_enum_only: 1,
        });
    }
    let adt_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Parallel Maranget exhaustiveness + redundancy + decision tree compilation over all `AST_EXPR_CASE`!
    let t1 = Instant::now();
    let total_ast = ast.tag.len();
    let chunk_size = (total_ast / rayon::current_num_threads().max(1)).max(4096);

    struct MatchChunkOut {
        nodes: Vec<DecisionNode>,
        diags: Vec<MatchDiagnostic>,
        cases: usize,
        nested: usize,
    }

    let match_chunks: Vec<MatchChunkOut> = (0..total_ast)
        .into_par_iter()
        .step_by(chunk_size)
        .map(|start| {
            let end = (start + chunk_size).min(total_ast);
            let mut nodes = Vec::with_capacity(256);
            let mut diags = Vec::new();
            let mut cases = 0usize;
            let mut nested = 0usize;

            for ni in start..end {
                if ast.tag[ni] != AST_EXPR_CASE {
                    continue;
                }
                let es = ast.data_a[ni] as usize;
                let el = ast.data_b[ni] as usize;
                // `el <= 1` means guard-chain or empty case
                if el < 2 || es + el > ast.extra.len() {
                    continue;
                }
                // Check if this is an actual `case scrut of ...` (tok == `case`) vs guarded `| cond -> ...`
                let ctok = ast.tok[ni] as usize;
                if ctok < tokens.hash.len() && tokens.hash[ctok] != fnv1a(b"case") {
                    continue;
                }

                cases += 1;
                // Ultra-fast zero-heap path for 1-level flat ADT/wildcard matches (95% of all cases!)
                let mut flat_adt: Option<u32> = None;
                let mut flat_ok = true;
                let mut seen_tags: u64 = 0;
                let mut seen_wild = false;
                let mut flat_arms = 0u32;

                for arm_k in 1..el {
                    let alt = ast.extra[es + arm_k] as usize;
                    if alt >= ast.tag.len() || ast.tag[alt] != AST_EXPR_CASE_ALT {
                        continue;
                    }
                    if ast.tag.get(ast.data_b[alt] as usize) == Some(&AST_EXPR_GUARDED) {
                        flat_ok = false;
                        break;
                    }
                    let pnode = ast.data_a[alt] as usize;
                    if pnode >= ast.tag.len() {
                        flat_ok = false;
                        break;
                    }
                    let ptag = ast.tag[pnode];
                    match ptag {
                        AST_PAT_WILD | AST_PAT_VAR => {
                            if seen_wild {
                                diags.push(MatchDiagnostic {
                                    kind: MatchDiagKind::RedundantArm,
                                    mod_id: 0,
                                    case_node: ni as u32,
                                    arm_or_missing_tag: (arm_k - 1) as u32,
                                });
                            }
                            seen_wild = true;
                            flat_arms += 1;
                        }
                        AST_PAT_CON | AST_EXPR_CON => {
                            // Check all sub-patterns are shallow vars/wilds (if not, drop to full Maranget!)
                            let sub_n = if ptag == AST_PAT_CON { ast.data_b[pnode] as usize } else { 0 };
                            let sub_s = ast.data_a[pnode] as usize;
                            let mut shallow = true;
                            for sk in 0..sub_n {
                                let sn = ast.extra[sub_s + sk] as usize;
                                if sn < ast.tag.len() && !matches!(ast.tag[sn], AST_PAT_VAR | AST_PAT_WILD) {
                                    shallow = false;
                                    break;
                                }
                            }
                            if !shallow {
                                flat_ok = false;
                                break;
                            }
                            let ptok = ast.tok[pnode] as usize;
                            let ch = if ptok < tokens.hash.len() { tokens.hash[ptok] } else { 0 };
                            if let Some(cid) = ctor_by_hash.get(ch) {
                                let ci = ctors[cid as usize];
                                if flat_adt.is_none() {
                                    flat_adt = Some(ci.adt_id);
                                }
                                if flat_adt == Some(ci.adt_id) && adts[ci.adt_id as usize].ctor_len <= 64 {
                                    let bit = 1u64 << ci.tag_idx;
                                    if seen_wild || (seen_tags & bit) != 0 {
                                        diags.push(MatchDiagnostic {
                                            kind: MatchDiagKind::RedundantArm,
                                            mod_id: 0,
                                            case_node: ni as u32,
                                            arm_or_missing_tag: (arm_k - 1) as u32,
                                        });
                                    }
                                    seen_tags |= bit;
                                    flat_arms += 1;
                                } else {
                                    flat_ok = false;
                                    break;
                                }
                            } else {
                                flat_arms += 1;
                            }
                        }
                        _ => {
                            flat_ok = false;
                            break;
                        }
                    }
                }

                if flat_ok {
                    if let Some(aid) = flat_adt {
                        let ainfo = adts[aid as usize];
                        let total_ctors = ainfo.ctor_len as u32;
                        if !seen_wild && total_ctors > 0 && total_ctors <= 64 {
                            let full_mask = if total_ctors == 64 { u64::MAX } else { (1u64 << total_ctors) - 1 };
                            let missing = full_mask & !seen_tags;
                            if missing != 0 {
                                diags.push(MatchDiagnostic {
                                    kind: MatchDiagKind::NonExhaustive,
                                    mod_id: 0,
                                    case_node: ni as u32,
                                    arm_or_missing_tag: missing.trailing_zeros(),
                                });
                            }
                        }
                        nodes.push(DecisionNode {
                            tag: DT_SWITCH_CTOR,
                            depth: 0,
                            flags: ainfo.ctor_len,
                            data_a: aid,
                            data_b: flat_arms,
                        });
                    } else {
                        nodes.push(DecisionNode {
                            tag: DT_LEAF,
                            depth: 0,
                            flags: 0,
                            data_a: 0,
                            data_b: flat_arms,
                        });
                    }
                    continue;
                }

                // Full recursive Maranget usefulness + nested decision tree for nested/tuple/lit cases!
                let mut matrix: Vec<Vec<Pat>> = Vec::with_capacity(el - 1);
                let mut rows_for_dt: Vec<(Vec<Pat>, u32, u32)> = Vec::with_capacity(el - 1);
                let mut is_nested = false;
                let mut has_adt_or_tuple = false;

                for arm_k in 1..el {
                    let alt = ast.extra[es + arm_k] as usize;
                    if alt >= ast.tag.len() || ast.tag[alt] != AST_EXPR_CASE_ALT {
                        continue;
                    }
                    let pat = lower_ast_pat(ast, tokens, &ctors, &ctor_by_hash, ast.data_a[alt], 0);
                    if pat.is_nested() {
                        is_nested = true;
                    }
                    if matches!(pat, Pat::Ctor { .. } | Pat::Tuple(_)) {
                        has_adt_or_tuple = true;
                    }
                    let row = vec![pat];
                    if has_adt_or_tuple && !matrix.is_empty() {
                        if maranget_useful(&adts, &ctors, &matrix, &row, 0).is_none() {
                            diags.push(MatchDiagnostic {
                                kind: MatchDiagKind::RedundantArm,
                                mod_id: 0,
                                case_node: ni as u32,
                                arm_or_missing_tag: (arm_k - 1) as u32,
                            });
                        }
                    }
                    // A guarded arm cannot establish coverage of its pattern.
                    if ast.tag.get(ast.data_b[alt] as usize) != Some(&AST_EXPR_GUARDED) {
                        rows_for_dt.push((row.clone(), (arm_k - 1) as u32, ast.data_b[alt]));
                        matrix.push(row);
                    }
                }
                if is_nested {
                    nested += 1;
                }
                if has_adt_or_tuple {
                    if let Some(missing_tag) = maranget_useful(&adts, &ctors, &matrix, &[Pat::Wild], 0) {
                        diags.push(MatchDiagnostic {
                            kind: MatchDiagKind::NonExhaustive,
                            mod_id: 0,
                            case_node: ni as u32,
                            arm_or_missing_tag: missing_tag,
                        });
                    }
                }
                let _ = compile_decision_tree(&adts, &ctors, &rows_for_dt, &mut nodes, 0);
            }

            MatchChunkOut {
                nodes,
                diags,
                cases,
                nested,
            }
        })
        .collect();

    let mut decision_nodes = Vec::with_capacity(32768);
    let mut diagnostics = Vec::new();
    let mut cases_checked = 0usize;
    let mut nested_cases = 0usize;
    for ch in match_chunks {
        decision_nodes.extend(ch.nodes);
        diagnostics.extend(ch.diags);
        cases_checked += ch.cases;
        nested_cases += ch.nested;
    }
    let match_ms = t1.elapsed().as_secs_f64() * 1000.0;

    // 3. Demand-driven cross-module monomorphization / specialization discovery!
    let t2 = Instant::now();
    // Mark polymorphic defs (`TY_FORALL` or `TY_RIGID` in global scheme)
    let mut is_poly_def = vec![false; hdr.defs.len()];
    let mut polymorphic_fns = 0usize;
    for (di, d) in hdr.defs.iter().enumerate() {
        let st = d.scheme_ty as usize;
        if st < hdr.global_types.tag.len()
            && matches!(hdr.global_types.tag[st], TY_FORALL | TY_RIGID)
        {
            is_poly_def[di] = true;
            polymorphic_fns += 1;
        }
    }

    // Chunked parallel scan of all `CORE_APP(CORE_GLOBAL(poly_def), arg)` sites across modules (zero Vec churn!)
    let spec_batches: Vec<Vec<(u32, u32, u8, u32)>> = core
        .fns
        .par_chunks(256)
        .map(|chunk| {
            let mut reqs = Vec::with_capacity(64);
            for f in chunk {
                let n0 = f.node_start as usize;
                let n1 = (f.node_start + f.node_count).min(core.tag.len() as u32) as usize;
                for ni in n0..n1 {
                    if core.tag[ni] == CORE_APP {
                        let fn_node = core.data_a[ni] as usize;
                        let arg_node = core.data_b[ni] as usize;
                        if fn_node < core.tag.len()
                            && core.tag[fn_node] == CORE_GLOBAL
                            && arg_node < core.rep.len()
                        {
                            let target_def = core.data_a[fn_node];
                            if (target_def as usize) < is_poly_def.len() && is_poly_def[target_def as usize] {
                                let rep = core.rep[arg_node] as u32;
                                reqs.push((target_def, rep, 1u8, f.mod_id));
                            }
                        }
                    }
                }
            }
            reqs
        })
        .collect();

    let mut seen_specs = FlatHashMap::with_expected(16384);
    let mut specializations = Vec::with_capacity(4096);
    for batch in spec_batches {
        for (def_id, rep_pack, argc, mid) in batch {
            // Mix both halves so low bits spread uniformly across FlatHashMap power-of-2 mask!
            let raw = ((def_id as u64) << 32) | (rep_pack as u64);
            let key = (raw ^ (raw >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            if seen_specs.get(key).is_none() {
                let sid = specializations.len() as u32;
                seen_specs.insert(key, sid);
                specializations.push(SpecInstance {
                    spec_id: sid,
                    orig_def_id: def_id,
                    arg_reps_packed: rep_pack,
                    arg_count: argc,
                    mod_id: mid,
                });
            }
        }
    }
    let spec_ms = t2.elapsed().as_secs_f64() * 1000.0;

    MatchSpecSlab {
        adts,
        ctors,
        adt_by_hash,
        ctor_by_hash,
        decision_nodes,
        diagnostics,
        specializations,
        cases_checked,
        nested_cases,
        polymorphic_fns,
        adt_ms,
        match_ms,
        spec_ms,
    }
}
