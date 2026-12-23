//! Phase 3: Single-process 18-core pipelined Header-First Resolver, Bidirectional HM +
//! Ownership/Effect Checker, and Flat `CoreSlab` Lowering.
//!
//! Shatters the 27-level stdlib module DAG barrier into TWO global barriers:
//! - Wave 0: Parallel header indexing & `GlobalTypeSlab` lowering across all 524 modules
//!   into immutable flat open-addressed hash tables (`FlatHashMap`, 0 `String` lookups!).
//! - Wave 1: All ~28,496 function/value bodies checked and lowered to flat SoA `CoreSlab`
//!   simultaneously across 18 CPU cores using reusable thread-local `LocalCellStore`s!

mod byte_literals;

use crate::ast_slab::*;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::runtime_abi::{is_identity_cast_fn, lookup_prim_fn, lookup_rt_intrinsic};
use crate::slab::SourceSlab;
use crate::type_slab::*;
use rayon::prelude::*;
use std::time::Instant;

/// Decode one escape, including its leading backslash, and return the
/// number of source bytes consumed. Literals share the same scalar rules.
pub(crate) fn decode_escape(input: &[u8]) -> Option<(char, usize)> {
    let tail = input.strip_prefix(b"\\")?;
    let ch = match *tail.first()? {
        b'n' => '\n',
        b'r' => '\r',
        b't' => '\t',
        b'0' => '\0',
        b'u' => {
            let digits = tail.strip_prefix(b"u{")?;
            let end = digits.iter().position(|&b| b == b'}')?;
            let hex = std::str::from_utf8(&digits[..end]).ok()?;
            let scalar = u32::from_str_radix(hex, 16).ok()?;
            return Some((char::from_u32(scalar)?, end + 4));
        }
        byte => char::from(byte),
    };
    Some((ch, 2))
}


// ── Precomputed primitive type & operator hashes ────────────────────────────
const H_TY_INT: u64 = fnv1a(b"Int");
const H_TY_I64: u64 = fnv1a(b"I64");
const H_TY_I32: u64 = fnv1a(b"I32");
const H_TY_I128: u64 = fnv1a(b"I128");
const H_TY_U128: u64 = fnv1a(b"U128");
const H_TY_U64: u64 = fnv1a(b"U64");
const H_TY_U32: u64 = fnv1a(b"U32");
const H_TY_U16: u64 = fnv1a(b"U16");
const H_TY_BYTES: u64 = fnv1a(b"Bytes");
const H_TY_U8: u64 = fnv1a(b"U8");
const H_TY_NAT: u64 = fnv1a(b"Nat");
const H_TY_FLOAT: u64 = fnv1a(b"Float");
const H_TY_F64: u64 = fnv1a(b"F64");
const H_TY_F32: u64 = fnv1a(b"F32");
const H_TY_BOOL: u64 = fnv1a(b"Bool");
const H_TY_CHAR: u64 = fnv1a(b"Char");
const H_TY_STRING: u64 = fnv1a(b"String");
const H_TY_STR: u64 = fnv1a(b"Str");
const H_TY_UNIT: u64 = fnv1a(b"Unit");
const H_TY_PTR: u64 = fnv1a(b"Ptr");
const H_TY_IO: u64 = fnv1a(b"IO");

const H_OP_ADD: u64 = fnv1a(b"+");
const H_OP_SUB: u64 = fnv1a(b"-");
const H_OP_MUL: u64 = fnv1a(b"*");
const H_OP_DIV: u64 = fnv1a(b"/");
const H_OP_MOD: u64 = fnv1a(b"%");
const H_OP_EQ: u64 = fnv1a(b"==");
const H_OP_NEQ: u64 = fnv1a(b"/=");
const H_OP_LT: u64 = fnv1a(b"<");
const H_OP_LE: u64 = fnv1a(b"<=");
const H_OP_GT: u64 = fnv1a(b">");
const H_OP_GE: u64 = fnv1a(b">=");
const H_OP_AND: u64 = fnv1a(b"&&");
const H_OP_OR: u64 = fnv1a(b"||");
const H_OP_CONS: u64 = fnv1a(b"::");
const H_OP_APPEND: u64 = fnv1a(b"++");

const H_YES: u64 = fnv1a(b"Yes");
const H_NO: u64 = fnv1a(b"No");
const H_DECIDE: u64 = fnv1a(b"decide");
const H_NONZERO: u64 = fnv1a(b"NonZero");
const H_TRUE: u64 = fnv1a(b"True");
const H_FALSE: u64 = fnv1a(b"False");

/// Ultra-fast flat open-addressed linear-probing map from 64-bit FNV-1a hash -> u32 DefId.
/// Zero SipHash overhead, cache-line contiguous, immutable after Wave 0!
#[derive(Clone)]
pub struct FlatHashMap {
    keys: Vec<u64>,
    vals: Vec<u32>,
    mask: usize,
}

impl FlatHashMap {
    pub fn with_expected(n: usize) -> Self {
        let cap = (n.saturating_mul(2).max(8)).next_power_of_two();
        Self {
            keys: vec![0u64; cap],
            vals: vec![u32::MAX; cap],
            mask: cap - 1,
        }
    }

    #[inline(always)]
    pub fn insert(&mut self, mut key: u64, val: u32) {
        if key == 0 {
            key = 1;
        }
        let mut idx = (key as usize) & self.mask;
        loop {
            let k = unsafe { *self.keys.get_unchecked(idx) };
            if k == 0 || k == key {
                unsafe {
                    *self.keys.get_unchecked_mut(idx) = key;
                    *self.vals.get_unchecked_mut(idx) = val;
                }
                return;
            }
            idx = (idx + 1) & self.mask;
        }
    }

    #[inline(always)]
    pub fn get(&self, mut key: u64) -> Option<u32> {
        if key == 0 {
            key = 1;
        }
        let mut idx = (key as usize) & self.mask;
        loop {
            let k = unsafe { *self.keys.get_unchecked(idx) };
            if k == key {
                return Some(unsafe { *self.vals.get_unchecked(idx) });
            }
            if k == 0 {
                return None;
            }
            idx = (idx + 1) & self.mask;
        }
    }
}

#[derive(Clone, Copy)]
pub struct GlobalDefInfo {
    pub def_id: u32,
    pub mod_id: u32,
    pub decl_idx: u32,
    pub name_tok: u32,
    pub name_hash: u64,
    pub scheme_ty: u32,
    pub body_node: u32,
    pub root_node: u32,
    pub arity: u16,
    pub ctor_tag: u16,
    pub decl_tag: u8,
    pub is_ctor: u8,
}

/// A definition-site identity. A scope maps visible spellings to these,
/// so a selection rename changes neither the module nor the member.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct GlobalId {
    pub module: u32,
    pub member: u64,
}

// Sorted by spelling. Keep conflicts until lookup so a diamond reaching
// one definition succeeds while distinct definitions remain ambiguous.
type Surface = std::sync::Arc<[(u64, GlobalId)]>;

fn surface(mut names: Vec<(u64, GlobalId)>) -> Surface {
    names.sort_unstable_by_key(|&(name, id)| (name, id.module, id.member));
    names.dedup();
    names.into()
}

fn lookup(names: &[(u64, GlobalId)], name: u64) -> Option<GlobalId> {
    let i = names.partition_point(|&(h, _)| h < name);
    let &(h, id) = names.get(i)?;
    (h == name && names.get(i + 1).map(|p| p.0) != Some(h)).then_some(id)
}

struct ImportView {
    module: usize,
    alias: u64,
    bare: bool,
    selection: Option<(bool, Vec<(u64, u64)>)>,
}

impl ImportView {
    fn parse(module: usize, tokens: &CpuTokenSlab, mut pos: usize, end: usize) -> Self {
        use crate::parser::{H_AS, H_HIDING};
        use crate::slab::{TOK_QUAL_SLASH, TOK_PROJ_DOT};
        while pos + 1 < end && matches!(tokens.kind[pos], TOK_QUAL_SLASH | TOK_PROJ_DOT) {
            pos += 2;
        }
        let renamed = pos + 1 < end && tokens.hash[pos] == H_AS;
        if renamed { pos += 2; }
        let alias = tokens.hash[pos - 1];
        let hiding = pos < end && tokens.hash[pos] == H_HIDING;
        let selection = (pos < end).then(|| {
            let mut items = Vec::new();
            while pos < end {
                let name = tokens.hash[pos];
                let rename = pos + 2 < end && tokens.hash[pos + 1] == H_AS;
                if rename { pos += 2; }
                items.push((name, tokens.hash[pos]));
                pos += 1;
            }
            (hiding, items)
        });
        Self { module, alias, bare: !renamed || (selection.is_some() && !hiding), selection }
    }

    fn select(&self, names: &Surface) -> Surface {
        let Some((hiding, items)) = &self.selection else { return names.clone() };
        surface(names.iter().filter_map(|&(name, id)| {
            let selected = items.iter().find(|p| p.0 == name);
            (selected.is_some() != *hiding).then(|| (selected.map_or(name, |p| p.1), id))
        }).collect())
    }
}

#[derive(Default)]
struct Exports {
    explicit: bool,
    members: std::collections::HashSet<u64>,
    constructors: Vec<u64>,
    // Definition-site constructor names, indexed by the declaring type.
    families: std::collections::HashMap<u64, Vec<u64>>,
    modules: Vec<usize>,
    qualified: Vec<(u64, u64)>,
}

impl Exports {
    fn add(&mut self, tokens: &CpuTokenSlab, start: usize, end: usize, modules: &FlatHashMap) {
        use crate::parser::{H_MODULE, H_COMMA, H_LPAREN, H_RPAREN, H_DOTDOT};
        use crate::slab::{TOK_QUAL_SLASH, TOK_PROJ_DOT};
        self.explicit = true;
        let mut i = start;
        while i < end {
            let name = tokens.hash[i];
            i += 1;
            if name == H_MODULE {
                let mut path = 14695981039346656037u64;
                while i < end && tokens.hash[i] != H_COMMA {
                    path = (path ^ tokens.hash[i]).wrapping_mul(1099511628211);
                    i += 1;
                    if i < end && matches!(tokens.kind[i], TOK_QUAL_SLASH | TOK_PROJ_DOT) { i += 1; }
                }
                if let Some(mid) = modules.get(path) { self.modules.push(mid as usize); }
            } else if i + 1 < end && matches!(tokens.kind[i], TOK_QUAL_SLASH | TOK_PROJ_DOT) {
                self.qualified.push((name, tokens.hash[i + 1]));
                i += 2;
            } else if !matches!(name, H_COMMA | H_LPAREN | H_RPAREN | H_DOTDOT) {
                self.members.insert(name);
                if i + 2 < end && tokens.hash[i..i+3] == [H_LPAREN, H_DOTDOT, H_RPAREN] {
                    self.constructors.push(name);
                    i += 3;
                }
            }
        }
    }
}

// Propagate only changed surfaces to their direct consumers. Each edge
// can only add definition identities, including in cyclic module graphs.
fn export_surfaces(names: &[Vec<u64>], imports: &[Vec<ImportView>], exports: &[Exports]) -> Vec<Surface> {
    let mut users = vec![Vec::new(); names.len()];
    let mut pending = std::collections::VecDeque::new();
    let mut queued = vec![false; names.len()];
    let mut out: Vec<_> = names.iter().enumerate().map(|(m, local)| {
        let e = &exports[m];
        let own = surface(local.iter().filter(|h| !e.explicit || e.members.contains(h))
            .map(|&member| (member, GlobalId { module: m as u32, member })).collect());
        if !e.modules.is_empty() || !e.qualified.is_empty() || e.members.len() > own.len() {
            for view in &imports[m] { users[view.module].push(m); }
            pending.push_back(m);
            queued[m] = true;
        }
        own
    }).collect();
    while let Some(m) = pending.pop_front() {
        queued[m] = false;
        let e = &exports[m];
        let mut next = out[m].to_vec();
        for view in &imports[m] {
            let all = e.modules.contains(&view.module);
            let selected = view.select(&out[view.module]);
            for &(h, id) in selected.iter() {
                // A re-export of T (..) follows T to its defining module.
                // Only members visible through this import can travel with it.
                if view.bare && e.constructors.contains(&h) && names[m].binary_search(&h).is_err() {
                    if let Some(family) = exports[id.module as usize].families.get(&id.member) {
                        for &member in family {
                            let ctor = GlobalId { module: id.module, member };
                            if names[m].binary_search(&member).is_err()
                                && selected.binary_search_by_key(&(member, ctor.module, ctor.member),
                                    |&(name, target)| (name, target.module, target.member)).is_ok() {
                                next.push((member, ctor));
                            }
                        }
                    }
                }
                if (all || (view.bare && e.members.contains(&h)) || e.qualified.contains(&(view.alias, h)))
                    && names[m].binary_search(&h).is_err() {
                    next.push((h, id));
                }
            }
        }
        if next.len() == out[m].len() { continue; }
        let updated = surface(next);
        if updated.len() == out[m].len() { continue; }
        out[m] = updated;
        for &user in &users[m] {
            if !queued[user] {
                queued[user] = true;
                pending.push_back(user);
            }
        }
    }
    out
}

pub(crate) struct ModuleScope {
    owner: u32,
    has_imports: bool,
    visible: FlatHashMap,
    targets: Vec<GlobalId>,
    aliases: FlatHashMap,
    views: Vec<Surface>,
    prelude: Surface,
}

impl ModuleScope {
    fn bind(&mut self, spelling: u64, target: GlobalId) {
        if let Some(index) = self.visible.get(spelling) {
            if let Some(old) = self.targets.get(index as usize) {
                if old.module != self.owner && *old != target {
                    self.visible.insert(spelling, u32::MAX);
                }
            }
        } else {
            self.visible.insert(spelling, self.targets.len() as u32);
            self.targets.push(target);
        }
    }

    pub fn resolve(&self, spelling: u64) -> Option<GlobalId> {
        match self.visible.get(spelling) {
            Some(id) => self.targets.get(id as usize).copied(),
            None => lookup(&self.prelude, spelling),
        }
    }

    pub fn qualified(&self, alias: u64, member: u64) -> Option<GlobalId> {
        lookup(self.views.get(self.aliases.get(alias)? as usize)?, member)
    }
}

pub struct HeaderIndex {
    pub(crate) variant_fields: std::collections::HashMap<u32, Vec<crate::projections::Field>>,
    pub(crate) constructor_fields: std::collections::HashMap<u32, Vec<crate::projections::Field>>,
    sequence_success: std::collections::HashMap<u32, u32>,
    string_constructor: Option<u32>,
    list_map: Option<u32>,
    // Indexed by resolved definition, never by a source-level alias.
    runtime_imports: std::collections::HashMap<u32, crate::runtime_abi::RuntimeImport>,
    pub(crate) scopes: Vec<ModuleScope>,
    pub global_types: TypeSlab,
    pub defs: Vec<GlobalDefInfo>,
    pub mod_tables: Vec<FlatHashMap>,
    /// Global fallback symbol index for cross-module prelude/re-export resolution.
    pub(crate) global_syms: FlatHashMap,
    /// Record declaration and field spelling -> (zero-based slot, AST type).
    pub(crate) record_fields: std::collections::HashMap<(u32, u64), (u32, u32)>,
    // Anonymous records may share a slot only when all layouts agree.
    field_indices: FlatHashMap,
    /// Indices into `defs` of all checkable function/value definitions.
    pub fn_def_ids: Vec<u32>,
}

impl HeaderIndex {
    fn constructor(&self, family: u32, name: u64, arity: u16) -> Option<u32> {
        let ty = &self.defs[family as usize];
        let cid = self.mod_tables[ty.mod_id as usize].get(name)?;
        let info = &self.defs[cid as usize];
        (info.decl_idx == ty.decl_idx && info.is_ctor != 0 && info.arity == arity).then_some(cid)
    }

    fn option_constructors(&self, module: usize) -> Option<(u32, u32)> {
        let ty = self.resolve_global(module, fnv1a(b"Option"))?;
        Some((self.constructor(ty, fnv1a(b"None"), 0)?, self.constructor(ty, fnv1a(b"Some"), 1)?))
    }

    #[inline]
    fn definition(&self, id: GlobalId) -> Option<u32> {
        self.mod_tables[id.module as usize].get(id.member)
    }

    pub(crate) fn resolve_global(&self, module: usize, h: u64) -> Option<u32> {
        if let Some(id) = self.mod_tables[module].get(h) {
            return Some(id);
        }
        let scope = &self.scopes[module];
        if scope.visible.get(h).is_some() || !scope.prelude.is_empty() {
            return self.definition(scope.resolve(h)?);
        }
        // Import-free sources can form a single implicit package. Never
        // choose a definition by file order or bypass an import filter.
        if !scope.has_imports {
            return self.global_syms.get(h).filter(|&id| id != u32::MAX);
        }
        None
    }
}

/// Count arrow parameters in a parsed AST type (handles `forall ... => a -> b -> Ret`).
fn count_ast_type_arrows(ast: &AstSlab, node: u32) -> u16 {
    let mut node = ast.value_type(node as usize);
    let mut n: u16 = 0;
    while ast.tag.get(node) == Some(&AST_TY_ARROW) {
        n = n.checked_add(1).expect("arrow arity exceeds Core slot range");
        node = ast.value_type(ast.data_b[node] as usize);
    }
    n
}

#[inline(always)]
pub(crate) fn prim_type_from_hash(h: u64) -> Option<u32> {
    match h {
        H_TY_INT | H_TY_I64 | H_TY_I32 => Some(TID_INT),
        H_TY_U64 | H_TY_U32 | H_TY_U16 | H_TY_NAT => Some(TID_UINT),
        H_TY_U8 => Some(TID_U8),
        H_TY_BYTES => Some(TID_BYTES),
        H_TY_I128 | H_TY_U128 => Some(TID_WIDE),
        H_TY_FLOAT | H_TY_F64 | H_TY_F32 => Some(TID_FLOAT),
        H_TY_BOOL => Some(TID_BOOL),
        H_TY_CHAR => Some(TID_CHAR),
        H_TY_STRING | H_TY_STR => Some(TID_STR),
        H_TY_UNIT => Some(TID_UNIT),
        H_TY_PTR => Some(TID_PTR),
        _ => None,
    }
}

/// Resolved constructors use the declaration index across the entire slab.
/// This keeps full nominal identity in a single type lane.
struct TypeNames<'a> {
    scope: &'a ModuleScope,
    declarations: &'a [FlatHashMap],
}

impl TypeNames<'_> {
    fn declaration(&self, id: Option<GlobalId>) -> u32 {
        id.and_then(|id| self.declarations[id.module as usize].get(id.member)).unwrap_or(NO_NODE)
    }
}

/// Lower a parsed AST type subtree into the flat `TypeSlab`.
fn lower_ast_type(
    names: &TypeNames,
    ast: &AstSlab,
    tokens: &CpuTokenSlab,
    tslab: &mut TypeSlab,
    node: u32,
    depth: u32,
) -> u32 {
    if node == NO_NODE || (node as usize) >= ast.tag.len() {
        return TID_ANY;
    }
    assert!(
        depth <= 65_536,
        "stage4 check: AST type recursion exceeded 65,536 frames (cycle at AST node {node})"
    );
    let idx = node as usize;
    let tag = ast.tag[idx];
    let a = ast.data_a[idx];
    let b = ast.data_b[idx];
    let tok = ast.tok[idx];

    match tag {
        AST_TY_CON => {
            let h = if (tok as usize) < tokens.hash.len() { tokens.hash[tok as usize] } else { 0 };
            if let Some(p) = prim_type_from_hash(h) {
                return p;
            }
            let flags = if h == H_TY_IO { EFF_IO } else { 0 };
            tslab.push(TY_CON, flags, names.declaration(names.scope.resolve(h)), 0)
        }
        AST_TY_QUAL => {
            let h = if (b as usize) < tokens.hash.len() { tokens.hash[b as usize] } else { 0 };
            if let Some(p) = prim_type_from_hash(h) {
                return p;
            }
            let id = names.scope.qualified(tokens.hash[a as usize], h);
            tslab.push(TY_CON, 0, names.declaration(id), 0)
        }
        AST_TY_VAR => {
            let h = if (tok as usize) < tokens.hash.len() { tokens.hash[tok as usize] } else { 0 };
            tslab.push(TY_RIGID, 0, h as u32, 0)
        }
        AST_TY_APP => {
            let f = lower_ast_type(names, ast, tokens, tslab, a, depth + 1);
            let arg = lower_ast_type(names, ast, tokens, tslab, b, depth + 1);
            let fflags = if (f as usize) < tslab.flags.len() { tslab.flags[f as usize] } else { 0 };
            tslab.push(TY_APP, fflags, f, arg)
        }
        AST_TY_ARROW => {
            let param = lower_ast_type(names, ast, tokens, tslab, a, depth + 1);
            let ret = lower_ast_type(names, ast, tokens, tslab, b, depth + 1);
            let rflags = if (ret as usize) < tslab.flags.len() { tslab.flags[ret as usize] } else { 0 };
            tslab.push(TY_ARROW, rflags, param, ret)
        }
        AST_TY_FORALL => {
            let body = lower_ast_type(names, ast, tokens, tslab, b, depth + 1);
            tslab.push(TY_FORALL, 0, 1, body)
        }
        AST_TY_USING => lower_ast_type(names, ast, tokens, tslab, a, depth + 1),
        AST_TY_LIST => {
            let elem = lower_ast_type(names, ast, tokens, tslab, a, depth + 1);
            tslab.push(TY_LIST, 0, elem, 0)
        }
        AST_TY_TUPLE => {
            if b == 0 {
                return TID_UNIT;
            }
            let mut elems = Vec::with_capacity(b as usize);
            for k in 0..(b as usize) {
                let child = ast.extra[a as usize + k];
                elems.push(lower_ast_type(names, ast, tokens, tslab, child, depth + 1));
            }
            let es = tslab.extra.len() as u32;
            tslab.extra.extend_from_slice(&elems);
            tslab.push(TY_TUPLE, 0, es, b)
        }
        AST_TY_MULT => {
            let inner = lower_ast_type(names, ast, tokens, tslab, a, depth + 1);
            let mut mult = MULT_LINEAR;
            if (tok as usize + 1) < tokens.hash.len() {
                let mh = tokens.hash[tok as usize + 1];
                if mh == fnv1a(b"0") {
                    mult = MULT_ERASED;
                } else if mh == fnv1a(b"aff") {
                    mult = MULT_AFFINE;
                } else if mh == fnv1a(b"many") {
                    mult = MULT_MANY;
                }
            }
            if (inner as usize) < tslab.flags.len() && inner >= PRIMITIVE_COUNT {
                tslab.flags[inner as usize] |= mult;
                inner
            } else {
                tslab.push(TY_APP, mult, inner, TID_UNIT)
            }
        }
        AST_TY_REFINE => lower_ast_type(names, ast, tokens, tslab, a, depth + 1),
        _ => TID_ANY,
    }
}

fn system_word_arity(ast: &AstSlab, tokens: &CpuTokenSlab, mut node: u32) -> Option<usize> {
    use crate::target::TargetKind;
    if ast.target != TargetKind::MacosArm64 { return None; }
    let word = |n: u32| ast.tag.get(n as usize) == Some(&AST_TY_CON)
        && tokens.hash[ast.tok[n as usize] as usize] == fnv1a(b"I64");
    let mut arity = 0;
    while ast.tag.get(node as usize) == Some(&AST_TY_ARROW) {
        if !word(ast.data_a[node as usize]) { return None; }
        node = ast.data_b[node as usize];
        arity += 1;
    }
    node = ast.computation_result(node as usize) as u32;
    word(node).then_some(arity)
}

// Consecutive equations share one entry point and one signature. Keep
// their patterns and bodies in the declaration slab in source order.
fn same_equation_group(a: &ParsedDeclMeta, b: &ParsedDeclMeta) -> bool {
    a.decl_tag == AST_DECL_VAL_DEF && b.decl_tag == AST_DECL_VAL_DEF
        && a.mod_id == b.mod_id && a.name_hash == b.name_hash && a.arity != 0
        && a.arity == b.arity && a.body_node != NO_NODE && b.body_node != NO_NODE
}

/// Build the immutable global header and type indices before body checking.
pub fn build_header_index(slab: &SourceSlab, tokens: &CpuTokenSlab, ast: &AstSlab) -> HeaderIndex {
    let num_mods = slab.files.len();

    // Map normalized module name hashes -> mod_id
    let mut mod_name_map = FlatHashMap::with_expected(num_mods * 3);
    let mut prelude_mod_id = None;
    for f in &slab.files {
        if f.mod_name == "prelude" {
            prelude_mod_id = Some(f.mod_id);
        }
        // Hash both path style (`data/list`) and PascalCase dot segments (`Data.List`)
        mod_name_map.insert(fnv1a(f.mod_name.as_bytes()), f.mod_id);
        let [path_hash, seg_hash] = crate::slab::imports::module_hashes(&f.mod_name);
        mod_name_map.insert(path_hash, f.mod_id);
        mod_name_map.insert(seg_hash, f.mod_id);
    }

    let member_names = |root: u32| {
        let r = root as usize;
        let start = ast.data_a[r] as usize;
        ast.extra[start..start + ast.data_b[r] as usize].iter().filter_map(|&ctor| {
            let &tok = ast.tok.get(ctor as usize)?;
            tokens.hash.get(tok as usize).copied()
        })
    };
    // Parallel per-module pass: collect local defs, sigs, imports, constructors, record fields!
    let names: Vec<Vec<u64>> = ast.mod_decl_ranges.par_iter().map(|&(start, end)| {
        let mut names = Vec::with_capacity((end - start) as usize);
        for m in &ast.decl_metas[start as usize..end as usize] {
            if matches!(m.decl_tag, AST_DECL_DATA | AST_DECL_RECORD | AST_DECL_CODATA | AST_DECL_SIGNATURE
                | AST_DECL_VAL_DEF | AST_DECL_COREC | AST_DECL_PRIM | AST_DECL_FOREIGN) {
                names.push(m.name_hash);
            }
            if matches!(m.decl_tag, AST_DECL_DATA | AST_DECL_CODATA | AST_DECL_SIGNATURE) && (m.root_node as usize) < ast.tag.len() {
                names.extend(member_names(m.root_node));
            }
        }
        names.sort_unstable();
        names.dedup();
        names
    }).collect();
    let mut exports = Vec::with_capacity(num_mods);
    let mut imports = Vec::with_capacity(num_mods);
    for (mid, &(start, end)) in ast.mod_decl_ranges.iter().enumerate() {
        let mut export = Exports::default();
        let mut views = Vec::new();
        for m in &ast.decl_metas[start as usize..end as usize] {
            if !matches!(m.decl_tag, AST_DECL_IMPORT | AST_DECL_EXPORT) || m.name_tok == NO_NODE { continue; }
            let span = tokens.decls[m.decl_idx as usize];
            let end = (span.tok_start + span.tok_len) as usize;
            if m.decl_tag == AST_DECL_EXPORT {
                export.add(tokens, m.name_tok as usize, end, &mod_name_map);
            } else if let Some(id) = mod_name_map.get(m.name_hash) {
                if id as usize != mid {
                    views.push(ImportView::parse(id as usize, tokens, m.name_tok as usize + 1, end));
                }
            }
        }
        for m in &ast.decl_metas[start as usize..end as usize] {
            if matches!(m.decl_tag, AST_DECL_DATA | AST_DECL_CODATA | AST_DECL_SIGNATURE)
                && m.root_node != NO_NODE && (!export.explicit || export.members.contains(&m.name_hash)) {
                let members: Vec<_> = member_names(m.root_node).collect();
                if export.constructors.contains(&m.name_hash) {
                    export.members.extend(members.iter().copied());
                }
                export.families.insert(m.name_hash, members);
            }
        }
        imports.push(views);
        exports.push(export);
    }
    let surfaces = export_surfaces(&names, &imports, &exports);
    let prelude = prelude_mod_id.map(|id| surfaces[id as usize].clone()).unwrap_or_default();
    let types: Vec<_> = ast.mod_decl_ranges.iter().map(|&(start, end)| {
        let mut table = FlatHashMap::with_expected((end - start) as usize);
        for id in start..end {
            let decl = ast.decl_metas[id as usize];
            if matches!(decl.decl_tag, AST_DECL_DATA | AST_DECL_RECORD | AST_DECL_CODATA) {
                table.insert(decl.name_hash, id);
            }
        }
        table
    }).collect();
    struct ModHeaderData {
        scope: ModuleScope,
        table: FlatHashMap,
        defs: Vec<GlobalDefInfo>,
        fields: Vec<(u32, u64, u32, u32)>,
        local_types: TypeSlab,
    }

    let per_mod: Vec<ModHeaderData> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let count = (d1 - d0) as usize;
            let mut table = FlatHashMap::with_expected(count + names[m_idx].len() + 8);
            let mut sig_map = FlatHashMap::with_expected(count / 2 + 8);
            let views: Vec<_> = imports[m_idx].iter().map(|v| v.select(&surfaces[v.module])).collect();
            let capacity = names[m_idx].len() + views.iter().map(|s| s.len()).sum::<usize>();
            let mut scope = ModuleScope {
                owner: m_idx as u32,
                has_imports: ast.decl_metas[d0 as usize..d1 as usize].iter().any(|m| m.decl_tag == AST_DECL_IMPORT),
                visible: FlatHashMap::with_expected(capacity),
                targets: Vec::with_capacity(capacity),
                aliases: FlatHashMap::with_expected(imports[m_idx].len()),
                views: Vec::new(),
                prelude: prelude.clone(),
            };
            for &name in &names[m_idx] {
                scope.bind(name, GlobalId { module: m_idx as u32, member: name });
            }
            for (i, view) in imports[m_idx].iter().enumerate() {
                scope.aliases.insert(view.alias, i as u32);
                if view.bare {
                    for &(h, id) in views[i].iter() { scope.bind(h, id); }
                }
            }
            scope.views = views;
            let type_names = TypeNames { scope: &scope, declarations: &types };
            let mut defs = Vec::with_capacity(count);
            let mut fields = Vec::with_capacity(16);
            let mut local_types = TypeSlab::with_primitives(count * 4 + 16);

            // Pass A: lower all `VAL_SIG` and `FOREIGN` signatures into `local_types` first
            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                match m.decl_tag {
                    AST_DECL_VAL_SIG | AST_DECL_FOREIGN => {
                        let ty = lower_ast_type(&type_names, ast, tokens, &mut local_types, m.sig_node, 0);
                        sig_map.insert(m.name_hash, ty);
                        if m.decl_tag == AST_DECL_FOREIGN {
                            let local_id = defs.len() as u32;
                            table.insert(m.name_hash, local_id);
                            defs.push(GlobalDefInfo {
                                def_id: local_id,
                                mod_id: m_idx as u32,
                                decl_idx: d_idx,
                                name_tok: m.name_tok,
                                name_hash: m.name_hash,
                                scheme_ty: ty,
                                body_node: NO_NODE,
                                root_node: m.root_node,
                                arity: 0,
                                ctor_tag: 0,
                                decl_tag: m.decl_tag,
                                is_ctor: 0,
                            });
                        }
                    }
                    AST_DECL_DATA | AST_DECL_RECORD | AST_DECL_CODATA => {
                        let ty_id = local_types.push(TY_CON, 0, d_idx, m.arity as u32);
                        let local_id = defs.len() as u32;
                        let is_rec = m.decl_tag == AST_DECL_RECORD;
                        table.insert(m.name_hash, local_id);
                        defs.push(GlobalDefInfo {
                            def_id: local_id,
                            mod_id: m_idx as u32,
                            decl_idx: d_idx,
                            name_tok: m.name_tok,
                            name_hash: m.name_hash,
                            scheme_ty: ty_id,
                            body_node: NO_NODE,
                            root_node: m.root_node,
                            arity: m.arity,
                            ctor_tag: 0,
                            decl_tag: m.decl_tag,
                            is_ctor: if is_rec { 1 } else { 0 },
                        });
                        let r = m.root_node as usize;
                        if is_rec && r < ast.tag.len() {
                            let es = ast.data_a[r] as usize;
                            let el = ast.data_b[r] as usize;
                            for k in 0..el {
                                let fn_node = ast.extra[es + k] as usize;
                                if fn_node < ast.tag.len() && ast.tag[fn_node] == AST_FIELD_DECL {
                                    let ftok = ast.tok[fn_node];
                                    if (ftok as usize) < tokens.hash.len() {
                                        let fh = tokens.hash[ftok as usize];
                                        if fh != 0 {
                                            fields.push((d_idx, fh, k as u32, ast.data_b[fn_node]));
                                        }
                                    }
                                }
                            }
                        } else if (m.decl_tag == AST_DECL_DATA || m.decl_tag == AST_DECL_CODATA)
                            && r < ast.tag.len()
                        {
                            // Register data constructors with exact 0-based tag & arrow arity!
                            let es = ast.data_a[r] as usize;
                            let el = ast.data_b[r] as usize;
                            for k in 0..el {
                                let cn = ast.extra[es + k] as usize;
                                if cn < ast.tag.len() {
                                    let ctok = ast.tok[cn];
                                    let ch = tokens.hash[ctok as usize];
                                    let ces = ast.data_a[cn] as usize;
                                    let cel = ast.data_b[cn] as usize;
                                    let carity = if cel == 1 && ces < ast.extra.len() {
                                        let inner = ast.extra[ces];
                                        let arrows = count_ast_type_arrows(ast, inner);
                                        if arrows > 0 {
                                            arrows
                                        } else if (inner as usize) < ast.tag.len()
                                            && (ast.tag[inner as usize] == AST_TY_APP
                                                || ast.tag[inner as usize] == AST_TY_CON)
                                        {
                                            // GADT nullary `| None: Option a` vs ADT `| Wrap Int`
                                            let inner_tok = ast.tok[inner as usize];
                                            let is_self_ret = (inner_tok as usize) < tokens.hash.len()
                                                && tokens.hash[inner_tok as usize] == m.name_hash;
                                            let is_app_self = ast.tag[inner as usize] == AST_TY_APP
                                                && {
                                                    let mut hd = inner;
                                                    let mut h = 0;
                                                    while h < 8
                                                        && (hd as usize) < ast.tag.len()
                                                        && ast.tag[hd as usize] == AST_TY_APP
                                                    {
                                                        hd = ast.data_a[hd as usize];
                                                        h += 1;
                                                    }
                                                    (hd as usize) < ast.tok.len()
                                                        && (ast.tok[hd as usize] as usize) < tokens.hash.len()
                                                        && tokens.hash[ast.tok[hd as usize] as usize] == m.name_hash
                                                };
                                            if is_self_ret || is_app_self { 0 } else { 1 }
                                        } else {
                                            1
                                        }
                                    } else {
                                        cel as u16
                                    };
                                    let cid = defs.len() as u32;
                                    table.insert(ch, cid);
                                    defs.push(GlobalDefInfo {
                                        def_id: cid,
                                        mod_id: m_idx as u32,
                                        decl_idx: d_idx,
                                        name_tok: ctok,
                                        name_hash: ch,
                                        scheme_ty: ty_id,
                                        body_node: NO_NODE,
                                        root_node: cn as u32,
                                        arity: carity,
                                        ctor_tag: k as u16,
                                        decl_tag: AST_DATA_CTOR,
                                        is_ctor: 1,
                                    });
                                }
                            }
                        }
                    }
                    AST_DECL_INSTANCE => {
                        // Give each method equation its own private Core function.
                        // A method name belongs to its signature in lexical lookup.
                        let root = m.root_node as usize;
                        let start = ast.data_a[root] as usize;
                        for &child in &ast.extra[start..start + ast.data_b[root] as usize] {
                            let n = child as usize;
                            if ast.tag.get(n) != Some(&AST_DECL_VAL_DEF) || ast.data_b[n] == NO_NODE { continue; }
                            let patterns = ast.data_a[n] as usize;
                            let arity = ast.data_b.get(patterns).copied().unwrap_or(0);
                            let name_tok = ast.tok[n];
                            if arity == 0 && ast.tag.get(ast.data_b[n] as usize) == Some(&AST_EXPR_VAR) {
                                continue; // direct forwarding already has a global target
                            }
                            defs.push(GlobalDefInfo {
                                def_id: defs.len() as u32,
                                mod_id: m_idx as u32, decl_idx: d_idx, name_tok,
                                name_hash: 0x9e37_79b9_7f4a_7c15u64.wrapping_mul(child as u64 + 1),
                                scheme_ty: TID_ANY, body_node: ast.data_b[n], root_node: child,
                                arity: arity as u16, ctor_tag: 0, decl_tag: AST_DECL_INSTANCE, is_ctor: 0,
                            });
                        }
                    }
                    AST_DECL_SIGNATURE | AST_DECL_EFFECT => {
                        let r = m.root_node as usize;
                        if r < ast.tag.len() {
                            let es = ast.data_a[r] as usize;
                            let el = ast.data_b[r] as usize;
                            for k in 0..el {
                                let child = ast.extra[es + k] as usize;
                                if child < ast.tag.len() {
                                    let mtok = ast.tok[child];
                                    if (mtok as usize) < tokens.hash.len() {
                                        let mh = tokens.hash[mtok as usize];
                                        if mh != 0 && table.get(mh).is_none() {
                                            let mid = defs.len() as u32;
                                            table.insert(mh, mid);
                                            defs.push(GlobalDefInfo {
                                                def_id: mid,
                                                mod_id: m_idx as u32,
                                                decl_idx: d_idx,
                                                name_tok: mtok,
                                                name_hash: mh,
                                                scheme_ty: TID_ANY,
                                                body_node: NO_NODE,
                                                root_node: child as u32,
                                                arity: if ast.tag[child] == AST_DECL_VAL_SIG {
                                                    count_ast_type_arrows(ast, ast.data_b[child])
                                                } else { 1 },
                                                ctor_tag: 0,
                                                decl_tag: m.decl_tag,
                                                is_ctor: 0,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            // Pass B: register all `VAL_DEF`, `PROOF`, `SPEC`, `PRIM`, `COREC` pairing with their `DSig`!
            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                if d_idx > d0 && same_equation_group(&ast.decl_metas[d_idx as usize - 1], &m) {
                    continue;
                }
                match m.decl_tag {
                    AST_DECL_VAL_DEF
                    | AST_DECL_PROOF
                    | AST_DECL_SPEC
                    | AST_DECL_LAW
                    | AST_DECL_PRIM
                    | AST_DECL_COREC => {
                        let scheme_ty = sig_map.get(m.name_hash).unwrap_or_else(|| {
                            if m.sig_node != NO_NODE {
                                lower_ast_type(&type_names, ast, tokens, &mut local_types, m.sig_node, 0)
                            } else {
                                TID_ANY
                            }
                        });
                        let local_id = defs.len() as u32;
                        if table.get(m.name_hash).is_none() {
                            table.insert(m.name_hash, local_id);
                        }
                        defs.push(GlobalDefInfo {
                            def_id: local_id,
                            mod_id: m_idx as u32,
                            decl_idx: d_idx,
                            name_tok: m.name_tok,
                            name_hash: m.name_hash,
                            scheme_ty,
                            body_node: m.body_node,
                            root_node: m.root_node,
                            arity: m.arity,
                            ctor_tag: 0,
                            decl_tag: m.decl_tag,
                            is_ctor: 0,
                        });
                    }
                    _ => {}
                }
            }

            ModHeaderData {
                scope,
                table,
                defs,
                fields,
                local_types,
            }
        })
        .collect();

    // Flatten per-module defs + types into global contiguous `defs` & `global_types`
    let total_defs: usize = per_mod.iter().map(|m| m.defs.len()).sum();
    let total_fields: usize = per_mod.iter().map(|m| m.fields.len()).sum();
    let total_types: usize = per_mod.iter().map(|m| m.local_types.tag.len().saturating_sub(PRIMITIVE_COUNT as usize)).sum();
    let mut global_types = TypeSlab::with_primitives(total_types + 32);
    let mut defs = Vec::with_capacity(total_defs);
    let mut scopes = Vec::with_capacity(num_mods);
    let mut mod_tables = Vec::with_capacity(num_mods);
    let mut global_syms = FlatHashMap::with_expected(total_defs);
    let mut record_fields = std::collections::HashMap::with_capacity(total_fields);
    let mut field_indices = FlatHashMap::with_expected(total_fields + 32);
    let mut fn_def_ids = Vec::with_capacity(total_defs);
    let mut runtime_imports = std::collections::HashMap::new();
    enum PendingImport { ArrayGet, MapPackage, PackageText }
    let mut pending = Vec::new();

    for mut mh in per_mod {
        let def_base = defs.len() as u32;
        let ty_base = (global_types.tag.len() as u32) - PRIMITIVE_COUNT;
        let ex_base = global_types.extra.len() as u32;

        // Rebase only module-local types. Primitive IDs are shared.
        let lt = &mh.local_types;
        for k in PRIMITIVE_COUNT as usize..lt.tag.len() {
            let t = lt.tag[k];
            let fl = lt.flags[k];
            let mut a = lt.data_a[k];
            let mut b = lt.data_b[k];
            let rebase_tid = |x: u32| -> u32 { if x >= PRIMITIVE_COUNT && x != NO_TYPE { x + ty_base } else { x } };
            match t {
                TY_APP | TY_ARROW => {
                    a = rebase_tid(a);
                    b = rebase_tid(b);
                }
                TY_FORALL => b = rebase_tid(b),
                TY_LIST => a = rebase_tid(a),
                TY_TUPLE => {
                    if b > 0 {
                        a += ex_base;
                    }
                }
                _ => {}
            }
            global_types.push(t, fl, a, b);
        }
        for &e in &lt.extra {
            global_types.extra.push(if e >= PRIMITIVE_COUNT && e != NO_TYPE { e + ty_base } else { e });
        }

        // Rebase module lookup table values
        for v in &mut mh.table.vals {
            if *v != u32::MAX {
                *v += def_base;
            }
        }
        scopes.push(mh.scope);
        mod_tables.push(mh.table);

        for (record, fh, fidx, ty) in mh.fields {
            record_fields.insert((record, fh), (fidx, ty));
            let slot = match field_indices.get(fh) {
                Some(old) if old != fidx => u32::MAX,
                _ => fidx,
            };
            field_indices.insert(fh, slot);
        }

        for mut d in mh.defs {
            d.def_id += def_base;
            if d.scheme_ty >= PRIMITIVE_COUNT && d.scheme_ty != NO_TYPE {
                d.scheme_ty += ty_base;
            }
            if d.decl_tag != AST_DECL_INSTANCE && (!exports[d.mod_id as usize].explicit
                || exports[d.mod_id as usize].members.contains(&d.name_hash)) {
                let id = match global_syms.get(d.name_hash) {
                    None => d.def_id,
                    Some(_) => u32::MAX,
                };
                global_syms.insert(d.name_hash, id);
            }
            if d.decl_tag == AST_DECL_PRIM {
                d.arity = count_ast_type_arrows(ast, ast.decl_metas[d.decl_idx as usize].sig_node);
            }
            if matches!(d.decl_tag, AST_DECL_VAL_DEF | AST_DECL_COREC | AST_DECL_PRIM | AST_DECL_INSTANCE) {
                fn_def_ids.push(d.def_id);
            } else if d.decl_tag == AST_DECL_FOREIGN {
                let symbol = ast.data_a[d.root_node as usize];
                if symbol != NO_NODE {
                    let start = tokens.off[symbol as usize] as usize;
                    let end = start + tokens.len[symbol as usize] as usize;
                    let raw = &slab.bytes.as_slice()[start..end];
                    if let Some(import) = raw.strip_prefix(b"\"")
                        .and_then(|s| s.strip_suffix(b"\""))
                        .and_then(|name| crate::runtime_abi::runtime_import(name).or_else(|| {
                            let arity = system_word_arity(ast, tokens, ast.data_b[d.root_node as usize])?;
                            crate::runtime_abi::system_import(name, arity)
                        }))
                    {
                        d.arity = import.params.len() as u16;
                        runtime_imports.insert(d.def_id, import);
                        fn_def_ids.push(d.def_id);
                    } else if raw == b"\"cinch.runtime.arrayGet\"" {
                        pending.push((d.def_id, PendingImport::ArrayGet));
                    } else if raw == b"\"cinch.runtime.mapPackageBytes\"" {
                        pending.push((d.def_id, PendingImport::MapPackage));
                    } else if raw == b"\"cinch.runtime.packageText\"" {
                        pending.push((d.def_id, PendingImport::PackageText));
                    }
                }
            }
            defs.push(d);
        }
    }

    // The prelude's abstract String may be a single-constructor Bytes
    // wrapper. Resolve the private constructor at its declaration site.
    // Standalone sources without this representation use native literals.
    let string_constructor = lookup(&prelude, H_TY_STRING).and_then(|id| {
        let table = &mod_tables[id.module as usize];
        let ty = &defs[table.get(id.member)? as usize];
        if ty.decl_tag != AST_DECL_DATA { return None; }
        let root = ty.root_node as usize;
        if ast.data_b[root] != 1 { return None; }
        let ctor = *ast.extra.get(ast.data_a[root] as usize)? as usize;
        let ctor_id = table.get(*tokens.hash.get(ast.tok[ctor] as usize)?)?;
        let info = &defs[ctor_id as usize];
        if info.decl_idx != ty.decl_idx || info.is_ctor == 0 || info.arity != 1 { return None; }
        let sig = *ast.extra.get(ast.data_a[ctor] as usize)? as usize;
        let field = if ast.tag[sig] == AST_TY_ARROW { ast.data_a[sig] as usize } else { sig };
        (ast.tag[field] == AST_TY_CON && *tokens.hash.get(ast.tok[field] as usize)? == fnv1a(b"Bytes"))
            .then_some(ctor_id)
    });
    let (constructor_fields, variant_fields) = crate::projections::collect(ast, tokens, &defs, &scopes);
    let mut hdr = HeaderIndex {
        constructor_fields, variant_fields,
        list_map: mod_name_map.get(fnv1a(b"data/list"))
            .and_then(|module| mod_tables[module as usize].get(fnv1a(b"map"))),
        string_constructor,
        sequence_success: Default::default(),
        runtime_imports,
        scopes,
        global_types,
        defs,
        mod_tables,
        global_syms,
        record_fields,
        field_indices,
        fn_def_ids,
    };
    // Resolve each result family in the importing module's scope after
    // rebasing. Constructors belong to that declaration, in either order.
    for (id, kind) in pending {
        use crate::runtime_abi::{ImportBody, RuntimeImport};
        let module = hdr.defs[id as usize].mod_id as usize;
        let import = match kind {
            PendingImport::ArrayGet => {
                let Some((none, some)) = hdr.option_constructors(module) else { continue };
                RuntimeImport {
                    body: ImportBody::ArrayGet { none, some },
                    params: &[CT_PTR, CT_I64], result: CT_PTR,
                }
            }
            PendingImport::MapPackage | PendingImport::PackageText => {
                let Some(family) = hdr.resolve_global(module, fnv1a(b"Result")) else { continue };
                let Some(ok) = hdr.constructor(family, fnv1a(b"Ok"), 1) else { continue };
                let Some(err) = hdr.constructor(family, fnv1a(b"Err"), 1) else { continue };
                if matches!(kind, PendingImport::PackageText) {
                    // Use the scalar validator from the String implementation.
                    // The native fast backend does not lower vector fragments.
                    let Some(string) = hdr.string_constructor else { continue };
                    let owner = hdr.defs[string as usize].mod_id;
                    let Some(validate) = hdr.mod_tables[owner as usize].get(fnv1a(b"validate-scalars")) else { continue };
                    if hdr.defs[validate as usize].arity != 2 { continue; }
                    RuntimeImport {
                        body: ImportBody::PackageText { ok, err, string, validate },
                        params: &[CT_PTR, CT_I64, CT_I64], result: CT_PTR,
                    }
                } else {
                    RuntimeImport {
                        body: ImportBody::MapPackage { ok, err },
                        params: &[CT_I64, CT_I64], result: CT_PTR,
                    }
                }
            }
        };
        hdr.defs[id as usize].arity = import.params.len() as u16;
        hdr.runtime_imports.insert(id, import);
        hdr.fn_def_ids.push(id);
    }
    // D22 selects a provider lexically. Resolve both the provider and
    // its success constructor by global identity, including re-exports.
    if let (Some(provider), Some(core)) = (mod_name_map.get(fnv1a(b"effect/sequencing")),
                                          mod_name_map.get(fnv1a(b"data/core"))) {
        for sig in &ast.decl_metas {
            if sig.decl_tag != AST_DECL_VAL_SIG { continue; }
            let scope = &hdr.scopes[sig.mod_id as usize];
            let Some(name) = sequence_constructor(scope, ast, tokens, sig.sig_node as usize, provider) else { continue };
            let Some(ctor) = hdr.definition(GlobalId { module: core, member: name }) else { continue };
            if let Some(id) = hdr.mod_tables[sig.mod_id as usize].get(sig.name_hash) {
                hdr.sequence_success.insert(id, hdr.defs[ctor as usize].ctor_tag as u32);
            }
        }
    }
    // A point-free definition can expose the remaining arguments of a
    // resolved global directly. Establish the ABI before parallel checking
    // so callers and definitions agree, independent of declaration order.
    let mut expanded = Vec::new();
    let mut waiting = std::collections::HashMap::<u32, Vec<(u32, u16, usize)>>::new();
    for &id in &hdr.fn_def_ids {
        let def = &hdr.defs[id as usize];
        if def.decl_tag != AST_DECL_VAL_DEF || def.scheme_ty == TID_ANY { continue; }
        let mut head = def.body_node as usize;
        let mut supplied = 0usize;
        while ast.tag.get(head) == Some(&AST_EXPR_APP) {
            supplied += 1;
            head = ast.data_a[head] as usize;
        }
        if (supplied == 0 && def.arity != 0) || ast.tag.get(head) != Some(&AST_EXPR_VAR) { continue; }
        let name = tokens.hash[ast.tok[head] as usize];
        let Some(target) = hdr.resolve_global(def.mod_id as usize, name) else { continue };
        let mut ty = hdr.global_types.scheme_body(def.scheme_ty) as usize;
        let mut declared = 0usize;
        while hdr.global_types.tag.get(ty) == Some(&TY_ARROW) {
            declared += 1;
            ty = hdr.global_types.data_b[ty] as usize;
        }
        let Some(missing) = declared.checked_sub(def.arity as usize) else { continue };
        if missing == 0 { continue; }
        let required = supplied + missing;
        let arity = hdr.defs[target as usize].arity as usize;
        if required == arity {
            expanded.push((id, declared as u16));
        } else if required > arity && hdr.defs[target as usize].decl_tag == AST_DECL_VAL_DEF {
            waiting.entry(target).or_default().push((id, declared as u16, required));
        }
    }
    // A chain of aliases becomes callable when its final target does.
    // Visit only dependents of newly expanded definitions. A cycle with
    // no concrete entry point cannot seed the worklist.
    while let Some((id, arity)) = expanded.pop() {
        hdr.defs[id as usize].arity = arity;
        if let Some(dependents) = waiting.remove(&id) {
            for (alias, declared, required) in dependents {
                if required == usize::from(arity) { expanded.push((alias, declared)); }
            }
        }
    }
    hdr
}

// ── Wave 1: Per-body pure HM + Ownership + Effect Checker -> CoreSlab ───────

#[derive(Clone, Copy)]
struct LocalBind {
    name_hash: u64,
    slot: u16,
    ty: u32,
    mult: u8,
    uses: u16,
    closure: Option<std::num::NonZeroU32>,
}

const LIFTED_DEF_BIT: u32 = 0x8000_0000;

struct OuterCaptureCtx {
    parent: Option<Box<OuterCaptureCtx>>,
    outer_next_slot: u16,
    outer_locals: Vec<LocalBind>,
    captures: Vec<(u16, u16)>, // (outer_slot, inner_slot)
}

impl OuterCaptureCtx {
    // A reference to a grandparent must pass through each intervening
    // environment, even if the intermediate lambda never reads it itself.
    fn capture(&mut self, name: u64, locals: &mut Vec<LocalBind>, next: &mut u16) -> Option<LocalBind> {
        let outer = if let Some(binding) = self.outer_locals.iter().rev().find(|l| l.name_hash == name) {
            *binding
        } else {
            self.parent.as_mut()?.capture(name, &mut self.outer_locals, &mut self.outer_next_slot)?
        };
        let slot = if let Some(&(_, slot)) = self.captures.iter().find(|&&(src, _)| src == outer.slot) {
            slot
        } else {
            let slot = *next;
            *next = next.checked_add(1).expect("closure capture exceeds Core slot range");
            self.captures.push((outer.slot, slot));
            slot
        };
        let binding = LocalBind { slot, mult: MULT_MANY, uses: 1, ..outer };
        locals.push(binding);
        Some(binding)
    }
}

struct Extract {
    dst: u16,
    projection: u32,
}

fn sequence_constructor(scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab,
                        node: usize, provider: u32) -> Option<u64> {
    let next = |i| sequence_constructor(scope, ast, tokens, i, provider);
    match *ast.tag.get(node)? {
        AST_TY_FORALL | AST_TY_USING => next(ast.data_b[node] as usize),
        AST_TY_TUPLE => {
            let start = ast.data_a[node] as usize;
            ast.extra[start..start + ast.data_b[node] as usize].iter().find_map(|&n| next(n as usize))
        }
        AST_TY_APP => next(ast.data_a[node] as usize),
        _ => {
            let id = crate::projections::named_type(scope, ast, tokens, node)?;
            if id.module != provider { return None; }
            if id.member == fnv1a(b"ResultSequencing") { Some(fnv1a(b"Ok")) }
            else if id.member == fnv1a(b"OptionSequencing") { Some(fnv1a(b"Some")) }
            else { None }
        }
    }
}

struct BodyChecker<'a> {
    sequence_success: Option<u32>,
    checking_byte_element: bool,
    src: &'a [u8],
    tokens: &'a CpuTokenSlab,
    ast: &'a AstSlab,
    hdr: &'a HeaderIndex,
    mod_id: usize,
    cells: &'a mut LocalCellStore,
    chunk: &'a mut LocalCoreChunk,
    locals: Vec<LocalBind>,
    next_slot: u16,
    effect_mask: u8,
    is_leaf: bool,
    ownership_ok: bool,
    scratch: Vec<u32>,
    lifted_count: u32,
    capture_ctx: Option<Box<OuterCaptureCtx>>,
}

impl<'a> BodyChecker<'a> {
    #[inline(always)]
    fn decode_char_tok(&self, tok_idx: u32) -> u32 {
        if (tok_idx as usize) >= self.tokens.off.len() {
            return 0;
        }
        let off = self.tokens.off[tok_idx as usize] as usize;
        let len = self.tokens.len[tok_idx as usize] as usize;
        if off + len > self.src.len() || len < 2 {
            return 0;
        }
        let inner = &self.src[off + 1..off + len.saturating_sub(1)];
        if inner.is_empty() {
            return 0;
        }
        if inner[0] == b'\\' && inner.len() >= 2 {
            decode_escape(inner).filter(|&(_, used)| used == inner.len())
                .map_or(0, |(ch, _)| ch as u32)
        } else {
            std::str::from_utf8(inner).ok().and_then(|s| s.chars().next()).map_or(0, |c| c as u32)
        }
    }

    #[inline(always)]
    fn parse_i64_tok(&self, tok_idx: u32) -> i64 {
        self.integer_bits(tok_idx) as i64
    }

    fn integer_bits(&self, tok_idx: u32) -> u128 {
        if (tok_idx as usize) >= self.tokens.off.len() {
            return 0;
        }
        let off = self.tokens.off[tok_idx as usize] as usize;
        let len = self.tokens.len[tok_idx as usize] as usize;
        let bytes = &self.src[off..off + len];
        if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
            let mut v = 0u128;
            for &b in &bytes[2..] {
                if b == b'_' { continue; }
                let d = match b {
                    b'0'..=b'9' => (b - b'0') as u128,
                    b'a'..=b'f' => (b - b'a' + 10) as u128,
                    b'A'..=b'F' => (b - b'A' + 10) as u128,
                    _ => break,
                };
                v = v.wrapping_shl(4) | d;
            }
            return v;
        }
        let mut v = 0u128;
        for &b in bytes {
            if b == b'_' { continue; }
            if b >= b'0' && b <= b'9' {
                v = v.wrapping_mul(10).wrapping_add((b - b'0') as u128);
            } else {
                break;
            }
        }
        v
    }

    #[inline(always)]
    fn resolve_global(&self, h: u64) -> Option<u32> {
        self.hdr.resolve_global(self.mod_id, h)
    }

    #[inline(always)]
    fn alloc_anon_slot(&mut self) -> u16 {
        let slot = self.next_slot;
        self.next_slot = self.next_slot.saturating_add(1);
        slot
    }

    #[inline(always)]
    fn bind_local_at(&mut self, name_hash: u64, slot: u16, ty: u32, mult: u8) {
        self.locals.push(LocalBind {
            name_hash,
            slot,
            ty,
            mult,
            uses: 0,
            closure: None,
        });
    }

    // Extraction and nested tests must use the same declaration slot.
    // Prefer the constructor even when inference has not fixed the receiver.
    fn pattern_field(&mut self, pat: usize, k: usize, ty: u32) -> Option<(u32, usize)> {
        let node = self.ast.extra[self.ast.data_a[pat] as usize + k];
        if self.ast.tag[pat] != AST_PAT_RECORD { return Some((node, k)); }
        let field = node as usize;
        let name = self.tokens.hash[self.ast.tok[field] as usize];
        let sub = self.ast.data_b[field];
        let owner = self.ast.tok[pat];
        let slot = if self.tokens.kind[owner as usize] == crate::slab::TOK_CON {
            let decl = self.hdr.defs[self.member(owner)? as usize].decl_idx;
            self.hdr.record_fields.get(&(decl, name))?.0
        } else {
            self.field_slot(ty, name)?
        };
        Some((sub, slot as usize))
    }

    // Instantiate a constructor projection from the scrutinee's applied
    // type. Type applications are left associated, so the final argument
    // is the first one encountered while walking back to the head.
    fn projected_type(&mut self, ty: u32, slot: usize) -> Option<u32> {
        use crate::projections::Field;
        let root = self.cells.resolve(ty);
        let mut head = root;
        let mut arity = 0usize;
        loop {
            let (tag, id, count) = self.cells.inspect(&self.hdr.global_types, head);
            match tag {
                TY_TUPLE if slot < count as usize => {
                    return self.hdr.global_types.extra.get(id as usize + slot).copied();
                }
                TY_APP => {
                    arity += 1;
                    head = self.cells.resolve(id);
                }
                TY_CON => {
                    let field = *self.hdr.constructor_fields.get(&id)?.get(slot)?;
                    return match field {
                        Field::Recursive => Some(root),
                        Field::Named(crate::projections::TypeName::Primitive(name)) => prim_type_from_hash(name),
                        Field::Named(crate::projections::TypeName::Declared(id)) => self.hdr.definition(id).map(|d| self.hdr.defs[d as usize].scheme_ty),
                        Field::Parameter(i) if i < arity => {
                            let mut node = root;
                            for _ in 0..arity - i - 1 {
                                let (_, parent, _) = self.cells.inspect(&self.hdr.global_types, node);
                                node = self.cells.resolve(parent);
                            }
                            Some(self.cells.inspect(&self.hdr.global_types, node).2)
                        }
                        _ => None,
                    };
                }
                _ => return None,
            }
        }
    }

    /// Bind all variables in `pat_node` assuming the matched value is already in `scrut_slot`,
    /// recording `(dst_slot, parent_slot, field_idx)` projections in `extracts`.
    fn bind_pattern_extracts(
        &mut self,
        pat_node: u32,
        expected_ty: u32,
        mult: u8,
        scrut_slot: u16,
        extracts: &mut Vec<Extract>,
        depth: u32,
    ) {
        if pat_node == NO_NODE || (pat_node as usize) >= self.ast.tag.len() {
            return;
        }
        assert!(
            depth <= 65_536,
            "stage4 check: pattern extraction recursion exceeded 65,536 frames (cycle at AST node {pat_node})"
        );
        let idx = pat_node as usize;
        let tag = self.ast.tag[idx];
        let a = self.ast.data_a[idx];
        let b = self.ast.data_b[idx];
        let tok = self.ast.tok[idx];
        match tag {
            AST_PAT_VAR => {
                let h = self.tokens.hash[tok as usize];
                self.bind_local_at(h, scrut_slot, expected_ty, mult);
            }
            AST_PAT_AS => {
                let h = self.tokens.hash[tok as usize];
                self.bind_local_at(h, scrut_slot, expected_ty, mult);
                self.bind_pattern_extracts(b, expected_ty, mult, scrut_slot, extracts, depth + 1);
            }
            AST_PAT_ANN => {
                self.bind_pattern_extracts(a, expected_ty, mult, scrut_slot, extracts, depth + 1);
            }
            AST_PAT_TUPLE | AST_PAT_LIST | AST_PAT_CON | AST_PAT_RECORD => {
                // The pattern proves the particular variant. Field 0 of
                // another variant may have a completely different type.
                if tag == AST_PAT_CON && self.decision_tag(tok).is_some() { return; }
                let ctor = if matches!(tag, AST_PAT_CON | AST_PAT_RECORD) { self.member(tok) } else { None };
                let record = ctor.and_then(|id| {
                    let def = self.hdr.defs[id as usize];
                    (def.decl_tag == AST_DECL_RECORD).then_some(GlobalId {
                        module: def.mod_id, member: def.name_hash,
                    })
                });
                let variant = ctor.and_then(|id| self.hdr.variant_fields.get(&id));
                for k in 0..(b as usize) {
                    let Some((sub, field_idx)) = self.pattern_field(idx, k, expected_ty) else { continue; };
                    let projected = variant.and_then(|fields| fields.get(field_idx)).copied()
                        .unwrap_or(crate::projections::Field::Unknown);
                    if sub == NO_NODE || (sub as usize) >= self.ast.tag.len() {
                        continue;
                    }
                    let stag = self.ast.tag[sub as usize];
                    if stag == AST_PAT_WILD {
                        continue;
                    }
                    let sub_ty = self.projected_type(expected_ty, field_idx)
                        .unwrap_or_else(|| self.cells.fresh_var());
                    let sub_slot = self.alloc_anon_slot();
                    // Guard and body share the projection and its nominal evidence.
                    let p = self.chunk.push(CORE_LOCAL, CT_PTR, 0, scrut_slot as u32, 0);
                    if let Some(record) = record { self.chunk.nominals.push((p, crate::projections::TypeName::Declared(record))); }
                    let param = match projected {
                        crate::projections::Field::Parameter(i) => u16::try_from(i + 1).unwrap_or(0),
                        _ => 0,
                    };
                    let proj = self.chunk.push(CORE_PROJ, CT_I64, param, p, field_idx as u32);
                    if let crate::projections::Field::Named(id) = projected {
                        self.chunk.nominals.push((proj, id));
                    }
                    extracts.push(Extract { dst: sub_slot, projection: proj });
                    self.bind_pattern_extracts(sub, sub_ty, MULT_MANY, sub_slot, extracts, depth + 1);
                }
            }
            _ => {}
        }
    }

    #[inline]
    fn decision_tag(&self, tok: u32) -> Option<u32> {
        // Dec carries an erased proof. Its runtime tags follow the
        // builtin declaration order. Local constructors take precedence.
        let tag = match self.tokens.hash[tok as usize] {
            H_YES => 0,
            H_NO => 1,
            _ => return None,
        };
        self.member(tok).is_none().then_some(tag)
    }

    fn decide_word(&mut self, predicate: u32, depth: u32) -> Option<(u32, u32)> {
        let p = predicate as usize;
        if self.ast.tag.get(p) != Some(&AST_EXPR_APP) { return None; }
        let head = self.ast.data_a[p] as usize;
        if self.ast.tag.get(head) != Some(&AST_EXPR_CON) { return None; }
        let tok = self.ast.tok[head];
        if self.tokens.hash[tok as usize] != H_NONZERO || self.member(tok).is_some() { return None; }
        let operand = self.ast.data_b[p] as usize;
        match self.ast.tag.get(operand)? {
            &AST_EXPR_VAR => {
                let name = self.tokens.hash[self.ast.tok[operand] as usize];
                let binding = self.locals.iter().rev().find(|l| l.name_hash == name)?;
                if !matches!(self.cells.resolve(binding.ty), TID_INT | TID_UINT | TID_U8) { return None; }
            }
            &AST_EXPR_LIT_INT if self.integer_bits(self.ast.tok[operand]) <= u64::MAX as u128 => {}
            _ => return None,
        }
        let (word, _) = self.check_expr(operand as u32, depth + 1);
        let zero = self.chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
        // A zero operand selects No (1), a nonzero operand Yes (0).
        let tag = self.chunk.push(CORE_PRIMOP, CT_I64, PRIM_EQ, word, zero);
        Some((tag, TID_INT))
    }

    #[inline]
    fn pattern_head(&self, pat: u32) -> (u16, u32) {
        let i = pat as usize;
        let Some(&kind) = self.ast.tag.get(i) else { return (ALT_KIND_WILDCARD, 0) };
        let tok = self.ast.tok[i];
        match kind {
            AST_PAT_LIT if self.tokens.kind[tok as usize] == crate::slab::TOK_CHAR =>
                (ALT_KIND_INT, self.decode_char_tok(tok)),
            AST_PAT_LIT => (ALT_KIND_INT, self.parse_i64_tok(tok) as u32),
            AST_PAT_LIST => (ALT_KIND_CTOR, if self.ast.data_b[i] == 0 { LIST_NIL_TAG } else { LIST_CONS_TAG }),
            AST_PAT_CON => if let Some(tag) = self.decision_tag(tok) {
                (ALT_KIND_INT, tag)
            } else { match self.tokens.hash[tok as usize] {
                crate::parser::H_LIST_CONS | H_OP_CONS => (ALT_KIND_CTOR, LIST_CONS_TAG),
                H_TRUE => (ALT_KIND_INT, 1),
                H_FALSE => (ALT_KIND_INT, 0),
                hash => (ALT_KIND_CTOR, self.member(tok).map_or(hash as u32,
                    |id| self.hdr.defs[id as usize].ctor_tag as u32)),
            } },
            _ => (ALT_KIND_WILDCARD, 0),
        }
    }

    // Build tests from the inside out. A constructor must match before
    // projecting its fields, and every pattern must match before its guard.
    // Plain outer tags use the shared case dispatch, with no extra Core.
    fn pattern_condition(&mut self, pat: u32, value: u32, ty: u32, mut tail: Option<u32>, outer: bool) -> Option<u32> {
        let i = pat as usize;
        let kind = *self.ast.tag.get(i)?;
        if matches!(kind, AST_PAT_CON | AST_PAT_TUPLE | AST_PAT_LIST | AST_PAT_RECORD) {
            for k in (0..self.ast.data_b[i] as usize).rev() {
                let Some((sub, slot)) = self.pattern_field(i, k, ty) else { continue; };
                if matches!(self.ast.tag.get(sub as usize), Some(&AST_PAT_VAR) | Some(&AST_PAT_WILD)) { continue; }
                let field = self.chunk.push(CORE_PROJ, CT_I64, 0, value, slot as u32);
                let child_ty = self.projected_type(ty, slot).unwrap_or(TID_ANY);
                tail = self.pattern_condition(sub, field, child_ty, tail, false);
            }
        }
        let tok = self.ast.tok[i];
        let test = if kind == AST_PAT_LIT && self.tokens.kind[tok as usize] == crate::slab::TOK_STR {
            let literal = self.string_literal(tok);
            self.string_eq(value, literal, false, true)
        } else {
            if outer && tail.is_none() { return None; }
            let (kind, tag) = self.pattern_head(pat);
            if kind == ALT_KIND_WILDCARD { return tail; }
            let lhs = if kind == ALT_KIND_CTOR {
                self.chunk.push(CORE_CTOR_TAG, CT_I64, 0, value, 0)
            } else { value };
            let rhs = self.chunk.push(CORE_LIT_INT, CT_I64, 0, tag, 0);
            self.chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_EQ, lhs, rhs)
        };
        if let Some(next) = tail {
            let no = self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, 0, 0);
            let (start, count) = self.chunk.push_extra(&[test, next, no]);
            Some(self.chunk.push(CORE_IF, CT_BOOL, 0, start, count))
        } else { Some(test) }
    }

    fn check_arm(&mut self, patterns: &[u32], inputs: &[(u16, u32, u8, u32)],
                 rhs: u32, depth: u32, expected_ty: u32, res_ty: u32) {
        let mark = self.locals.len();
        let mut extracts = Vec::new();
        for (&pat, &(slot, ty, mult, _)) in patterns.iter().zip(inputs) {
            // Constructor matching reads list tags even if no field is bound.
            if matches!(self.ast.tag.get(pat as usize), Some(&AST_PAT_LIST | &AST_PAT_CON)) {
                let resolved = self.cells.resolve(ty);
                let (tag, _, origin) = self.cells.inspect(&self.hdr.global_types, resolved);
                if tag == TY_LIST && origin != 0 {
                    self.cells.join_literals(origin, 0);
                }
            }
            self.bind_pattern_extracts(pat, ty, mult, slot, &mut extracts, 0);
        }
        let (rhs, guard) = if self.ast.tag.get(rhs as usize) == Some(&AST_EXPR_GUARDED) {
            let (test, ty) = self.check_expr(self.ast.data_a[rhs as usize], depth + 1);
            self.cells.unify(&self.hdr.global_types, ty, TID_BOOL, 0);
            (self.ast.data_b[rhs as usize], Some(self.wrap_extracts(&extracts, test, CT_BOOL)))
        } else { (rhs, None) };
        let (mut cr, tr) = self.check_value_as(rhs, depth + 1, expected_ty);
        self.exit_scope(mark);
        self.chunk.unifications += 1;
        self.join_literal_types(res_ty, tr);
        let _ = self.cells.unify(&self.hdr.global_types, res_ty, tr, 0);
        let alt_rep = self.cells.core_rep(&self.hdr.global_types, tr);
        cr = self.wrap_extracts(&extracts, cr, alt_rep);

        // Dispatch on the first input, guarding any remaining patterns
        // left to right before evaluating projections in the body.
        let mut condition = guard;
        for i in (0..patterns.len()).rev() {
            condition = self.pattern_condition(patterns[i], inputs[i].3, inputs[i].1, condition, i == 0);
        }
        let alt_c = if let Some(test) = condition {
            self.chunk.push(CORE_GUARDED_ALT, CT_I64, 0, test, cr)
        } else {
            let (kind, tag) = self.pattern_head(patterns[0]);
            self.chunk.push(CORE_ALT, CT_I64, kind, tag, cr)
        };
        self.scratch.push(alt_c);
    }

    fn finish_case(&mut self, base: usize, res_ty: u32) -> u32 {
        let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
        self.scratch.truncate(base);
        let rep = self.cells.core_rep(&self.hdr.global_types, res_ty);
        self.chunk.push(CORE_CASE, rep, 0, es, el)
    }

    fn wrap_extracts(&mut self, extracts: &[Extract], mut body: u32, body_rep: u8) -> u32 {
        for field in extracts.iter().rev() {
            body = self.chunk.push(CORE_LET, body_rep, field.dst, field.projection, body);
        }
        body
    }

    #[inline]
    fn is_local_bound(&self, h: u64) -> bool {
        if self.locals.iter().any(|l| l.name_hash == h) {
            return true;
        }
        let mut scope = self.capture_ctx.as_deref();
        while let Some(ctx) = scope {
            if ctx.outer_locals.iter().any(|l| l.name_hash == h) { return true; }
            scope = ctx.parent.as_deref();
        }
        false
    }

    /// Check ownership invariants for bindings popped at scope exit.
    #[inline]
    fn exit_scope(&mut self, mark: usize) {
        for b in &self.locals[mark..] {
            if b.mult == MULT_LINEAR && b.uses != 1 {
                self.ownership_ok = false;
                self.chunk.ownership_violations += 1;
            } else if b.mult == MULT_AFFINE && b.uses > 1 {
                self.ownership_ok = false;
                self.chunk.ownership_violations += 1;
            }
        }
        self.locals.truncate(mark);
    }

    fn lower_reference(&mut self, target: Option<u32>, tok: u32, constructor: bool) -> (u32, u32) {
        let Some(def_id) = target else {
            let node = if constructor {
                let name = self.tokens.hash.get(tok as usize).copied().unwrap_or(0);
                self.chunk.push(CORE_CTOR, CT_PTR, 0, name as u32, NO_NODE)
            } else {
                self.chunk.push(CORE_GLOBAL, CT_I64, 0, u32::MAX, tok)
            };
            return (node, self.cells.fresh_var());
        };
        let info = self.hdr.defs[def_id as usize];
        let ty = self.hdr.global_types.scheme_body(info.scheme_ty);
        let rep = self.cells.core_rep(&self.hdr.global_types, ty);
        self.chunk.resolved_refs += 1;
        let node = if constructor {
            self.chunk.push(CORE_CTOR, rep, info.arity, info.ctor_tag as u32, def_id)
        } else {
            self.is_leaf = false;
            let thunk = info.arity == 0 && (matches!(info.decl_tag, AST_DECL_VAL_DEF | AST_DECL_COREC | AST_DECL_PRIM)
                || self.hdr.runtime_imports.contains_key(&def_id));
            self.chunk.push(CORE_GLOBAL, rep, u16::from(thunk), def_id, 0)
        };
        (node, ty)
    }

    fn named_type(&self, module: usize, node: u32) -> Option<GlobalId> {
        crate::projections::named_type(&self.hdr.scopes[module], self.ast, self.tokens, node as usize)
    }

    fn primitive_type(&self, node: u32) -> Option<u32> {
        let i = self.ast.value_type(node as usize);
        let token = match *self.ast.tag.get(i)? {
            AST_TY_CON => self.ast.tok[i],
            AST_TY_QUAL => self.ast.data_b[i],
            _ => return None,
        };
        prim_type_from_hash(*self.tokens.hash.get(token as usize)?)
    }

    fn field_slot(&mut self, ty: u32, name: u64) -> Option<u32> {
        self.field(ty, name).map(|(slot, _)| slot)
    }

    fn field(&mut self, ty: u32, name: u64) -> Option<(u32, Option<(usize, u32)>)> {
        let mut head = self.cells.resolve(ty);
        loop {
            let (tag, id, _) = self.cells.inspect(&self.hdr.global_types, head);
            match tag {
                TY_CON if id != u32::MAX => {
                    let &(slot, node) = self.hdr.record_fields.get(&(id, name))?;
                    let owner = self.ast.decl_metas[id as usize].mod_id;
                    return Some((slot, Some((owner as usize, node))));
                }
                TY_APP => head = self.cells.resolve(id),
                _ => return self.hdr.field_indices.get(name).filter(|&slot| slot != u32::MAX).map(|slot| (slot, None)),
            }
        }
    }

    fn member(&self, tok: u32) -> Option<u32> {
        let i = tok as usize;
        let h = *self.tokens.hash.get(i)?;
        if i >= 2 && self.tokens.kind[i - 1] == crate::slab::TOK_QUAL_SLASH {
            let id = self.hdr.scopes[self.mod_id].qualified(self.tokens.hash[i - 2], h)?;
            self.hdr.definition(id)
        } else {
            self.resolve_global(h)
        }
    }

    fn bool_if(&mut self, cond: u32, yes: u32, no: u32) -> (u32, u32) {
        let (start, count) = self.chunk.push_extra(&[cond, yes, no]);
        (self.chunk.push(CORE_IF, CT_BOOL, 0, start, count), TID_BOOL)
    }

    // Inline direct Bool -> [] Bool -> Bool selectors. Only substitute a
    // suspended operand where the defining case actually demands it.
    fn bool_selector(&mut self, partial: u32, param: u32, rhs: u32) -> Option<(u32, u32)> {
        let p = partial as usize;
        if self.chunk.tag[p] != CORE_APP { return None; }
        let f = self.chunk.data_a[p] as usize;
        if self.chunk.tag[f] != CORE_GLOBAL { return None; }
        let info = self.hdr.defs.get(self.chunk.data_a[f] as usize)?;
        if info.decl_tag != AST_DECL_VAL_DEF || info.arity != 2 { return None; }
        let types = &self.hdr.global_types;
        let (tag, head, arg) = self.cells.inspect(types, param);
        if tag != TY_APP || arg != TID_BOOL
            || self.cells.inspect(types, head) != (TY_LIST, TID_ANY, 0)
            || self.cells.inspect(types, info.scheme_ty).1 != TID_BOOL { return None; }

        let ast = self.ast;
        let params = ast.data_a[info.root_node as usize] as usize;
        let body = info.body_node as usize;
        if ast.tag.get(params) != Some(&AST_PAT_TUPLE) || ast.data_b[params] != 2
            || ast.tag.get(body) != Some(&AST_EXPR_CASE) || ast.data_b[body] != 3 { return None; }
        let child = |node: usize, k: usize| ast.extra[ast.data_a[node] as usize + k] as usize;
        let name = |node: usize| self.tokens.hash[ast.tok[node] as usize];
        let (x, y, scrut) = (child(params, 0), child(params, 1), child(body, 0));
        if ast.tag[x] != AST_PAT_VAR || ast.tag[y] != AST_PAT_VAR || name(x) == name(y)
            || ast.tag[scrut] != AST_EXPR_VAR || name(scrut) != name(x) { return None; }
        let mut arms = [None; 2];
        for k in 1..=2 {
            let alt = child(body, k);
            if ast.tag[alt] != AST_EXPR_CASE_ALT { return None; }
            let pat = ast.data_a[alt] as usize;
            let value = ast.data_b[alt] as usize;
            if ast.tag[pat] != AST_PAT_CON { return None; }
            let index = match name(pat) { H_TRUE => 1, H_FALSE => 0, _ => return None };
            arms[index] = Some(match (ast.tag[value], name(value)) {
                (AST_EXPR_VAR, h) if h == name(y) => rhs,
                (AST_EXPR_CON, h @ (H_TRUE | H_FALSE)) =>
                    self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, u32::from(h == H_TRUE), 0),
                _ => return None,
            });
        }
        Some(self.bool_if(self.chunk.data_b[p], arms[1]?, arms[0]?))
    }

    fn apply(&mut self, (cf, tf): (u32, u32), (ca, ta): (u32, u32)) -> (u32, u32) {
        self.is_leaf = false;
        let global = &self.hdr.global_types;
        let head = self.cells.resolve(tf);
        let (tag, param, result) = self.cells.inspect(global, head);
        if tag == TY_ARROW && result == TID_BOOL && param != TID_BOOL {
            if let Some(selected) = self.bool_selector(cf, param, ca) {
                return selected;
            }
        }
        // A known arrow already has a result. Keep it even if the argument
        // produces a warning and avoid two local type nodes per application.
        let (ret_ty, valid) = if tag == TY_ARROW {
            (result, self.cells.unify(global, param, ta, 0))
        } else {
            let result = self.cells.fresh_var();
            let arrow = self.cells.mk_arrow(ta, result);
            (result, self.cells.unify(global, head, arrow, 0))
        };
        self.chunk.unifications += 1;
        if !valid {
            self.chunk.type_warnings += 1;
        }
        let rep = self.cells.core_rep(&self.hdr.global_types, ret_ty);
        // A Cinch arrow consumes a closure with an environment argument.
        // Native callback slots instead retain their raw code pointer.
        let ca = if tag == TY_ARROW && matches!(self.chunk.tag[ca as usize], CORE_GLOBAL | CORE_CTOR)
            && self.cells.inspect(global, param).0 == TY_ARROW {
            self.close_application(ca, ta)
        } else { ca };
        let c = self.chunk.push(CORE_APP, rep, 0, cf, ca);
        (c, ret_ty)
    }

    fn string_literal(&mut self, tok: u32) -> u32 {
        let off = self.tokens.off[tok as usize];
        let len = self.tokens.len[tok as usize] as u32;
        self.chunk.push(CORE_LIT_STR, CT_PTR, 0, off, len)
    }

    // Keep literal operands in rodata. A dynamic String either uses that
    // same layout or wraps a Bytes value via the resolved constructor.
    fn string_eq(&mut self, lhs: u32, rhs: u32, left_literal: bool, right_literal: bool) -> u32 {
        use crate::runtime_abi::{RT_BUF_EQ, RT_BUF_LITERAL_EQ, RT_LITERAL_EQ};
        self.is_leaf = false;
        let (op, left, right) = if self.hdr.string_constructor.is_none() {
            (RT_LITERAL_EQ, lhs, rhs)
        } else {
            match (left_literal, right_literal) {
                (true, true) => (RT_LITERAL_EQ, lhs, rhs),
                (true, false) => (RT_BUF_LITERAL_EQ, self.chunk.push(CORE_PROJ, CT_PTR, 0, rhs, 0), lhs),
                (false, true) => (RT_BUF_LITERAL_EQ, self.chunk.push(CORE_PROJ, CT_PTR, 0, lhs, 0), rhs),
                (false, false) => (RT_BUF_EQ, self.chunk.push(CORE_PROJ, CT_PTR, 0, lhs, 0),
                                   self.chunk.push(CORE_PROJ, CT_PTR, 0, rhs, 0)),
            }
        };
        let (start, count) = self.chunk.push_extra(&[left, right]);
        self.chunk.push(CORE_INTRINSIC, CT_BOOL, op, start, count)
    }

    fn lift_body(&mut self, tok: u32, body: u32, start: u32, arity: u16,
                 locals: u16, rep: u8, leaf: bool) -> u32 {
        let id = LIFTED_DEF_BIT | self.lifted_count;
        self.lifted_count += 1;
        self.chunk.fns.push(CoreFnMeta {
            def_id: id, mod_id: self.mod_id as u32, name_tok: tok, name_hash: 0,
            root_core: body, node_start: start, node_count: self.chunk.tag.len() as u32 - start,
            arity, local_count: locals, ret_rep: rep, effect_mask: self.effect_mask,
            is_leaf: u8::from(leaf), ownership_ok: 1,
        });
        id
    }

    // Only close a complete expression, never an intermediate application
    // in the spine of a direct call. Captures are evaluated once, in order.
    fn close_application(&mut self, root: u32, result_ty: u32) -> u32 {
        let mut head = root as usize;
        let mut supplied = 0;
        while self.chunk.tag[head] == CORE_APP {
            supplied += 1;
            head = self.chunk.data_a[head] as usize;
        }
        let tag = self.chunk.tag[head];
        let a = self.chunk.data_a[head];
        let b = self.chunk.data_b[head];
        let local = matches!(tag, CORE_LOCAL | CORE_PROJ);
        let (total, name_tok) = if tag == CORE_PROJ {
            (usize::from(self.chunk.aux[head]), 0)
        } else if local {
            let Some(binding) = self.locals.iter().rev()
                .find(|l| u32::from(l.slot) == a) else { return root };
            if let Some(index) = binding.closure {
                let lifted = self.chunk.fns[index.get() as usize - 1];
                (lifted.arity as usize - 1, lifted.name_tok)
            } else {
                // A function parameter has no lifted body in this scope.
                // Its declared arrows still specify the indirect call ABI.
                let mut ty = self.cells.resolve(binding.ty);
                let mut arity = 0;
                while let (TY_ARROW, _, result) = self.cells.inspect(&self.hdr.global_types, ty) {
                    arity += 1;
                    ty = result;
                }
                (arity, 0)
            }
        } else {
            let target = match tag {
                CORE_CTOR => b,
                CORE_GLOBAL => a,
                _ => return root,
            };
            let Some(info) = self.hdr.defs.get(target as usize) else { return root };
            (info.arity as usize, info.name_tok)
        };
        // The native entry consumes only its declared arguments. When
        // it returns a closure, apply the rest to that value, retaining
        // any arguments still missing from the closure's signature.
        let (head, supplied, total, local) = if supplied > total && tag == CORE_GLOBAL
            && total > 0 && self.hdr.defs[a as usize].decl_tag == AST_DECL_VAL_DEF {
            let extra = supplied - total;
            let mut call = root as usize;
            for _ in 0..extra { call = self.chunk.data_a[call] as usize; }
            if self.chunk.rep[call] != CT_CLOSURE { return root; }
            let mut ty = self.cells.resolve(result_ty);
            let mut remaining = 0;
            while let (TY_ARROW, _, next) = self.cells.inspect(&self.hdr.global_types, ty) {
                remaining += 1;
                ty = next;
            }
            if remaining == 0 {
                // A let separates the two application spines for IR lowering.
                let slot = self.alloc_anon_slot();
                let mut body = self.chunk.push(CORE_LOCAL, CT_CLOSURE, 0, slot.into(), 0);
                let base = self.scratch.len();
                let mut at = root as usize;
                while at != call {
                    self.scratch.push(at as u32);
                    at = self.chunk.data_a[at] as usize;
                }
                for &node in self.scratch[base..].iter().rev() {
                    let i = node as usize;
                    body = self.chunk.push(CORE_APP, self.chunk.rep[i], 0, body, self.chunk.data_b[i]);
                }
                self.scratch.truncate(base);
                return self.chunk.push(CORE_LET, self.chunk.rep[root as usize], slot, call as u32, body);
            }
            (call, extra, extra + remaining, true)
        } else {
            (head, supplied, total, local)
        };
        if supplied >= total { return root; }
        let base = self.scratch.len();
        // An indirect callee has its own environment. Capture the closure
        // itself before the supplied arguments and call it through that slot.
        if local { self.scratch.push(head as u32); }
        let first = self.scratch.len();
        let mut at = root as usize;
        for _ in 0..supplied {
            self.scratch.push(self.chunk.data_b[at]);
            at = self.chunk.data_a[at] as usize;
        }
        self.scratch[first..].reverse();
        let (captures, count) = self.chunk.push_extra(&self.scratch[base..]);
        self.scratch.truncate(base);
        let start = self.chunk.tag.len() as u32;
        let mut body = if local {
            let env = self.chunk.push(CORE_LOCAL, CT_PTR, 0, 0, 0);
            self.chunk.push(CORE_PROJ, CT_CLOSURE, 0, env, 2)
        } else {
            self.chunk.push(tag, CT_PTR, self.chunk.aux[head], a, b)
        };
        for k in 0..total {
            let arg = if k < supplied {
                let env = self.chunk.push(CORE_LOCAL, CT_PTR, 0, 0, 0);
                self.chunk.push(CORE_PROJ, CT_I64, 0, env, (k + 2 + usize::from(local)) as u32)
            } else {
                self.chunk.push(CORE_LOCAL, CT_I64, 0, (k - supplied + 1) as u32, 0)
            };
            body = self.chunk.push(CORE_APP, CT_I64, 0, body, arg);
        }
        let arity = u16::try_from(total - supplied + 1).expect("closure arity exceeds Core slot range");
        let id = self.lift_body(name_tok, body, start, arity, arity, CT_I64, false);
        self.is_leaf = false;
        self.chunk.push(CORE_CLOSURE, CT_CLOSURE, count as u16, id, captures)
    }

    fn check_expr(&mut self, node: u32, depth: u32) -> (u32, u32) {
        self.check_value_as(node, depth, TID_ANY)
    }

    fn check_value_as(&mut self, node: u32, depth: u32, expected_ty: u32) -> (u32, u32) {
        let (root, mut ty) = self.check_expr_as(node, depth, expected_ty);
        if expected_ty == TID_BYTES && ty != TID_BYTES && node != NO_NODE {
            ty = self.resolve_byte_literal(node, ty);
        }
        if self.checking_byte_element && expected_ty == TID_U8 && node != NO_NODE && self.cells.resolve(ty) != TID_U8 {
            self.byte_error(self.ast.tok[node as usize], "expected a U8 element in Bytes literal");
        }
        let root = match self.chunk.tag[root as usize] {
            CORE_APP | CORE_GLOBAL | CORE_CTOR => self.close_application(root, ty),
            _ => root,
        };
        (root, ty)
    }

    fn check_expr_as(&mut self, node: u32, depth: u32, expected_ty: u32) -> (u32, u32) {
        if node == NO_NODE || (node as usize) >= self.ast.tag.len() {
            let c = self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
            return (c, TID_UNIT);
        }
        assert!(
            depth <= 1_000_000,
            "stage4 check: expression checking recursion exceeded 1,000,000 frames (cycle at AST node {node})"
        );
        let idx = node as usize;
        let tag = self.ast.tag[idx];
        let a = self.ast.data_a[idx];
        let b = self.ast.data_b[idx];
        let tok = self.ast.tok[idx];

        match tag {
            AST_EXPR_LIT_INT => {
                let val = self.integer_bits(tok);
                if expected_ty == TID_WIDE {
                    let lo = self.chunk.push(CORE_LIT_INT, CT_I64, 0, val as u32, (val >> 32) as u32);
                    let hi = self.chunk.push(CORE_LIT_INT, CT_I64, 0, (val >> 64) as u32, (val >> 96) as u32);
                    let (start, count) = self.chunk.push_extra(&[lo, hi]);
                    return (self.chunk.push(CORE_TUPLE, CT_PTR, 0, start, count), TID_WIDE);
                }
                let lo = val as u32;
                let hi = ((val as u64) >> 32) as u32;
                let c = self.chunk.push(CORE_LIT_INT, CT_I64, 0, lo, hi);
                if self.checking_byte_element && expected_ty == TID_U8 {
                    self.validate_byte_token(tok);
                }
                (c, if matches!(expected_ty, TID_UINT | TID_U8) { expected_ty } else { TID_INT })
            }
            AST_EXPR_LIT_FLOAT => {
                let off = self.tokens.off[tok as usize] as usize;
                let len = self.tokens.len[tok as usize] as usize;
                let v = std::str::from_utf8(&self.src[off..off + len])
                    .ok()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(0.0);
                let bits = v.to_bits();
                let c = self.chunk.push(CORE_LIT_FLOAT, CT_F64, 0, bits as u32, (bits >> 32) as u32);
                (c, TID_FLOAT)
            }
            AST_EXPR_LIT_STR => {
                let c = self.string_literal(tok);
                if let Some(id) = self.hdr.string_constructor {
                    self.is_leaf = false;
                    let (start, count) = self.chunk.push_extra(&[c]);
                    let buf = self.chunk.push(CORE_INTRINSIC, CT_PTR, crate::runtime_abi::RT_STR_TO_BUF, start, count);
                    let tag = self.hdr.defs[id as usize].ctor_tag as u32;
                    let ctor = self.chunk.push(CORE_CTOR, CT_PTR, 1, tag, id);
                    (self.chunk.push(CORE_APP, CT_PTR, 0, ctor, buf), TID_STR)
                } else {
                    (c, TID_STR)
                }
            }
            AST_EXPR_LIT_CHAR => {
                let ch = self.decode_char_tok(tok);
                let c = self.chunk.push(CORE_LIT_CHAR, CT_I64, 0, ch, 0);
                (c, TID_CHAR)
            }
            AST_EXPR_VAR => {
                let h = self.tokens.hash[tok as usize];
                // Lexical scope lookup (reverse scan — small N, L1 resident!)
                for i in (0..self.locals.len()).rev() {
                    if self.locals[i].name_hash == h {
                        self.locals[i].uses = self.locals[i].uses.saturating_add(1);
                        let slot = self.locals[i].slot;
                        let ty = self.locals[i].ty;
                        let rep = self.cells.core_rep(&self.hdr.global_types, ty);
                        self.chunk.resolved_refs += 1;
                        let c = self.chunk.push(CORE_LOCAL, rep, 0, slot as u32, 0);
                        return (c, ty);
                    }
                }
                // Free-variable capture inside a lifted lambda!
                if let Some(ref mut ctx) = self.capture_ctx {
                    if let Some(binding) = ctx.capture(h, &mut self.locals, &mut self.next_slot) {
                        let inner_slot = binding.slot;
                        let ty = binding.ty;
                        let rep = self.cells.core_rep(&self.hdr.global_types, ty);
                        self.chunk.resolved_refs += 1;
                        let c = self.chunk.push(CORE_LOCAL, rep, 0, inner_slot as u32, 0);
                        return (c, ty);
                    }
                }
                // 0-arity built-in runtime intrinsics (`cli-argc`, `time-now-ns`)
                // Surface parMap takes a list. A single worker can use the
                // standard ordered map directly, without array conversions.
                let target = self.resolve_global(h).or_else(|| {
                    if h == fnv1a(b"parMap") { self.hdr.list_map } else { None }
                });
                if let (None, Some((rt_id, 0))) = (target, lookup_rt_intrinsic(h)) {
                    self.is_leaf = false;
                    let c = self.chunk.push(CORE_INTRINSIC, CT_I64, rt_id, 0, 0);
                    return (c, TID_INT);
                }
                self.lower_reference(target, tok, false)
            }
            AST_EXPR_CON => {
                let h = self.tokens.hash[tok as usize];
                if h == H_TRUE || h == H_FALSE {
                    let c = self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, if h == H_TRUE { 1 } else { 0 }, 0);
                    return (c, TID_BOOL);
                }
                self.lower_reference(self.resolve_global(h), tok, true)
            }
            AST_EXPR_QUAL => {
                let target = self.member(b);
                let constructor = self.tokens.kind.get(b as usize) == Some(&crate::slab::TOK_CON);
                self.lower_reference(target, b, constructor)
            }
            AST_EXPR_APP => {
                // Fast-path: named record construction `Foo { b = ..., a = ... }`
                if (a as usize) < self.ast.tag.len()
                    && matches!(self.ast.tag[a as usize], AST_EXPR_CON | AST_EXPR_QUAL)
                    && (b as usize) < self.ast.tag.len()
                    && self.ast.tag[b as usize] == AST_EXPR_RECORD
                {
                    let head = a as usize;
                    let name = if self.ast.tag[head] == AST_EXPR_QUAL { self.ast.data_b[head] } else { self.ast.tok[head] };
                    let ty = self.member(name).map_or(TID_ANY, |id| self.hdr.defs[id as usize].scheme_ty);
                    return self.check_expr_as(b, depth + 1, ty);
                }
                // Fast-path: saturated built-in scalar primitive / runtime intrinsic / cast call!
                {
                    let mut head = node;
                    let mut args_rev = [NO_NODE; 8];
                    let mut argc = 0usize;
                    while (head as usize) < self.ast.tag.len()
                        && self.ast.tag[head as usize] == AST_EXPR_APP
                        && argc < 8
                    {
                        args_rev[argc] = self.ast.data_b[head as usize];
                        head = self.ast.data_a[head as usize];
                        argc += 1;
                    }
                    if (head as usize) < self.ast.tag.len() && self.ast.tag[head as usize] == AST_EXPR_VAR {
                        let htok = self.ast.tok[head as usize];
                        let hh = self.tokens.hash[htok as usize];
                        if !self.is_local_bound(hh) && self.resolve_global(hh).is_none() {
                            if hh == H_DECIDE && argc == 1 {
                                if let Some(decision) = self.decide_word(args_rev[0], depth) {
                                    return decision;
                                }
                            }
                            if argc == 1 && is_identity_cast_fn(hh) {
                                return self.check_expr(args_rev[0], depth + 1);
                            }
                            if let Some((prim_op, pa)) = lookup_prim_fn(hh) {
                                if argc == pa as usize {
                                    if pa == 1 {
                                        let (c0, t0) = self.check_expr(args_rev[0], depth + 1);
                                        let c = self.chunk.push(CORE_PRIMOP, CT_I64, prim_op, c0, NO_CORE);
                                        return (c, t0);
                                    } else {
                                        let (c0, t0) = self.check_expr(args_rev[1], depth + 1);
                                        let (c1, _t1) = self.check_expr(args_rev[0], depth + 1);
                                        let c = self.chunk.push(CORE_PRIMOP, CT_I64, prim_op, c0, c1);
                                        return (c, t0);
                                    }
                                }
                            }
                            if hh == fnv1a(b"ioRead") && argc == 1 {
                                if let Some(ctors) = self.hdr.option_constructors(self.mod_id as usize) {
                                    let (size, _) = self.check_expr(args_rev[0], depth + 1);
                                    let slot = self.alloc_anon_slot();
                                    self.is_leaf = false;
                                    let count = self.chunk.push(CORE_LOCAL, CT_I64, 0, slot.into(), 0);
                                    let buffer = self.alloc_anon_slot();
                                    let result = read_stdin(self.chunk, self.hdr, count, buffer, ctors);
                                    return (self.chunk.push(CORE_LET, CT_PTR, slot, size, result), TID_ANY);
                                }
                            }
                            if let Some((rt_id, ra)) = lookup_rt_intrinsic(hh) {
                                if argc == ra as usize {
                                    self.is_leaf = false;
                                    let base = self.scratch.len();
                                    for i in (0..argc).rev() {
                                        // The parallel runtime passes this entry directly
                                        // to pthread_create, which has no closure argument.
                                        let (ca, _) = if rt_id == crate::runtime_abi::RT_PAR_FOR && i == 1 {
                                            self.check_expr_as(args_rev[i], depth + 1, TID_ANY)
                                        } else {
                                            self.check_expr(args_rev[i], depth + 1)
                                        };
                                        self.scratch.push(ca);
                                    }
                                    let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
                                    self.scratch.truncate(base);
                                    let (rep, ty) = if rt_id == crate::runtime_abi::RT_IO_WRITE {
                                        (CT_UNIT, TID_UNIT)
                                    } else {
                                        (CT_I64, TID_INT)
                                    };
                                    let c = self.chunk.push(CORE_INTRINSIC, rep, rt_id, es, el);
                                    return (c, ty);
                                }
                            }
                        }
                    }
                }
                let (cf, tf) = self.check_expr_as(a, depth + 1, TID_ANY);
                let head = self.cells.resolve(tf);
                let (tag, param, _) = self.cells.inspect(&self.hdr.global_types, head);
                let expected = if tag == TY_ARROW { self.cells.resolve(param) } else { TID_ANY };
                let arg = if expected == TID_BYTES {
                    self.check_value_as(b, depth + 1, expected)
                } else if self.ast.tag.get(b as usize) == Some(&AST_EXPR_LIT_INT) {
                    self.check_expr_as(b, depth + 1, expected)
                } else { self.check_expr(b, depth + 1) };
                self.apply((cf, tf), arg)
            }
            AST_EXPR_BINOP => {
                let oh = self.tokens.hash[tok as usize];
                let resolved = self.resolve_global(oh);
                let operator = resolved.filter(|&id| {
                    let def = &self.hdr.defs[id as usize];
                    def.decl_tag == AST_DECL_VAL_DEF && def.arity == 2
                });
                let equality = operator.is_none() && matches!(oh, H_OP_EQ | H_OP_NEQ);
                let mut operand = |node: u32| {
                    if equality && self.ast.tag.get(node as usize) == Some(&AST_EXPR_LIT_STR) {
                        (self.string_literal(self.ast.tok[node as usize]), TID_STR, true)
                    } else {
                        let (c, ty) = self.check_expr(node, depth + 1);
                        (c, ty, false)
                    }
                };
                let (cl, tl, left_literal) = operand(a);
                let (cr, tr, right_literal) = operand(b);
                if let Some(id) = operator {
                    let f = self.lower_reference(Some(id), tok, false);
                    let partial = self.apply(f, (cl, tl));
                    return self.apply(partial, (cr, tr));
                }
                // Compare an out-of-word bound before its high bits are
                // discarded. Both signed and unsigned scalar words are
                // smaller than every positive literal wider than u64.
                if matches!(oh, H_OP_LT | H_OP_LE | H_OP_GT | H_OP_GE | H_OP_EQ | H_OP_NEQ)
                    && self.cells.resolve(tl) != TID_WIDE && self.cells.resolve(tr) != TID_WIDE {
                    let literal = |node: u32| {
                        let i = node as usize;
                        (self.ast.tag.get(i) == Some(&AST_EXPR_LIT_INT))
                            .then(|| self.integer_bits(self.ast.tok[i]))
                    };
                    let (l, r) = (literal(a), literal(b));
                    if l.max(r).is_some_and(|x| x > u64::MAX as u128) {
                        let order = l.cmp(&r);
                        let yes = match oh {
                            H_OP_LT => order.is_lt(), H_OP_LE => order.is_le(),
                            H_OP_GT => order.is_gt(), H_OP_GE => order.is_ge(),
                            H_OP_EQ => order.is_eq(), _ => order.is_ne(),
                        };
                        let value = self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, u32::from(yes), 0);
                        // Preserve evaluation and traps of a nonliteral operand.
                        if l.is_some() && r.is_some() { return (value, TID_BOOL); }
                        let slot = self.alloc_anon_slot();
                        let expr = if l.is_none() { cl } else { cr };
                        return (self.chunk.push(CORE_LET, CT_BOOL, slot, expr, value), TID_BOOL);
                    }
                }
                if equality && (self.cells.resolve(tl) == TID_STR || self.cells.resolve(tr) == TID_STR) {
                    let eq = self.string_eq(cl, cr, left_literal, right_literal);
                    let result = if oh == H_OP_NEQ {
                        self.chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NOT, eq, NO_CORE)
                    } else { eq };
                    return (result, TID_BOOL);
                }
                // Do not assume that equality on an unknown generic
                // operand is word equality. Retain the scalar operation
                // as a fallback until the dictionary pass has run.
                if equality {
                    if let Some(id) = resolved.filter(|&id| {
                        let def = &self.hdr.defs[id as usize];
                        def.decl_tag == AST_DECL_SIGNATURE && def.arity == 2
                    }) {
                        let op = if oh == H_OP_EQ { PRIM_EQ } else { PRIM_NEQ };
                        let method = self.chunk.push(CORE_GLOBAL, CT_PTR, 0, id, 0);
                        let partial = self.chunk.push(CORE_APP, CT_PTR, 0, method, cl);
                        let result = self.chunk.push(CORE_APP, CT_BOOL, op, partial, cr);
                        return (result, TID_BOOL);
                    }
                }
                let unsigned = matches!(self.cells.resolve(tl), TID_UINT | TID_U8) || matches!(self.cells.resolve(tr), TID_UINT | TID_U8);
                let numeric = if unsigned { TID_UINT } else { tl };
                let (prim_op, out_ty) = match oh {
                    H_OP_DIV if unsigned => (PRIM_UDIV, numeric),
                    H_OP_MOD if unsigned => (PRIM_UMOD, numeric),
                    H_OP_LT if unsigned => (PRIM_ULT, TID_BOOL),
                    H_OP_LE if unsigned => (PRIM_ULE, TID_BOOL),
                    H_OP_GT if unsigned => (PRIM_UGT, TID_BOOL),
                    H_OP_GE if unsigned => (PRIM_UGE, TID_BOOL),
                    H_OP_ADD => (PRIM_ADD, numeric),
                    H_OP_SUB => (PRIM_SUB, numeric),
                    H_OP_MUL => (PRIM_MUL, numeric),
                    H_OP_DIV => (PRIM_DIV, tl),
                    H_OP_MOD => (PRIM_MOD, tl),
                    H_OP_EQ => (PRIM_EQ, TID_BOOL),
                    H_OP_NEQ => (PRIM_NEQ, TID_BOOL),
                    H_OP_LT => (PRIM_LT, TID_BOOL),
                    H_OP_LE => (PRIM_LE, TID_BOOL),
                    H_OP_GT => (PRIM_GT, TID_BOOL),
                    H_OP_GE => (PRIM_GE, TID_BOOL),
                    H_OP_AND | H_OP_OR => {
                        let or = oh == H_OP_OR;
                        let literal = self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, or as u32, 0);
                        return if or { self.bool_if(cl, literal, cr) } else { self.bool_if(cl, cr, literal) };
                    }
                    crate::parser::H_LIST_CONS | H_OP_CONS => (PRIM_CONS, tr),
                    H_OP_APPEND => (PRIM_APPEND, tl),
                    _ => {
                        if let Some(id) = resolved.filter(|&id| {
                            let def = &self.hdr.defs[id as usize];
                            def.decl_tag == AST_DECL_SIGNATURE && def.arity == 2
                        }) {
                            let f = self.lower_reference(Some(id), tok, false);
                            let partial = self.apply(f, (cl, tl));
                            return self.apply(partial, (cr, tr));
                        }
                        (PRIM_CALL_OP, self.cells.fresh_var())
                    }
                };
                if prim_op <= PRIM_OR || (PRIM_ULT..=PRIM_UMOD).contains(&prim_op) {
                    self.chunk.unifications += 1;
                    let _ = self.cells.unify(&self.hdr.global_types, tl, tr, 0);
                }
                let rep = self.cells.core_rep(&self.hdr.global_types, out_ty);
                let c = self.chunk.push(CORE_PRIMOP, rep, prim_op, cl, cr);
                (c, out_ty)
            }
            AST_EXPR_NEG => {
                if self.checking_byte_element && expected_ty == TID_U8 {
                    self.byte_error(tok, "integer literal out of range for U8");
                }
                let (ci, ti) = self.check_expr(a, depth + 1);
                let rep = self.cells.core_rep(&self.hdr.global_types, ti);
                let c = self.chunk.push(CORE_NEG, rep, 0, ci, 0);
                (c, ti)
            }
            AST_EXPR_LAM => {
                let params = self.scratch.len();
                let mut cur_body = node;
                while (cur_body as usize) < self.ast.tag.len()
                    && self.ast.tag[cur_body as usize] == AST_EXPR_LAM
                {
                    self.scratch.push(self.ast.data_a[cur_body as usize]);
                    cur_body = self.ast.data_b[cur_body as usize];
                }
                let nparams = self.scratch.len() - params;
                let arity = u16::try_from(nparams + 1).expect("closure arity exceeds Core slot range");
                let saved_locals = std::mem::take(&mut self.locals);
                let saved_next_slot = self.next_slot;
                let saved_is_leaf = self.is_leaf;

                self.capture_ctx = Some(Box::new(OuterCaptureCtx {
                    parent: self.capture_ctx.take(),
                    outer_next_slot: saved_next_slot,
                    outer_locals: saved_locals,
                    captures: Vec::new(),
                }));
                self.is_leaf = true;

                // Slot 0 = env_ptr (closure struct pointer); slots 1..=nparams = lambda args!
                self.next_slot = arity;
                let lam_node_start = self.chunk.tag.len() as u32;
                let mut extracts = Vec::new();
                // A returned lambda consumes the remaining arrows of the
                // enclosing signature. Keep parameter types when lifting it.
                let mut result = expected_ty;
                for k in 0..nparams {
                    let arrow = self.cells.resolve(result);
                    let (tag, param, next) = self.cells.inspect(&self.hdr.global_types, arrow);
                    let pty = if tag == TY_ARROW {
                        result = next;
                        param
                    } else {
                        result = TID_ANY;
                        self.cells.fresh_var()
                    };
                    let pat = std::mem::replace(&mut self.scratch[params + k], pty);
                    self.bind_pattern_extracts(pat, pty, MULT_MANY, (k + 1) as u16, &mut extracts, 0);
                }

                let (mut lam_body, tb) = self.check_value_as(cur_body, depth + 1, result);
                let lam_rep = self.cells.core_rep(&self.hdr.global_types, tb);
                lam_body = self.wrap_extracts(&extracts, lam_body, lam_rep);

                let ctx = self.capture_ctx.take().unwrap();
                // Prepend `CORE_LET(inner_slot, CORE_PROJ(CORE_LOCAL(0), 2 + i), lam_body)` for each capture!
                for (ci, &(_outer_slot, inner_slot)) in ctx.captures.iter().enumerate().rev() {
                    let env_ref = self.chunk.push(CORE_LOCAL, CT_PTR, 0, 0, 0);
                    let proj = self.chunk.push(CORE_PROJ, CT_I64, 0, env_ref, (2 + ci) as u32);
                    lam_body = self.chunk.push(CORE_LET, lam_rep, inner_slot, proj, lam_body);
                }

                let lifted_id = self.lift_body(tok, lam_body, lam_node_start, arity,
                    self.next_slot, lam_rep, self.is_leaf);

                // Restore enclosing function context & emit `CORE_CLOSURE(lifted_id, [captures...])`
                self.locals = ctx.outer_locals;
                self.next_slot = ctx.outer_next_slot;
                self.capture_ctx = ctx.parent;
                self.is_leaf = saved_is_leaf;

                let base = self.scratch.len();
                for &(outer_slot, _) in &ctx.captures {
                    let cap_node = self.chunk.push(CORE_LOCAL, CT_I64, 0, outer_slot as u32, 0);
                    self.scratch.push(cap_node);
                }
                let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
                self.scratch.truncate(base);

                let mut fn_ty = tb;
                for &pty in self.scratch[params..].iter().rev() {
                    fn_ty = self.cells.mk_arrow(pty, fn_ty);
                }
                self.scratch.truncate(params);
                let c = self.chunk.push(CORE_CLOSURE, CT_CLOSURE, el as u16, lifted_id, es);
                (c, fn_ty)
            }
            AST_EXPR_LET => {
                let mark = self.locals.len();
                let mut bind_nodes: Vec<(u16, u32, Vec<Extract>)> = Vec::new();
                if a != NO_NODE && (a as usize) < self.ast.tag.len() && self.ast.tag[a as usize] == AST_EXPR_DO {
                    let es = self.ast.data_a[a as usize] as usize;
                    let el = self.ast.data_b[a as usize] as usize;
                    for k in 0..el {
                        let bn = self.ast.extra[es + k];
                        if (bn as usize) < self.ast.tag.len() && self.ast.tag[bn as usize] == AST_EXPR_DO_BIND {
                            let pat = self.ast.data_a[bn as usize];
                            let rhs = self.ast.data_b[bn as usize];
                            let (cr, tr) = self.check_expr(rhs, depth + 1);
                            let scrut_slot = self.alloc_anon_slot();
                            let mut extracts = Vec::new();
                            self.bind_pattern_extracts(pat, tr, MULT_MANY, scrut_slot, &mut extracts, 0);
                            if self.chunk.tag[cr as usize] == CORE_CLOSURE {
                                let id = self.chunk.data_a[cr as usize];
                                if let Some(binding) = self.locals.last_mut().filter(|l| l.slot == scrut_slot) {
                                    binding.closure = self.chunk.fns.iter().rposition(|f| f.def_id == id)
                                        .and_then(|i| std::num::NonZeroU32::new(i as u32 + 1));
                                }
                            }
                            bind_nodes.push((scrut_slot, cr, extracts));
                        }
                    }
                }
                let (mut body_c, body_ty) = self.check_value_as(b, depth, expected_ty);
                self.exit_scope(mark);
                let rep = self.cells.core_rep(&self.hdr.global_types, body_ty);
                for (slot, val_c, extracts) in bind_nodes.into_iter().rev() {
                    body_c = self.wrap_extracts(&extracts, body_c, rep);
                    body_c = self.chunk.push(CORE_LET, rep, slot, val_c, body_c);
                }
                (body_c, body_ty)
            }
            AST_EXPR_IF => {
                if b >= 3 {
                    let cond_ast = self.ast.extra[a as usize];
                    let then_ast = self.ast.extra[a as usize + 1];
                    let else_ast = self.ast.extra[a as usize + 2];
                    let (cc, tc) = self.check_expr(cond_ast, depth + 1);
                    self.chunk.unifications += 1;
                    let _ = self.cells.unify(&self.hdr.global_types, tc, TID_BOOL, 0);
                    let (ct, tt) = self.check_value_as(then_ast, depth + 1, expected_ty);
                    let (ce, te) = self.check_value_as(else_ast, depth + 1, expected_ty);
                    self.chunk.unifications += 1;
                    self.join_literal_types(tt, te);
                    let _ = self.cells.unify(&self.hdr.global_types, tt, te, 0);
                    let rep = self.cells.core_rep(&self.hdr.global_types, tt);
                    let (es, el) = self.chunk.push_extra(&[cc, ct, ce]);
                    let c = self.chunk.push(CORE_IF, rep, 0, es, el);
                    return (c, tt);
                }
                (self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0), TID_UNIT)
            }
            AST_EXPR_CASE => {
                if b == 0 {
                    return (self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0), TID_UNIT);
                }
                let scrut_ast = self.ast.extra[a as usize];
                let (cs, ts) = self.check_expr(scrut_ast, depth + 1);
                let scrut_slot = self.alloc_anon_slot();
                let scrut_ref = self.chunk.push(CORE_LOCAL, CT_I64, 0, scrut_slot as u32, 0);
                let res_ty = self.cells.fresh_var();
                let base = self.scratch.len();
                self.scratch.push(scrut_ref);
                for k in 1..(b as usize) {
                    let alt_ast = self.ast.extra[a as usize + k];
                    if (alt_ast as usize) < self.ast.tag.len() && self.ast.tag[alt_ast as usize] == AST_EXPR_CASE_ALT {
                        let pat = self.ast.data_a[alt_ast as usize];
                        let rhs = self.ast.data_b[alt_ast as usize];
                        self.check_arm(&[pat], &[(scrut_slot, ts, MULT_MANY, scrut_ref)],
                            rhs, depth, expected_ty, res_ty);
                    }
                }
                let case_c = self.finish_case(base, res_ty);
                let rep = self.cells.core_rep(&self.hdr.global_types, res_ty);
                let wrapped = self.chunk.push(CORE_LET, rep, scrut_slot, cs, case_c);
                (wrapped, res_ty)
            }
            AST_EXPR_DO => {
                self.effect_mask |= EFF_IO;
                let mark = self.locals.len();
                let mut last_c = self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
                let mut last_ty = TID_UNIT;
                let mut binds: Vec<(u16, u32, Vec<Extract>, Option<u32>)> = Vec::new();
                for k in 0..(b as usize) {
                    let st = self.ast.extra[a as usize + k];
                    if (st as usize) < self.ast.tag.len() && self.ast.tag[st as usize] == AST_EXPR_DO_BIND {
                        let pat = self.ast.data_a[st as usize];
                        let rhs = self.ast.data_b[st as usize];
                        let (cr, tr) = self.check_expr(rhs, depth + 1);
                        let scrut_slot = self.alloc_anon_slot();
                        let mut extracts = Vec::new();
                        self.bind_pattern_extracts(pat, tr, MULT_MANY, scrut_slot, &mut extracts, 0);
                        // A do-let is pure even inside a sequencing block.
                        let success = self.sequence_success.filter(|_| self.ast.flags[st as usize] == 0);
                        binds.push((scrut_slot, cr, extracts, success));
                    } else {
                        let (ce, te) = self.check_expr(st, depth + 1);
                        if k + 1 < b as usize {
                            let ign_slot = self.alloc_anon_slot();
                            binds.push((ign_slot, ce, Vec::new(), self.sequence_success));
                        } else {
                            last_c = ce;
                            last_ty = te;
                        }
                    }
                }
                self.exit_scope(mark);
                let rep = self.cells.core_rep(&self.hdr.global_types, last_ty);
                for (slot, vc, extracts, success) in binds.into_iter().rev() {
                    last_c = self.wrap_extracts(&extracts, last_c, rep);
                    if let Some(tag) = success {
                        // Evaluate once. Only the successful alternative projects
                        // the payload. On failure return the untouched container.
                        let raw = self.alloc_anon_slot();
                        let value = self.chunk.push(CORE_LOCAL, CT_PTR, 0, raw as u32, 0);
                        let payload = self.chunk.push(CORE_PROJ, CT_I64, 0, value, 0);
                        let body = self.chunk.push(CORE_LET, rep, slot, payload, last_c);
                        let ok = self.chunk.push(CORE_ALT, rep, ALT_KIND_CTOR, tag, body);
                        let fail = self.chunk.push(CORE_ALT, rep, ALT_KIND_WILDCARD, 0, value);
                        let (start, len) = self.chunk.push_extra(&[value, ok, fail]);
                        let branch = self.chunk.push(CORE_CASE, rep, 0, start, len);
                        last_c = self.chunk.push(CORE_LET, rep, raw, vc, branch);
                    } else {
                        last_c = self.chunk.push(CORE_LET, rep, slot, vc, last_c);
                    }
                }
                (last_c, last_ty)
            }
            AST_EXPR_LIST if expected_ty == TID_BYTES => self.byte_literal(a, b, depth),
            AST_EXPR_TUPLE | AST_EXPR_LIST | AST_EXPR_RECORD => {
                let base = self.scratch.len();
                let mut elem_ty = TID_ANY;
                let mut byte_compatible = true;
                let mut spread = None;
                if tag == AST_EXPR_RECORD && b > 0 {
                    // Place named record fields into their declared 0-based field slots!
                    let mut slots: Vec<u32> = Vec::new();
                    let mut has_named = false;
                    for k in 0..(b as usize) {
                        let elem = self.ast.extra[a as usize + k];
                        if self.ast.tag.get(elem as usize) == Some(&AST_EXPR_SPREAD) {
                            let (source, _) = self.check_expr(self.ast.data_b[elem as usize], depth + 1);
                            let slot = self.alloc_anon_slot();
                            spread = Some((slot, source));
                            let (kind, _, size) = self.cells.inspect(&self.hdr.global_types, expected_ty);
                            if kind == TY_CON && slots.len() < size as usize {
                                slots.resize(size as usize, NO_CORE);
                            }
                        } else if (elem as usize) < self.ast.tag.len()
                            && self.ast.tag[elem as usize] == AST_EXPR_FIELD_INIT
                        {
                            has_named = true;
                            let ftok = self.ast.tok[elem as usize];
                            let fidx = if (ftok as usize) < self.tokens.hash.len() {
                                self.field_slot(expected_ty, self.tokens.hash[ftok as usize])
                                    .unwrap_or(k as u32) as usize
                            } else {
                                k
                            };
                            let field = self.projected_type(expected_ty, fidx).unwrap_or(TID_ANY);
                            let (ce, te) = self.check_value_as(self.ast.data_b[elem as usize], depth + 1, field);
                            elem_ty = te;
                            if fidx >= slots.len() {
                                slots.resize(fidx + 1, NO_CORE);
                            }
                            slots[fidx] = ce;
                        } else {
                            let (ce, te) = self.check_expr(elem, depth + 1);
                            elem_ty = te;
                            slots.push(ce);
                        }
                    }
                    if has_named || spread.is_some() {
                        for (index, field) in slots.iter_mut().enumerate() {
                            if *field != NO_CORE { continue; }
                            *field = if let Some((slot, _)) = spread {
                                let base = self.chunk.push(CORE_LOCAL, CT_PTR, 0, slot as u32, 0);
                                self.chunk.push(CORE_PROJ, CT_I64, 0, base, index as u32)
                            } else {
                                self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0)
                            };
                        }
                    }
                    self.scratch.extend_from_slice(&slots);
                } else {
                    for k in 0..(b as usize) {
                        let elem = self.ast.extra[a as usize + k];
                        let (ce, te) = self.check_expr(elem, depth + 1);
                        if tag == AST_EXPR_LIST && byte_compatible {
                            byte_compatible = self.is_byte_element(elem, te);
                        }
                        elem_ty = te;
                        self.scratch.push(ce);
                    }
                }
                let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
                self.scratch.truncate(base);
                let core_tag = match tag {
                    AST_EXPR_TUPLE => if b == 0 { CORE_UNIT } else { CORE_TUPLE },
                    AST_EXPR_LIST => CORE_LIST,
                    _ => CORE_RECORD,
                };
                let out_ty = if tag == AST_EXPR_RECORD && expected_ty != TID_ANY {
                    expected_ty
                } else if b == 0 {
                    TID_UNIT
                } else {
                    TID_PTR
                };
                let rep = if b == 0 && tag == AST_EXPR_TUPLE { CT_UNIT } else { CT_PTR };
                let mut c = self.chunk.push(core_tag, rep, 0, es, el);
                let out_ty = if tag == AST_EXPR_LIST {
                    self.cells.literal_list(elem_ty, byte_compatible.then_some(c))
                } else { out_ty };
                if let Some((slot, source)) = spread {
                    c = self.chunk.push(CORE_LET, rep, slot, source, c);
                }
                (c, out_ty)
            }
            AST_EXPR_PROJ => {
                let (cb, tb) = self.check_expr(a, depth + 1);
                let (slot, field) = if self.tokens.kind.get(tok as usize) == Some(&crate::slab::TOK_INT) {
                    (self.parse_i64_tok(tok).max(0) as u32, None)
                } else {
                    let name = self.tokens.hash[tok as usize];
                    self.field(tb, name).unwrap_or_else(|| {
                        self.chunk.pending_fields.push((self.chunk.tag.len() as u32, name));
                        (0, None)
                    })
                };
                // Keep the declared arity for partial calls through a record.
                // The projected closure carries its own environment.
                let arity = field.map_or(0, |(_, node)| count_ast_type_arrows(self.ast, node));
                let rep = if arity == 0 { CT_I64 } else { CT_CLOSURE };
                let c = self.chunk.push(CORE_PROJ, rep, arity, cb, slot);
                let nominal = if let Some((owner, node)) = field {
                    if let Some(ty) = self.primitive_type(node) {
                        return (c, ty);
                    }
                    self.named_type(owner, node)
                } else {
                    if let Some(ty) = self.projected_type(tb, slot as usize) {
                        return (c, ty);
                    }
                    None
                };
                if let Some(id) = nominal {
                    self.chunk.nominals.push((c, crate::projections::TypeName::Declared(id)));
                    if let Some(def) = self.hdr.definition(id) {
                        return (c, self.hdr.defs[def as usize].scheme_ty);
                    }
                }
                (c, self.cells.fresh_var())
            }
            AST_EXPR_ANN => {
                if let Some(ty @ (TID_INT | TID_UINT | TID_U8 | TID_WIDE | TID_BYTES)) = self.primitive_type(b) {
                    let (inner, _) = self.check_value_as(a, depth + 1, ty);
                    return (inner, ty);
                }
                let (inner, inferred) = self.check_expr(a, depth + 1);
                if let Some(id) = self.named_type(self.mod_id, b) {
                    self.chunk.nominals.push((inner, crate::projections::TypeName::Declared(id)));
                    if let Some(def) = self.hdr.definition(id) {
                        return (inner, self.hdr.defs[def as usize].scheme_ty);
                    }
                }
                (inner, inferred)
            }
            AST_EXPR_HANDLE => {
                if b >= 2 {
                    let (cb, tb) = self.check_expr(self.ast.extra[a as usize], depth + 1);
                    let _ = self.check_expr(self.ast.extra[a as usize + 1], depth + 1);
                    return (cb, tb);
                }
                (self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0), TID_UNIT)
            }
            _ => (self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0), TID_UNIT),
        }
    }

}

fn range_fits(chunk: &mut LocalCoreChunk, index: u32, size: u32, len: u32) -> u32 {
    // Checking size separately makes the subtraction safe even when index + size wraps.
    let fits = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, size, len);
    let limit = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SUB, len, size);
    let inside = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, index, limit);
    chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, fits, inside)
}

fn option_when(chunk: &mut LocalCoreChunk, hdr: &HeaderIndex, (none, some): (u32, u32), valid: u32, item: u32) -> u32 {
    let yes = chunk.push(CORE_CTOR, CT_PTR, 1, hdr.defs[some as usize].ctor_tag as u32, some);
    let found = chunk.push(CORE_APP, CT_PTR, 0, yes, item);
    let missing = chunk.push(CORE_CTOR, CT_PTR, 0, hdr.defs[none as usize].ctor_tag as u32, none);
    let (start, count) = chunk.push_extra(&[valid, found, missing]);
    chunk.push(CORE_IF, CT_PTR, 0, start, count)
}

fn read_stdin(chunk: &mut LocalCoreChunk, hdr: &HeaderIndex, size: u32, slot: u16, ctors: (u32, u32)) -> u32 {
    use crate::runtime_abi::{RT_IO_READ, RT_BUF_LEN, RT_TRAP};
    let (args, count) = chunk.push_extra(&[size]);
    let read = chunk.push(CORE_INTRINSIC, CT_PTR, RT_IO_READ, args, count);
    let buf = chunk.push(CORE_LOCAL, CT_PTR, 0, slot.into(), 0);
    let (start, count) = chunk.push_extra(&[buf]);
    let len = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, start, count);
    let option = option_when(chunk, hdr, ctors, len, buf);
    let result = chunk.push(CORE_LET, CT_PTR, slot, read, option);
    let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
    let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_GE, size, zero);
    let trap = chunk.push(CORE_INTRINSIC, CT_PTR, RT_TRAP, 0, 0);
    let (start, count) = chunk.push_extra(&[valid, result, trap]);
    chunk.push(CORE_IF, CT_PTR, 0, start, count)
}

fn zeroed_buffer(chunk: &mut LocalCoreChunk, size: u32) -> u32 {
    use crate::runtime_abi::{RT_BUF_NEW, RT_BUF_RESIZE_ZERO};
    let (start, count) = chunk.push_extra(&[size]);
    let buf = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_NEW, start, count);
    let (start, count) = chunk.push_extra(&[buf, size]);
    chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_RESIZE_ZERO, start, count)
}

fn slot_storage(chunk: &mut LocalCoreChunk, capacity: u32) -> (u32, u32) {
    // The byte length must still fit a signed machine word.
    let max = (i64::MAX as u64) >> 3;
    let limit = chunk.push(CORE_LIT_INT, CT_I64, 0, max as u32, (max >> 32) as u32);
    let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, capacity, limit);
    let shift = chunk.push(CORE_LIT_INT, CT_I64, 0, 3, 0);
    let size = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, capacity, shift);
    (valid, zeroed_buffer(chunk, size))
}

fn copy_bytes(chunk: &mut LocalCoreChunk, args: [u32; 3]) -> u32 {
    let (start, count) = chunk.push_extra(&args);
    chunk.push(CORE_INTRINSIC, CT_PTR, crate::runtime_abi::RT_MEMMOVE, start, count)
}

// Give supported imports ordinary definition slots. Calls, aliases and
// function values then use the same relocations as source definitions.
fn lower_runtime_import(chunk: &mut LocalCoreChunk, hdr: &HeaderIndex, import: crate::runtime_abi::RuntimeImport) -> u32 {
    use crate::runtime_abi::{ImportBody::*, RT_BUF_LEN, RT_BUF_NEW, RT_CLI_ARGC, RT_TRAP};
    let base = chunk.extra.len() as u32;
    for (i, &rep) in import.params.iter().enumerate() {
        let arg = chunk.push(CORE_LOCAL, rep, 0, i as u32, 0);
        chunk.extra.push(arg);
    }
    let argc = import.params.len() as u32;
    if let Runtime(op) = import.body {
        if argc == 0 { return chunk.push(CORE_INTRINSIC, import.result, op, 0, 0); }
    }
    let first = chunk.extra[base as usize];
    let wrap = |chunk: &mut LocalCoreChunk, id: u32, arg| {
        let ctor = chunk.push(CORE_CTOR, CT_PTR, 1, hdr.defs[id as usize].ctor_tag as u32, id);
        chunk.push(CORE_APP, CT_PTR, 0, ctor, arg)
    };
    let (valid, value) = match import.body {
        Runtime(RT_CLI_ARGC) => return chunk.push(CORE_INTRINSIC, CT_I64, RT_CLI_ARGC, 0, 0),
        Runtime(RT_BUF_NEW) => return zeroed_buffer(chunk, first),
        PackageText { ok, err, string, validate } => {
            use crate::runtime_abi::RT_BUF_DATA;
            let offset = chunk.extra[base as usize + 1];
            let len = chunk.extra[base as usize + 2];
            let total = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, base, 1);
            let inside = range_fits(chunk, offset, len, total);
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let data = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_DATA, base, 1);
            let src = chunk.push(CORE_PRIMOP, CT_PTR, PRIM_ADD, data, offset);
            // Zero capacity denotes an immutable view. Snapshot mutable
            // owners so later writes cannot invalidate the checked String.
            let (start, count) = chunk.push_extra(&[src, len, zero]);
            let view = chunk.push(CORE_TUPLE, CT_PTR, 0, start, count);
            let cap = chunk.push(CORE_PROJ, CT_I64, 0, first, 2);
            let out = chunk.push(CORE_LOCAL, CT_PTR, 0, argc, 0);
            let storage = zeroed_buffer(chunk, len);
            let (start, count) = chunk.push_extra(&[out]);
            let dst = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_DATA, start, count);
            let copy = copy_bytes(chunk, [dst, src, len]);
            let copied = chunk.push(CORE_LET, CT_PTR, argc as u16 + 1, copy, out);
            let snapshot = chunk.push(CORE_LET, CT_PTR, argc as u16, storage, copied);
            let mutable = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, cap, zero);
            let nonempty = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, len, zero);
            let detach = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, mutable, nonempty);
            let (start, count) = chunk.push_extra(&[detach, snapshot, view]);
            let bytes = chunk.push(CORE_IF, CT_PTR, 0, start, count);
            let check = chunk.push(CORE_GLOBAL, CT_PTR, 0, validate, 0);
            let partial = chunk.push(CORE_APP, CT_PTR, 0, check, out);
            let valid = chunk.push(CORE_APP, CT_BOOL, 0, partial, zero);
            let text = wrap(chunk, string, out);
            let success = wrap(chunk, ok, text);
            let invalid = chunk.push(CORE_LIT_INT, CT_I64, 0, 22, 0);
            let failure = wrap(chunk, err, invalid);
            let (start, count) = chunk.push_extra(&[valid, success, failure]);
            let result = chunk.push(CORE_IF, CT_PTR, 0, start, count);
            let checked = chunk.push(CORE_LET, CT_PTR, argc as u16, bytes, result);
            let (start, count) = chunk.push_extra(&[inside, checked, failure]);
            return chunk.push(CORE_IF, CT_PTR, 0, start, count);
        }
        MapPackage { ok, err } => {
            // Validate before the native ABI narrows the file descriptor.
            let length = chunk.extra[base as usize + 1];
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let bias = chunk.push(CORE_LIT_INT, CT_I64, 0, 1 << 31, 0);
            let max = chunk.push(CORE_LIT_INT, CT_I64, 0, u32::MAX, 0);
            let fd = chunk.push(CORE_PRIMOP, CT_I64, PRIM_ADD, first, bias);
            let fits_fd = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, fd, max);
            let fits_len = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, length, max);
            let nonempty = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, length, zero);
            let sized = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, fits_len, nonempty);
            let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, fits_fd, sized);
            let call = chunk.push(CORE_INTRINSIC, CT_I64, crate::runtime_abi::RT_MAP_PACKAGE, base, argc);
            let invalid = chunk.push(CORE_LIT_INT, CT_I64, 0, (-22i32) as u32, u32::MAX); // -EINVAL
            let (start, count) = chunk.push_extra(&[valid, call, invalid]);
            let raw = chunk.push(CORE_IF, CT_I64, 0, start, count);
            let word = chunk.push(CORE_LOCAL, CT_I64, 0, argc, 0);
            let failed = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_LT, word, zero);
            let code = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SUB, zero, word);
            let failure = wrap(chunk, err, code);
            let mapped = wrap(chunk, ok, word);
            let (start, count) = chunk.push_extra(&[failed, failure, mapped]);
            let result = chunk.push(CORE_IF, CT_PTR, 0, start, count);
            return chunk.push(CORE_LET, CT_PTR, argc as u16, raw, result);
        }
        SlotsNew => slot_storage(chunk, first),
        SlotsEnsureUnique => {
            use crate::runtime_abi::RT_BUF_DATA;
            // The fast runtime has no proof of exclusive ownership. A
            // persistent update must detach the live slice before writing.
            let offset = chunk.extra[base as usize + 1];
            let len = chunk.extra[base as usize + 2];
            let min = chunk.extra[base as usize + 3];
            let shift = chunk.push(CORE_LIT_INT, CT_I64, 0, 3, 0);
            let bytes = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, base, 1);
            let slots = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHR, bytes, shift);
            let inside = range_fits(chunk, offset, len, slots);
            let larger = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_UGT, len, min);
            let (start, count) = chunk.push_extra(&[larger, len, min]);
            let capacity = chunk.push(CORE_IF, CT_I64, 0, start, count);
            let (fits, storage) = slot_storage(chunk, capacity);
            let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, inside, fits);
            let out = chunk.push(CORE_LOCAL, CT_PTR, 0, argc, 0);
            let (start, count) = chunk.push_extra(&[out]);
            let dst = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_DATA, start, count);
            let data = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_DATA, base, 1);
            let from = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, offset, shift);
            let src = chunk.push(CORE_PRIMOP, CT_PTR, PRIM_ADD, data, from);
            let size = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, len, shift);
            let copy = copy_bytes(chunk, [dst, src, size]);
            let copied = chunk.push(CORE_LET, CT_PTR, argc as u16 + 1, copy, out);
            let (start, count) = chunk.push_extra(&[len, copied, out]);
            let result = chunk.push(CORE_IF, CT_PTR, 0, start, count);
            (valid, chunk.push(CORE_LET, CT_PTR, argc as u16, storage, result))
        }
        Runtime(op) => return chunk.push(CORE_INTRINSIC, import.result, op, base, argc),
        ArrayLen | ArrayGet { .. } | SlotsRead | SlotsTake | SlotsWrite => {
            // Arrays share the contiguous byte buffer, with one machine
            // word per element. Check the index before shifting to bytes.
            let bytes = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, base, 1);
            let shift = chunk.push(CORE_LIT_INT, CT_I64, 0, 3, 0);
            let length = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHR, bytes, shift);
            if matches!(import.body, ArrayLen) { return length; }
            let index = chunk.extra[base as usize + 1];
            let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULT, index, length);
            let offset = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, index, shift);
            if matches!(import.body, SlotsWrite) {
                let word = chunk.extra[base as usize + 2];
                let (start, count) = chunk.push_extra(&[first, offset, word]);
                let store = chunk.push(CORE_INTRINSIC, CT_UNIT, crate::runtime_abi::RT_BUF_SET_U64, start, count);
                let unit = chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
                (valid, chunk.push(CORE_LET, CT_UNIT, argc as u16, store, unit))
            } else {
                let (start, count) = chunk.push_extra(&[first, offset]);
                let item = chunk.push(CORE_INTRINSIC, CT_I64, crate::runtime_abi::RT_BUF_GET_U64, start, count);
                if let ArrayGet { none, some } = import.body {
                    return option_when(chunk, hdr, (none, some), valid, item);
                }
                if matches!(import.body, SlotsTake) {
                    // Move the word out before clearing its slot. Both
                    // operations are covered by the same bounds check.
                    let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
                    let (start, count) = chunk.push_extra(&[first, offset, zero]);
                    let clear = chunk.push(CORE_INTRINSIC, CT_UNIT, crate::runtime_abi::RT_BUF_SET_U64, start, count);
                    let saved = chunk.push(CORE_LOCAL, CT_I64, 0, argc, 0);
                    let body = chunk.push(CORE_LET, CT_I64, argc as u16 + 1, clear, saved);
                    (valid, chunk.push(CORE_LET, CT_I64, argc as u16, item, body))
                } else {
                    (valid, item)
                }
            }
        }
        IdentityWord => return first,
        WordAt { signed } => {
            // The one-word ABI has a single magnitude limb. Form the
            // unsigned absolute value even for the minimum signed word.
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let magnitude = if signed {
                let shift = chunk.push(CORE_LIT_INT, CT_I64, 0, 63, 0);
                let sign = chunk.push(CORE_PRIMOP, CT_I64, PRIM_ASHR, first, shift);
                let flipped = chunk.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, first, sign);
                chunk.push(CORE_PRIMOP, CT_I64, PRIM_SUB, flipped, sign)
            } else { first };
            let index = chunk.extra[base as usize + 1];
            let at_zero = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_EQ, index, zero);
            let (start, count) = chunk.push_extra(&[at_zero, magnitude, zero]);
            return chunk.push(CORE_IF, CT_I64, 0, start, count);
        }
        Compare { signed } | WordCount { signed } => {
            // A signed limb count carries the sign of the value. In a
            // single word this is the three-way comparison with zero.
            let second = if argc == 1 {
                chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0)
            } else { chunk.extra[base as usize + 1] };
            let (lt, gt) = if signed { (PRIM_LT, PRIM_GT) } else { (PRIM_ULT, PRIM_UGT) };
            let less = chunk.push(CORE_PRIMOP, CT_BOOL, lt, first, second);
            let greater = chunk.push(CORE_PRIMOP, CT_BOOL, gt, first, second);
            return chunk.push(CORE_PRIMOP, CT_I64, PRIM_SUB, greater, less);
        }
        IntArithmetic(op) => {
            // The fast ABI represents Int in one signed word. Refuse an
            // unrepresentable result instead of silently wrapping it.
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let (a, b) = if argc == 1 { (zero, first) } else { (first, chunk.extra[base as usize + 1]) };
            let value = chunk.push(CORE_PRIMOP, CT_I64, op, a, b);
            let valid = if op == PRIM_MUL {
                // Correct the unsigned high product for each negative input.
                // A fitting product has a sign-extended upper half.
                let shift = chunk.push(CORE_LIT_INT, CT_I64, 0, 63, 0);
                let mut high = chunk.push(CORE_PRIMOP, CT_I64, PRIM_UMULH, a, b);
                for (x, y) in [(a, b), (b, a)] {
                    let sign = chunk.push(CORE_PRIMOP, CT_I64, PRIM_ASHR, x, shift);
                    let correction = chunk.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, sign, y);
                    high = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SUB, high, correction);
                }
                let expected = chunk.push(CORE_PRIMOP, CT_I64, PRIM_ASHR, value, shift);
                chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_EQ, high, expected)
            } else {
                // Addition overflows when both inputs differ in sign from
                // the result. For subtraction compare b with a instead.
                let x = chunk.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, a, value);
                let y = chunk.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, b, if op == PRIM_ADD { value } else { a });
                let flags = chunk.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, x, y);
                chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_GE, flags, zero)
            };
            (valid, value)
        }
        Division { signed, remainder } => {
            let divisor = chunk.extra[base as usize + 1];
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let mut valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, divisor, zero);
            let op = match (signed, remainder) {
                (true, false) => PRIM_DIV,
                (true, true) => PRIM_MOD,
                (false, false) => PRIM_UDIV,
                (false, true) => PRIM_UMOD,
            };
            let mut value = chunk.push(CORE_PRIMOP, CT_I64, op, first, divisor);
            if signed {
                // MIN / -1 overflows and x86 idiv also traps on MIN % -1.
                let min = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 1 << 31);
                let neg_one = chunk.push(CORE_LIT_INT, CT_I64, 0, u32::MAX, u32::MAX);
                let a = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, first, min);
                let b = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_NEQ, divisor, neg_one);
                let fits = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_OR, a, b);
                if remainder {
                    let (start, count) = chunk.push_extra(&[fits, value, zero]);
                    value = chunk.push(CORE_IF, CT_I64, 0, start, count);
                } else {
                    valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, valid, fits);
                }
            }
            (valid, value)
        }
        NonnegativeWord => {
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            (chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_GE, first, zero), first)
        }
        Sha256 => {
            // Reuse the standalone backend digest operation. CC_SHA256
            // takes a 32-bit byte count, so reject truncation before calling.
            let len = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, base, 1);
            let max = chunk.push(CORE_LIT_INT, CT_I64, 0, u32::MAX, 0);
            let fits = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, len, max);
            let zero = chunk.push(CORE_LIT_INT, CT_I64, 0, 0, 0);
            let size = chunk.push(CORE_LIT_INT, CT_I64, 0, 32, 0);
            let storage = zeroed_buffer(chunk, size);
            let out = chunk.push(CORE_LOCAL, CT_PTR, 0, argc, 0);
            let (start, count) = chunk.push_extra(&[first, zero, len, out, zero]);
            let call = chunk.push(CORE_INTRINSIC, CT_I64, crate::runtime_abi::RT_SHA256_PAGE, start, count);
            let done = chunk.push(CORE_LET, CT_PTR, argc as u16 + 1, call, out);
            (fits, chunk.push(CORE_LET, CT_PTR, argc as u16, storage, done))
        }
        CopyRange | SlotsCopy => {
            use crate::runtime_abi::RT_BUF_DATA;
            let size = chunk.extra[base as usize + 4];
            let mut args = [0, 0, size];
            let mut checks = [0; 2];
            // slotsCopy interleaves handles and offsets. Check in words before
            // scaling so oversized indices and counts cannot wrap into range.
            let slots = matches!(import.body, SlotsCopy);
            let shift = slots.then(|| chunk.push(CORE_LIT_INT, CT_I64, 0, 3, 0));
            for i in 0..2 {
                let (buffer, pos) = if slots { (2 * i, 2 * i + 1) } else { (i, i + 2) };
                let handle = base + buffer as u32;
                let index = chunk.extra[base as usize + pos];
                let bytes = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, handle, 1);
                let (len, offset) = if let Some(shift) = shift {
                    (chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHR, bytes, shift),
                     chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, index, shift))
                } else {
                    (bytes, index)
                };
                checks[i] = range_fits(chunk, index, size, len);
                let ptr = chunk.push(CORE_INTRINSIC, CT_PTR, RT_BUF_DATA, handle, 1);
                args[i] = chunk.push(CORE_PRIMOP, CT_PTR, PRIM_ADD, ptr, offset);
            }
            if let Some(shift) = shift {
                args[2] = chunk.push(CORE_PRIMOP, CT_I64, PRIM_SHL, size, shift);
            }
            let valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, checks[0], checks[1]);
            let copy = copy_bytes(chunk, args);
            let unit = chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
            let value = chunk.push(CORE_LET, CT_UNIT, argc as u16, copy, unit);
            // Only slotsCopy checks both endpoints even for an empty copy.
            if slots {
                let (start, count) = chunk.push_extra(&[size, value, unit]);
                (valid, chunk.push(CORE_IF, CT_UNIT, 0, start, count))
            } else {
                let trap = chunk.push(CORE_INTRINSIC, CT_UNIT, RT_TRAP, 0, 0);
                let (start, count) = chunk.push_extra(&[valid, value, trap]);
                let checked = chunk.push(CORE_IF, CT_UNIT, 0, start, count);
                let (start, count) = chunk.push_extra(&[size, checked, unit]);
                return chunk.push(CORE_IF, CT_UNIT, 0, start, count);
            }
        }
        Load { op, width } | Store { op, width } => {
            let index = chunk.extra[base as usize + 1];
            let len = chunk.push(CORE_INTRINSIC, CT_I64, RT_BUF_LEN, base, 1);
            // Subtract only after checking the length to avoid wrapping index + width.
            let mut valid = if width == 1 {
                chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULT, index, len)
            } else {
                let size = chunk.push(CORE_LIT_INT, CT_I64, 0, width, 0);
                range_fits(chunk, index, size, len)
            };
            let call = if width == 16 {
                // Both lanes are protected by the same full-width check.
                let eight = chunk.push(CORE_LIT_INT, CT_I64, 0, 8, 0);
                let next = chunk.push(CORE_PRIMOP, CT_I64, PRIM_ADD, index, eight);
                let (upper, count) = chunk.push_extra(&[first, next]);
                let lo = chunk.push(CORE_INTRINSIC, CT_I64, op, base, argc);
                let hi = chunk.push(CORE_INTRINSIC, CT_I64, op, upper, count);
                let (pair, count) = chunk.push_extra(&[lo, hi]);
                chunk.push(CORE_TUPLE, CT_PTR, 0, pair, count)
            } else {
                chunk.push(CORE_INTRINSIC, import.result, op, base, argc)
            };
            let value = if matches!(import.body, Store { .. }) {
                if width == 1 {
                    let byte = chunk.extra[base as usize + 2];
                    let max = chunk.push(CORE_LIT_INT, CT_I64, 0, 255, 0);
                    let fits = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_ULE, byte, max);
                    valid = chunk.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, valid, fits);
                }
                let unit = chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
                chunk.push(CORE_LET, CT_UNIT, argc as u16, call, unit)
            } else {
                call
            };
            (valid, value)
        }
    };
    let trap = chunk.push(CORE_INTRINSIC, import.result, RT_TRAP, 0, 0);
    let (start, count) = chunk.push_extra(&[valid, value, trap]);
    chunk.push(CORE_IF, import.result, 0, start, count)
}

/// Execute Phase 3 end-to-end across all 524 stdlib modules:
/// Wave 0 (global header index + `TypeSlab`) + Wave 1 (18-core parallel body check & `CoreSlab`).
pub fn check_and_lower_all(slab: &SourceSlab, tokens: &CpuTokenSlab, ast: &AstSlab) -> (HeaderIndex, CoreSlab) {
    let t_hdr = Instant::now();
    let mut hdr = build_header_index(slab, tokens, ast);
    let header_ms = t_hdr.elapsed().as_secs_f64() * 1000.0;

    let t_chk = Instant::now();
    let total_fns = hdr.fn_def_ids.len();
    let num_groups = 72usize.min(total_fns.max(1));
    let fns_per_group = (total_fns + num_groups - 1) / num_groups;
    let src_bytes = slab.bytes.as_slice();

    let chunks: Vec<(LocalCoreChunk, u32)> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let f0 = g * fns_per_group;
            let f1 = ((g + 1) * fns_per_group).min(total_fns);
            if f0 >= f1 {
                return (LocalCoreChunk::with_capacity(0, 0), 0u32);
            }
            let mut chunk = LocalCoreChunk::with_capacity((f1 - f0) * 24, f1 - f0);
            let mut cells = LocalCellStore::new();
            let mut locals = Vec::with_capacity(32);
            let mut scratch = Vec::with_capacity(64);
            let mut lifted_count = 0u32;

            for i in f0..f1 {
                let def_id = hdr.fn_def_ids[i];
                let info = hdr.defs[def_id as usize];
                cells.reset();
                locals.clear();
                scratch.clear();
                let node_start = chunk.tag.len() as u32;

                let synthetic = match info.decl_tag {
                    AST_DECL_FOREIGN => {
                        let import = hdr.runtime_imports[&def_id];
                        let root = lower_runtime_import(&mut chunk, &hdr, import);
                        let locals = match import.body {
                            crate::runtime_abi::ImportBody::SlotsTake |
                            crate::runtime_abi::ImportBody::SlotsEnsureUnique |
                            crate::runtime_abi::ImportBody::Sha256 |
                            crate::runtime_abi::ImportBody::PackageText { .. } => 2,
                            crate::runtime_abi::ImportBody::MapPackage { .. } => 1,
                            _ => u16::from(import.result == CT_UNIT),
                        };
                        Some((root, info.arity + locals, import.result, 0))
                    }
                    AST_DECL_PRIM => {
                        let decl = ast.decl_metas[info.decl_idx as usize].decl_idx as usize;
                        crate::inline_int::lower(&mut chunk, tokens, src_bytes, decl, info.arity)
                            .map(|(root, locals)| (root, locals, CT_I64, 1))
                    }
                    _ => None,
                };
                if let Some((root_core, local_count, ret_rep, is_leaf)) = synthetic {
                    chunk.fns.push(CoreFnMeta {
                        def_id,
                        mod_id: info.mod_id,
                        name_tok: info.name_tok,
                        name_hash: info.name_hash,
                        root_core,
                        node_start,
                        node_count: chunk.tag.len() as u32 - node_start,
                        arity: info.arity,
                        local_count,
                        ret_rep,
                        effect_mask: if info.decl_tag == AST_DECL_FOREIGN { EFF_IO } else { EFF_PURE },
                        is_leaf,
                        ownership_ok: 1,
                    });
                    continue;
                }

                let mut checker = BodyChecker {
                    checking_byte_element: false,
                    sequence_success: hdr.sequence_success.get(&info.def_id).copied(),
                    src: src_bytes,
                    tokens,
                    ast,
                    hdr: &hdr,
                    mod_id: info.mod_id as usize,
                    cells: &mut cells,
                    chunk: &mut chunk,
                    locals: std::mem::take(&mut locals),
                    next_slot: 0,
                    effect_mask: EFF_PURE,
                    is_leaf: true,
                    ownership_ok: true,
                    scratch: std::mem::take(&mut scratch),
                    lifted_count,
                    capture_ctx: None,
                };

                // Reserve parameter slots `0..el` strictly in order so `IR_PARAM(k)` == `slot k`,
                // then extract any destructured constructor/tuple/record parameter patterns!
                let mut expected_ret = hdr.global_types.scheme_body(info.scheme_ty);
                let mut param_extracts: Vec<Extract> = Vec::new();
                let mut equations = None;
                if (info.root_node as usize) < ast.tag.len()
                    && ast.tag[info.root_node as usize] == AST_DECL_VAL_DEF
                {
                    let pat_node = ast.data_a[info.root_node as usize];
                    if pat_node != NO_NODE && (pat_node as usize) < ast.tag.len() {
                        let es = ast.data_a[pat_node as usize] as usize;
                        let el = ast.data_b[pat_node as usize] as usize;
                        let mut pslots = Vec::with_capacity(el);
                        let mut ptys = Vec::with_capacity(el);
                        let mut pmults = Vec::with_capacity(el);
                        for _ in 0..el {
                            let s = checker.alloc_anon_slot();
                            pslots.push(s);
                            let (ptag, p_a, p_b) = checker.cells.inspect(&hdr.global_types, expected_ret);
                            let (param_ty, next_ret, mult) = if ptag == TY_ARROW {
                                let m = if (expected_ret as usize) < hdr.global_types.flags.len() {
                                    hdr.global_types.flags[expected_ret as usize] & 3
                                } else {
                                    MULT_MANY
                                };
                                (p_a, p_b, m)
                            } else {
                                (checker.cells.fresh_var(), expected_ret, MULT_MANY)
                            };
                            expected_ret = next_ret;
                            ptys.push(param_ty);
                            pmults.push(mult);
                        }
                        let start = info.decl_idx as usize;
                        let mut end = start + 1;
                        while end < ast.decl_metas.len()
                            && same_equation_group(&ast.decl_metas[start], &ast.decl_metas[end]) {
                            end += 1;
                        }
                        if end == start + 1 {
                            for k in 0..el {
                                let p = ast.extra[es + k];
                                checker.bind_pattern_extracts(p, ptys[k], pmults[k], pslots[k], &mut param_extracts, 0);
                            }
                        } else {
                            let inputs: Vec<_> = (0..el).map(|k| {
                                let rep = checker.cells.core_rep(&hdr.global_types, ptys[k]);
                                let value = checker.chunk.push(CORE_LOCAL, rep, 0, pslots[k] as u32, 0);
                                (pslots[k], ptys[k], pmults[k], value)
                            }).collect();
                            let base = checker.scratch.len();
                            checker.scratch.push(inputs[0].3);
                            let result = checker.cells.fresh_var();
                            for clause in &ast.decl_metas[start..end] {
                                let pats = ast.data_a[clause.root_node as usize] as usize;
                                let offset = ast.data_a[pats] as usize;
                                checker.check_arm(&ast.extra[offset..][..el], &inputs,
                                    clause.body_node, 0, expected_ret, result);
                            }
                            equations = Some((checker.finish_case(base, result), result));
                        }
                    }
                }

                let explicit = if info.decl_tag == AST_DECL_VAL_DEF {
                    ast.decl_metas[info.decl_idx as usize].arity
                } else {
                    info.arity
                };
                if explicit < info.arity {
                    checker.next_slot = info.arity;
                }
                let (mut root_core, mut body_ty) = if let Some(case) = equations {
                    case
                } else if explicit < info.arity {
                    checker.check_expr_as(info.body_node, 0, expected_ret)
                } else {
                    checker.check_value_as(info.body_node, 0, expected_ret)
                };
                for slot in explicit..info.arity {
                    let (_, arg_ty, result) = checker.cells.inspect(&hdr.global_types, expected_ret);
                    let rep = checker.cells.core_rep(&hdr.global_types, arg_ty);
                    let arg = checker.chunk.push(CORE_LOCAL, rep, 0, slot as u32, 0);
                    (root_core, body_ty) = checker.apply((root_core, body_ty), (arg, arg_ty));
                    expected_ret = result;
                }
                checker.chunk.unifications += 1;
                if !checker.cells.unify(&hdr.global_types, body_ty, expected_ret, 0) {
                    checker.chunk.type_warnings += 1;
                }
                let ret_rep = checker.cells.core_rep(&hdr.global_types, body_ty);
                if !param_extracts.is_empty() {
                    root_core = checker.wrap_extracts(&param_extracts, root_core, ret_rep);
                }
                if let Err(tok) = checker.cells.finish_literals(&mut checker.chunk.tag) {
                    checker.byte_error(tok, "expected Bytes, found a list");
                }
                let local_count = checker.next_slot;
                let effect_mask = checker.effect_mask;
                let is_leaf = if checker.is_leaf { 1 } else { 0 };
                let ownership_ok = if checker.ownership_ok { 1 } else { 0 };
                lifted_count = checker.lifted_count;
                locals = checker.locals;
                scratch = checker.scratch;
                let node_count = (chunk.tag.len() as u32) - node_start;

                chunk.fns.push(CoreFnMeta {
                    def_id,
                    mod_id: info.mod_id,
                    name_tok: info.name_tok,
                    name_hash: info.name_hash,
                    root_core,
                    node_start,
                    node_count,
                    arity: info.arity,
                    local_count,
                    ret_rep,
                    effect_mask,
                    is_leaf,
                    ownership_ok,
                });
            }
            (chunk, lifted_count)
        })
        .collect();
    let check_ms = t_chk.elapsed().as_secs_f64() * 1000.0;

    // Parallel offset-rebase & scatter into one global flat `CoreSlab`!
    let t_merge = Instant::now();
    let base_hdr_defs = hdr.defs.len() as u32;
    let mut node_bases = Vec::with_capacity(chunks.len());
    let mut extra_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut lifted_bases = Vec::with_capacity(chunks.len());
    let mut total_nodes = 0usize;
    let mut total_extra = 0usize;
    let mut total_fn_metas = 0usize;
    let mut total_lifted = 0u32;
    let mut total_resolved_refs = 0usize;
    let mut total_unifications = 0usize;
    let mut type_warnings = 0usize;
    let mut ownership_violations = 0usize;

    for (ch, lc) in &chunks {
        node_bases.push(total_nodes as u32);
        extra_bases.push(total_extra as u32);
        fn_bases.push(total_fn_metas);
        lifted_bases.push(base_hdr_defs + total_lifted);
        total_nodes += ch.tag.len();
        total_extra += ch.extra.len();
        total_fn_metas += ch.fns.len();
        total_lifted += *lc;
        total_resolved_refs += ch.resolved_refs;
        total_unifications += ch.unifications;
        type_warnings += ch.type_warnings;
        ownership_violations += ch.ownership_violations;
    }

    // Reserve GlobalDefInfo slots for every lifted lambda so `hdr.defs.len()` covers all def_ids!
    for l in 0..total_lifted {
        let did = base_hdr_defs + l;
        hdr.defs.push(GlobalDefInfo {
            def_id: did,
            mod_id: 0,
            decl_idx: 0,
            name_tok: NO_NODE,
            name_hash: 0,
            scheme_ty: TID_ANY,
            body_node: NO_NODE,
            root_node: NO_NODE,
            arity: 1,
            ctor_tag: 0,
            decl_tag: AST_DECL_VAL_DEF,
            is_ctor: 0,
        });
    }

    let mut tag: Vec<u8> = Vec::with_capacity(total_nodes);
    let mut rep: Vec<u8> = Vec::with_capacity(total_nodes);
    let mut aux: Vec<u16> = Vec::with_capacity(total_nodes);
    let mut data_a: Vec<u32> = Vec::with_capacity(total_nodes);
    let mut data_b: Vec<u32> = Vec::with_capacity(total_nodes);
    let mut extra: Vec<u32> = Vec::with_capacity(total_extra);
    let mut fns: Vec<CoreFnMeta> = Vec::with_capacity(total_fn_metas);
    unsafe {
        tag.set_len(total_nodes);
        rep.set_len(total_nodes);
        aux.set_len(total_nodes);
        data_a.set_len(total_nodes);
        data_b.set_len(total_nodes);
        extra.set_len(total_extra);
        fns.set_len(total_fn_metas);
    }

    let pt = tag.as_mut_ptr() as usize;
    let pr = rep.as_mut_ptr() as usize;
    let px = aux.as_mut_ptr() as usize;
    let pa = data_a.as_mut_ptr() as usize;
    let pb = data_b.as_mut_ptr() as usize;
    let pe = extra.as_mut_ptr() as usize;
    let pf = fns.as_mut_ptr() as usize;

    chunks.par_iter().enumerate().for_each(|(i, (ch, _))| {
        let nb = node_bases[i];
        let eb = extra_bases[i];
        let fb = fn_bases[i];
        let lb = lifted_bases[i];
        let nn = ch.tag.len();
        if nn > 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(ch.tag.as_ptr(), (pt as *mut u8).add(nb as usize), nn);
                std::ptr::copy_nonoverlapping(ch.rep.as_ptr(), (pr as *mut u8).add(nb as usize), nn);
                std::ptr::copy_nonoverlapping(ch.aux.as_ptr(), (px as *mut u16).add(nb as usize), nn);
                let da_out = (pa as *mut u32).add(nb as usize);
                let db_out = (pb as *mut u32).add(nb as usize);
                for k in 0..nn {
                    let t = *ch.tag.get_unchecked(k);
                    let x = *ch.aux.get_unchecked(k);
                    let mut a = *ch.data_a.get_unchecked(k);
                    let mut b = *ch.data_b.get_unchecked(k);
                    match CORE_LAYOUT[t as usize] {
                        CLAY_A => if a != NO_CORE { a += nb; },
                        CLAY_B => if b != NO_CORE { b += nb; },
                        CLAY_AB => {
                            if a != NO_CORE { a += nb; }
                            if b != NO_CORE { b += nb; }
                        }
                        CLAY_EXTRA => if b > 0 { a += eb; },
                        CLAY_CLOSURE => {
                            if (a & LIFTED_DEF_BIT) != 0 {
                                a = lb + (a & !LIFTED_DEF_BIT);
                            }
                            if x > 0 {
                                b += eb;
                            }
                        }
                        _ => {}
                    }
                    *da_out.add(k) = a;
                    *db_out.add(k) = b;
                }
            }
        }
        let ne = ch.extra.len();
        if ne > 0 {
            unsafe {
                let e_out = (pe as *mut u32).add(eb as usize);
                for k in 0..ne {
                    let v = *ch.extra.get_unchecked(k);
                    *e_out.add(k) = if v == NO_CORE { NO_CORE } else { v + nb };
                }
            }
        }
        let nf = ch.fns.len();
        if nf > 0 {
            unsafe {
                let f_out = (pf as *mut CoreFnMeta).add(fb);
                for k in 0..nf {
                    let mut m = *ch.fns.get_unchecked(k);
                    if (m.def_id & LIFTED_DEF_BIT) != 0 {
                        m.def_id = lb + (m.def_id & !LIFTED_DEF_BIT);
                    }
                    if m.root_core != NO_CORE { m.root_core += nb; }
                    m.node_start += nb;
                    *f_out.add(k) = m;
                }
            }
        }
    });
    let merge_ms = t_merge.elapsed().as_secs_f64() * 1000.0;

    let pending_fields = chunks.iter().zip(&node_bases).flat_map(|((chunk, _), &base)|
        chunk.pending_fields.iter().map(move |&(node, name)| (base + node, name))).collect();
    let nominals = chunks.iter().zip(node_bases).flat_map(|((chunk, _), base)|
        chunk.nominals.iter().map(move |&(node, id)| (base + node, id))).collect();
    let core = CoreSlab {
        byte_literal_error: chunks.iter().find_map(|(chunk, _)| chunk.byte_literal_error),
        pending_fields, nominals,
        tag,
        rep,
        aux,
        data_a,
        data_b,
        extra,
        fns,
        total_resolved_refs,
        total_unifications,
        type_warnings,
        ownership_violations,
        header_ms,
        check_ms,
        merge_ms,
    };
    (hdr, core)
}
