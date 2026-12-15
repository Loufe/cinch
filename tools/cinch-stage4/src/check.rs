//! Phase 3: Single-process 18-core pipelined Header-First Resolver, Bidirectional HM +
//! Ownership/Effect Checker, and Flat `CoreSlab` Lowering.
//!
//! Shatters the 27-level stdlib module DAG barrier into TWO global barriers:
//! - Wave 0: Parallel header indexing & `GlobalTypeSlab` lowering across all 524 modules
//!   into immutable flat open-addressed hash tables (`FlatHashMap`, 0 `String` lookups!).
//! - Wave 1: All ~28,496 function/value bodies checked and lowered to flat SoA `CoreSlab`
//!   simultaneously across 18 CPU cores using reusable thread-local `LocalCellStore`s!

use crate::ast_slab::*;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::SourceSlab;
use crate::type_slab::*;
use rayon::prelude::*;
use std::time::Instant;

// ── Precomputed primitive type & operator hashes ────────────────────────────
const H_TY_INT: u64 = fnv1a(b"Int");
const H_TY_I64: u64 = fnv1a(b"I64");
const H_TY_I32: u64 = fnv1a(b"I32");
const H_TY_U64: u64 = fnv1a(b"U64");
const H_TY_U32: u64 = fnv1a(b"U32");
const H_TY_U16: u64 = fnv1a(b"U16");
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
    pub decl_tag: u8,
    pub is_ctor: u8,
}

pub struct HeaderIndex {
    pub global_types: TypeSlab,
    pub defs: Vec<GlobalDefInfo>,
    pub mod_tables: Vec<FlatHashMap>,
    pub mod_imports: Vec<Vec<u32>>,
    pub prelude_mod_id: u32,
    /// Global fallback symbol index for cross-module prelude/re-export resolution.
    pub global_syms: FlatHashMap,
    /// Indices into `defs` of all checkable function/value definitions.
    pub fn_def_ids: Vec<u32>,
}

#[inline(always)]
fn prim_type_from_hash(h: u64) -> Option<u32> {
    match h {
        H_TY_INT | H_TY_I64 | H_TY_I32 | H_TY_U64 | H_TY_U32 | H_TY_U16 | H_TY_U8 | H_TY_NAT => {
            Some(TID_INT)
        }
        H_TY_FLOAT | H_TY_F64 | H_TY_F32 => Some(TID_FLOAT),
        H_TY_BOOL => Some(TID_BOOL),
        H_TY_CHAR => Some(TID_CHAR),
        H_TY_STRING | H_TY_STR => Some(TID_STR),
        H_TY_UNIT => Some(TID_UNIT),
        H_TY_PTR => Some(TID_PTR),
        _ => None,
    }
}

/// Lower a parsed AST type subtree into the flat `TypeSlab`.
fn lower_ast_type(
    ast: &AstSlab,
    tokens: &CpuTokenSlab,
    tslab: &mut TypeSlab,
    node: u32,
    depth: u8,
) -> u32 {
    if node == NO_NODE || depth > 32 || (node as usize) >= ast.tag.len() {
        return TID_ANY;
    }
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
            tslab.push(TY_CON, flags, h as u32, 0)
        }
        AST_TY_QUAL => {
            let h = if (b as usize) < tokens.hash.len() { tokens.hash[b as usize] } else { 0 };
            if let Some(p) = prim_type_from_hash(h) {
                return p;
            }
            tslab.push(TY_CON, 0, h as u32, 0)
        }
        AST_TY_VAR => {
            let h = if (tok as usize) < tokens.hash.len() { tokens.hash[tok as usize] } else { 0 };
            tslab.push(TY_RIGID, 0, h as u32, 0)
        }
        AST_TY_APP => {
            let f = lower_ast_type(ast, tokens, tslab, a, depth + 1);
            let arg = lower_ast_type(ast, tokens, tslab, b, depth + 1);
            let fflags = if (f as usize) < tslab.flags.len() { tslab.flags[f as usize] } else { 0 };
            tslab.push(TY_APP, fflags, f, arg)
        }
        AST_TY_ARROW => {
            let param = lower_ast_type(ast, tokens, tslab, a, depth + 1);
            let ret = lower_ast_type(ast, tokens, tslab, b, depth + 1);
            let rflags = if (ret as usize) < tslab.flags.len() { tslab.flags[ret as usize] } else { 0 };
            tslab.push(TY_ARROW, rflags, param, ret)
        }
        AST_TY_FORALL => {
            let body = lower_ast_type(ast, tokens, tslab, b, depth + 1);
            tslab.push(TY_FORALL, 0, 1, body)
        }
        AST_TY_USING => lower_ast_type(ast, tokens, tslab, a, depth + 1),
        AST_TY_LIST => {
            let elem = lower_ast_type(ast, tokens, tslab, a, depth + 1);
            tslab.push(TY_LIST, 0, elem, 0)
        }
        AST_TY_TUPLE => {
            if b == 0 {
                return TID_UNIT;
            }
            let es = tslab.extra.len() as u32;
            let mut elems = Vec::with_capacity(b as usize);
            for k in 0..(b as usize) {
                let child = ast.extra[a as usize + k];
                elems.push(lower_ast_type(ast, tokens, tslab, child, depth + 1));
            }
            tslab.extra.extend_from_slice(&elems);
            tslab.push(TY_TUPLE, 0, es, b)
        }
        AST_TY_MULT => {
            let inner = lower_ast_type(ast, tokens, tslab, a, depth + 1);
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
            if (inner as usize) < tslab.flags.len() && inner >= 8 {
                tslab.flags[inner as usize] |= mult;
                inner
            } else {
                tslab.push(TY_APP, mult, inner, TID_UNIT)
            }
        }
        AST_TY_REFINE => TID_INT,
        _ => TID_ANY,
    }
}

/// Wave 0: Build the immutable global `HeaderIndex` + `GlobalTypeSlab` across all 524 modules!
pub fn build_header_index(slab: &SourceSlab, tokens: &CpuTokenSlab, ast: &AstSlab) -> HeaderIndex {
    let num_mods = slab.files.len();

    // Map normalized module name hashes -> mod_id
    let mut mod_name_map = FlatHashMap::with_expected(num_mods * 2);
    let mut prelude_mod_id = 0u32;
    for f in &slab.files {
        if f.mod_name == "prelude" {
            prelude_mod_id = f.mod_id;
        }
        // Hash both path style (`data/list`) and PascalCase dot segments (`Data.List`)
        mod_name_map.insert(fnv1a(f.mod_name.as_bytes()), f.mod_id);
        let mut seg_hash = 14695981039346656037u64;
        for part in f.mod_name.split('/') {
            let mut buf = [0u8; 64];
            let bytes = part.as_bytes();
            let n = bytes.len().min(64);
            buf[..n].copy_from_slice(&bytes[..n]);
            if n > 0 && buf[0].is_ascii_lowercase() {
                buf[0] = buf[0].to_ascii_uppercase();
            }
            seg_hash = (seg_hash ^ fnv1a(&buf[..n])).wrapping_mul(1099511628211);
        }
        mod_name_map.insert(seg_hash, f.mod_id);
    }

    // Parallel per-module pass: collect local defs, sigs, imports, constructors!
    struct ModHeaderData {
        table: FlatHashMap,
        imports: Vec<u32>,
        defs: Vec<GlobalDefInfo>,
        local_types: TypeSlab,
    }

    let per_mod: Vec<ModHeaderData> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let count = (d1 - d0) as usize;
            let mut table = FlatHashMap::with_expected(count + 8);
            let mut sig_map = FlatHashMap::with_expected(count / 2 + 8);
            let mut imports = Vec::with_capacity(16);
            let mut defs = Vec::with_capacity(count);
            let mut local_types = TypeSlab::with_primitives(count * 4 + 16);

            // Pass A: lower all `VAL_SIG` and `FOREIGN` signatures into `local_types` first
            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                match m.decl_tag {
                    AST_DECL_IMPORT => {
                        if let Some(imp_mid) = mod_name_map.get(m.name_hash) {
                            if imp_mid != m_idx as u32 {
                                imports.push(imp_mid);
                            }
                        }
                    }
                    AST_DECL_VAL_SIG | AST_DECL_FOREIGN => {
                        let ty = lower_ast_type(ast, tokens, &mut local_types, m.sig_node, 0);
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
                                decl_tag: m.decl_tag,
                                is_ctor: 0,
                            });
                        }
                    }
                    AST_DECL_DATA | AST_DECL_RECORD | AST_DECL_CODATA => {
                        let ty_id = local_types.push(TY_CON, 0, m.name_hash as u32, m.arity as u32);
                        let local_id = defs.len() as u32;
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
                            decl_tag: m.decl_tag,
                            is_ctor: 0,
                        });
                        // Also register data constructors in the module table!
                        if m.decl_tag == AST_DECL_DATA || m.decl_tag == AST_DECL_CODATA {
                            let r = m.root_node as usize;
                            if r < ast.tag.len() {
                                let es = ast.data_a[r] as usize;
                                let el = ast.data_b[r] as usize;
                                for k in 0..el {
                                    let cn = ast.extra[es + k] as usize;
                                    if cn < ast.tag.len() {
                                        let ctok = ast.tok[cn];
                                        let ch = tokens.hash[ctok as usize];
                                        let carity = ast.data_b[cn] as u16;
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
                                            decl_tag: AST_DATA_CTOR,
                                            is_ctor: 1,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    AST_DECL_SIGNATURE | AST_DECL_EFFECT => {
                        // Register class methods & effect operations in module table so Wave 1 resolves
                        // them to `CORE_GLOBAL` for dictionary elaboration & `CORE_PERFORM` lowering!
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
                                                arity: 1,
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
                match m.decl_tag {
                    AST_DECL_VAL_DEF
                    | AST_DECL_PROOF
                    | AST_DECL_SPEC
                    | AST_DECL_LAW
                    | AST_DECL_PRIM
                    | AST_DECL_COREC => {
                        let scheme_ty = sig_map.get(m.name_hash).unwrap_or_else(|| {
                            if m.sig_node != NO_NODE {
                                lower_ast_type(ast, tokens, &mut local_types, m.sig_node, 0)
                            } else {
                                TID_ANY
                            }
                        });
                        let local_id = defs.len() as u32;
                        // Keep first equation's def_id in module lookup table (multi-clause functions share name)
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
                            decl_tag: m.decl_tag,
                            is_ctor: 0,
                        });
                    }
                    _ => {}
                }
            }

            ModHeaderData {
                table,
                imports,
                defs,
                local_types,
            }
        })
        .collect();

    // Flatten per-module defs + types into global contiguous `defs` & `global_types`
    let total_defs: usize = per_mod.iter().map(|m| m.defs.len()).sum();
    let total_types: usize = per_mod.iter().map(|m| m.local_types.tag.len().saturating_sub(8)).sum();
    let mut global_types = TypeSlab::with_primitives(total_types + 32);
    let mut defs = Vec::with_capacity(total_defs);
    let mut mod_tables = Vec::with_capacity(num_mods);
    let mut mod_imports = Vec::with_capacity(num_mods);
    let mut global_syms = FlatHashMap::with_expected(total_defs);
    let mut fn_def_ids = Vec::with_capacity(total_defs);

    for mut mh in per_mod {
        let def_base = defs.len() as u32;
        let ty_base = (global_types.tag.len() as u32) - 8;
        let ex_base = global_types.extra.len() as u32;

        // Rebase local_types[8..] into global_types
        let lt = &mh.local_types;
        for k in 8..lt.tag.len() {
            let t = lt.tag[k];
            let fl = lt.flags[k];
            let mut a = lt.data_a[k];
            let mut b = lt.data_b[k];
            let rebase_tid = |x: u32| -> u32 { if x >= 8 && x != NO_TYPE { x + ty_base } else { x } };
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
            global_types.extra.push(if e >= 8 && e != NO_TYPE { e + ty_base } else { e });
        }

        // Rebase module lookup table values
        for v in &mut mh.table.vals {
            if *v != u32::MAX {
                *v += def_base;
            }
        }
        mod_tables.push(mh.table);
        mod_imports.push(mh.imports);

        for mut d in mh.defs {
            d.def_id += def_base;
            if d.scheme_ty >= 8 && d.scheme_ty != NO_TYPE {
                d.scheme_ty += ty_base;
            }
            if global_syms.get(d.name_hash).is_none() {
                global_syms.insert(d.name_hash, d.def_id);
            }
            if d.decl_tag == AST_DECL_VAL_DEF || d.decl_tag == AST_DECL_COREC || d.decl_tag == AST_DECL_PRIM {
                fn_def_ids.push(d.def_id);
            }
            defs.push(d);
        }
    }

    HeaderIndex {
        global_types,
        defs,
        mod_tables,
        mod_imports,
        prelude_mod_id,
        global_syms,
        fn_def_ids,
    }
}

// ── Wave 1: Per-body pure HM + Ownership + Effect Checker -> CoreSlab ───────

#[derive(Clone, Copy)]
struct LocalBind {
    name_hash: u64,
    slot: u16,
    ty: u32,
    mult: u8,
    uses: u16,
}

struct BodyChecker<'a> {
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
}

impl<'a> BodyChecker<'a> {
    #[inline(always)]
    fn parse_i64_tok(&self, tok_idx: u32) -> i64 {
        if (tok_idx as usize) >= self.tokens.off.len() {
            return 0;
        }
        let off = self.tokens.off[tok_idx as usize] as usize;
        let len = self.tokens.len[tok_idx as usize] as usize;
        let bytes = &self.src[off..off + len];
        if bytes.len() >= 2 && bytes[0] == b'0' && (bytes[1] == b'x' || bytes[1] == b'X') {
            let mut v = 0u64;
            for &b in &bytes[2..] {
                if b == b'_' { continue; }
                let d = match b {
                    b'0'..=b'9' => (b - b'0') as u64,
                    b'a'..=b'f' => (b - b'a' + 10) as u64,
                    b'A'..=b'F' => (b - b'A' + 10) as u64,
                    _ => break,
                };
                v = v.wrapping_shl(4) | d;
            }
            return v as i64;
        }
        let mut v = 0i64;
        for &b in bytes {
            if b == b'_' { continue; }
            if b >= b'0' && b <= b'9' {
                v = v.wrapping_mul(10).wrapping_add((b - b'0') as i64);
            } else {
                break;
            }
        }
        v
    }

    #[inline(always)]
    fn resolve_global(&self, h: u64) -> Option<u32> {
        if let Some(id) = self.hdr.mod_tables[self.mod_id].get(h) {
            return Some(id);
        }
        for &imp_mid in &self.hdr.mod_imports[self.mod_id] {
            if let Some(id) = self.hdr.mod_tables[imp_mid as usize].get(h) {
                return Some(id);
            }
        }
        if let Some(id) = self.hdr.mod_tables[self.hdr.prelude_mod_id as usize].get(h) {
            return Some(id);
        }
        self.hdr.global_syms.get(h)
    }

    #[inline(always)]
    fn bind_local(&mut self, name_hash: u64, ty: u32, mult: u8) -> u16 {
        let slot = self.next_slot;
        self.next_slot = self.next_slot.saturating_add(1);
        self.locals.push(LocalBind {
            name_hash,
            slot,
            ty,
            mult,
            uses: 0,
        });
        slot
    }

    fn bind_pattern(&mut self, pat_node: u32, expected_ty: u32, mult: u8, depth: u8) {
        if pat_node == NO_NODE || depth > 16 || (pat_node as usize) >= self.ast.tag.len() {
            return;
        }
        let idx = pat_node as usize;
        let tag = self.ast.tag[idx];
        let a = self.ast.data_a[idx];
        let b = self.ast.data_b[idx];
        let tok = self.ast.tok[idx];
        match tag {
            AST_PAT_VAR => {
                let h = self.tokens.hash[tok as usize];
                self.bind_local(h, expected_ty, mult);
            }
            AST_PAT_AS => {
                let h = self.tokens.hash[tok as usize];
                self.bind_local(h, expected_ty, mult);
                self.bind_pattern(b, expected_ty, mult, depth + 1);
            }
            AST_PAT_ANN => {
                self.bind_pattern(a, expected_ty, mult, depth + 1);
            }
            AST_PAT_TUPLE | AST_PAT_LIST | AST_PAT_CON | AST_PAT_RECORD => {
                for k in 0..(b as usize) {
                    let sub = self.ast.extra[a as usize + k];
                    let sub_ty = self.cells.fresh_var();
                    self.bind_pattern(sub, sub_ty, MULT_MANY, depth + 1);
                }
            }
            _ => {}
        }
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

    fn check_expr(&mut self, node: u32, depth: u8) -> (u32, u32) {
        if node == NO_NODE || depth > 48 || (node as usize) >= self.ast.tag.len() {
            let c = self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
            return (c, TID_UNIT);
        }
        let idx = node as usize;
        let tag = self.ast.tag[idx];
        let a = self.ast.data_a[idx];
        let b = self.ast.data_b[idx];
        let tok = self.ast.tok[idx];

        match tag {
            AST_EXPR_LIT_INT => {
                let val = self.parse_i64_tok(tok);
                let lo = val as u32;
                let hi = ((val as u64) >> 32) as u32;
                let c = self.chunk.push(CORE_LIT_INT, CT_I64, 0, lo, hi);
                (c, TID_INT)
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
                let off = self.tokens.off[tok as usize];
                let len = self.tokens.len[tok as usize] as u32;
                let c = self.chunk.push(CORE_LIT_STR, CT_PTR, 0, off, len);
                (c, TID_STR)
            }
            AST_EXPR_LIT_CHAR => {
                let off = self.tokens.off[tok as usize] as usize;
                let ch = if off + 1 < self.src.len() { self.src[off + 1] as u32 } else { 0 };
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
                if let Some(def_id) = self.resolve_global(h) {
                    let info = self.hdr.defs[def_id as usize];
                    let ty = self.instantiate_scheme(info.scheme_ty);
                    let rep = self.cells.core_rep(&self.hdr.global_types, ty);
                    self.chunk.resolved_refs += 1;
                    self.is_leaf = false;
                    let c = self.chunk.push(CORE_GLOBAL, rep, 0, def_id, 0);
                    return (c, ty);
                }
                let fv = self.cells.fresh_var();
                let c = self.chunk.push(CORE_GLOBAL, CT_I64, 0, u32::MAX, tok);
                (c, fv)
            }
            AST_EXPR_CON => {
                let h = self.tokens.hash[tok as usize];
                if h == H_TRUE || h == H_FALSE {
                    let c = self.chunk.push(CORE_LIT_INT, CT_BOOL, 0, if h == H_TRUE { 1 } else { 0 }, 0);
                    return (c, TID_BOOL);
                }
                if let Some(def_id) = self.resolve_global(h) {
                    let info = self.hdr.defs[def_id as usize];
                    let ty = self.instantiate_scheme(info.scheme_ty);
                    let rep = self.cells.core_rep(&self.hdr.global_types, ty);
                    self.chunk.resolved_refs += 1;
                    let c = self.chunk.push(CORE_CTOR, rep, info.arity, def_id, 0);
                    return (c, ty);
                }
                let fv = self.cells.fresh_var();
                let c = self.chunk.push(CORE_CTOR, CT_PTR, 0, h as u32, 0);
                (c, fv)
            }
            AST_EXPR_QUAL => {
                let mh = if (b as usize) < self.tokens.hash.len() { self.tokens.hash[b as usize] } else { 0 };
                if let Some(def_id) = self.resolve_global(mh) {
                    let info = self.hdr.defs[def_id as usize];
                    let ty = self.instantiate_scheme(info.scheme_ty);
                    let rep = self.cells.core_rep(&self.hdr.global_types, ty);
                    self.chunk.resolved_refs += 1;
                    self.is_leaf = false;
                    let c = self.chunk.push(CORE_GLOBAL, rep, 0, def_id, 0);
                    return (c, ty);
                }
                let fv = self.cells.fresh_var();
                let c = self.chunk.push(CORE_GLOBAL, CT_I64, 0, u32::MAX, tok);
                (c, fv)
            }
            AST_EXPR_APP => {
                let (cf, tf) = self.check_expr(a, depth + 1);
                let (ca, ta) = self.check_expr(b, depth + 1);
                self.is_leaf = false;
                let ret_ty = self.cells.fresh_var();
                let arrow_ty = self.cells.mk_arrow(ta, ret_ty);
                self.chunk.unifications += 1;
                if !self.cells.unify(&self.hdr.global_types, tf, arrow_ty, 0) {
                    self.chunk.type_warnings += 1;
                }
                let rep = self.cells.core_rep(&self.hdr.global_types, ret_ty);
                let c = self.chunk.push(CORE_APP, rep, 0, cf, ca);
                (c, ret_ty)
            }
            AST_EXPR_BINOP => {
                let (cl, tl) = self.check_expr(a, depth + 1);
                let (cr, tr) = self.check_expr(b, depth + 1);
                let oh = self.tokens.hash[tok as usize];
                let (prim_op, out_ty) = match oh {
                    H_OP_ADD => (PRIM_ADD, tl),
                    H_OP_SUB => (PRIM_SUB, tl),
                    H_OP_MUL => (PRIM_MUL, tl),
                    H_OP_DIV => (PRIM_DIV, tl),
                    H_OP_MOD => (PRIM_MOD, tl),
                    H_OP_EQ => (PRIM_EQ, TID_BOOL),
                    H_OP_NEQ => (PRIM_NEQ, TID_BOOL),
                    H_OP_LT => (PRIM_LT, TID_BOOL),
                    H_OP_LE => (PRIM_LE, TID_BOOL),
                    H_OP_GT => (PRIM_GT, TID_BOOL),
                    H_OP_GE => (PRIM_GE, TID_BOOL),
                    H_OP_AND => (PRIM_AND, TID_BOOL),
                    H_OP_OR => (PRIM_OR, TID_BOOL),
                    H_OP_CONS => (PRIM_CONS, tr),
                    H_OP_APPEND => (PRIM_APPEND, tl),
                    _ => (PRIM_CALL_OP, self.cells.fresh_var()),
                };
                if prim_op <= PRIM_OR {
                    self.chunk.unifications += 1;
                    let _ = self.cells.unify(&self.hdr.global_types, tl, tr, 0);
                }
                let rep = self.cells.core_rep(&self.hdr.global_types, out_ty);
                let c = self.chunk.push(CORE_PRIMOP, rep, prim_op, cl, cr);
                (c, out_ty)
            }
            AST_EXPR_NEG => {
                let (ci, ti) = self.check_expr(a, depth + 1);
                let rep = self.cells.core_rep(&self.hdr.global_types, ti);
                let c = self.chunk.push(CORE_NEG, rep, 0, ci, 0);
                (c, ti)
            }
            AST_EXPR_LAM => {
                let mark = self.locals.len();
                let param_ty = self.cells.fresh_var();
                let slot_before = self.next_slot;
                self.bind_pattern(a, param_ty, MULT_MANY, 0);
                let (cb, tb) = self.check_expr(b, depth + 1);
                self.exit_scope(mark);
                let fn_ty = self.cells.mk_arrow(param_ty, tb);
                let c = self.chunk.push(CORE_LAM, CT_CLOSURE, 0, slot_before as u32, cb);
                (c, fn_ty)
            }
            AST_EXPR_LET => {
                let mark = self.locals.len();
                let mut bind_nodes = Vec::new();
                if a != NO_NODE && (a as usize) < self.ast.tag.len() && self.ast.tag[a as usize] == AST_EXPR_DO {
                    let es = self.ast.data_a[a as usize] as usize;
                    let el = self.ast.data_b[a as usize] as usize;
                    for k in 0..el {
                        let bn = self.ast.extra[es + k];
                        if (bn as usize) < self.ast.tag.len() && self.ast.tag[bn as usize] == AST_EXPR_DO_BIND {
                            let pat = self.ast.data_a[bn as usize];
                            let rhs = self.ast.data_b[bn as usize];
                            let (cr, tr) = self.check_expr(rhs, depth + 1);
                            let slot = self.next_slot;
                            self.bind_pattern(pat, tr, MULT_MANY, 0);
                            bind_nodes.push((slot, cr));
                        }
                    }
                }
                let (mut body_c, body_ty) = self.check_expr(b, depth + 1);
                self.exit_scope(mark);
                let rep = self.cells.core_rep(&self.hdr.global_types, body_ty);
                for &(slot, val_c) in bind_nodes.iter().rev() {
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
                    let (ct, tt) = self.check_expr(then_ast, depth + 1);
                    let (ce, te) = self.check_expr(else_ast, depth + 1);
                    self.chunk.unifications += 1;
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
                let res_ty = self.cells.fresh_var();
                let base = self.scratch.len();
                self.scratch.push(cs);
                for k in 1..(b as usize) {
                    let alt_ast = self.ast.extra[a as usize + k];
                    if (alt_ast as usize) < self.ast.tag.len() && self.ast.tag[alt_ast as usize] == AST_EXPR_CASE_ALT {
                        let pat = self.ast.data_a[alt_ast as usize];
                        let rhs = self.ast.data_b[alt_ast as usize];
                        let mark = self.locals.len();
                        self.bind_pattern(pat, ts, MULT_MANY, 0);
                        let (cr, tr) = self.check_expr(rhs, depth + 1);
                        self.exit_scope(mark);
                        self.chunk.unifications += 1;
                        let _ = self.cells.unify(&self.hdr.global_types, res_ty, tr, 0);
                        let pat_tag = if pat != NO_NODE && (pat as usize) < self.ast.tok.len() {
                            self.tokens.hash[self.ast.tok[pat as usize] as usize] as u32
                        } else {
                            0
                        };
                        let alt_c = self.chunk.push(CORE_ALT, CT_I64, 0, pat_tag, cr);
                        self.scratch.push(alt_c);
                    }
                }
                let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
                self.scratch.truncate(base);
                let rep = self.cells.core_rep(&self.hdr.global_types, res_ty);
                let c = self.chunk.push(CORE_CASE, rep, 0, es, el);
                (c, res_ty)
            }
            AST_EXPR_DO => {
                self.effect_mask |= EFF_IO;
                let mark = self.locals.len();
                let mut last_c = self.chunk.push(CORE_UNIT, CT_UNIT, 0, 0, 0);
                let mut last_ty = TID_UNIT;
                let mut binds = Vec::new();
                for k in 0..(b as usize) {
                    let st = self.ast.extra[a as usize + k];
                    if (st as usize) < self.ast.tag.len() && self.ast.tag[st as usize] == AST_EXPR_DO_BIND {
                        let pat = self.ast.data_a[st as usize];
                        let rhs = self.ast.data_b[st as usize];
                        let (cr, tr) = self.check_expr(rhs, depth + 1);
                        let slot = self.next_slot;
                        self.bind_pattern(pat, tr, MULT_MANY, 0);
                        binds.push((slot, cr));
                    } else {
                        let (ce, te) = self.check_expr(st, depth + 1);
                        last_c = ce;
                        last_ty = te;
                    }
                }
                self.exit_scope(mark);
                let rep = self.cells.core_rep(&self.hdr.global_types, last_ty);
                for &(slot, vc) in binds.iter().rev() {
                    last_c = self.chunk.push(CORE_LET, rep, slot, vc, last_c);
                }
                (last_c, last_ty)
            }
            AST_EXPR_TUPLE | AST_EXPR_LIST | AST_EXPR_RECORD => {
                let base = self.scratch.len();
                let mut elem_ty = TID_ANY;
                for k in 0..(b as usize) {
                    let elem = self.ast.extra[a as usize + k];
                    let val_node = if (elem as usize) < self.ast.tag.len()
                        && self.ast.tag[elem as usize] == AST_EXPR_FIELD_INIT
                    {
                        self.ast.data_b[elem as usize]
                    } else {
                        elem
                    };
                    let (ce, te) = self.check_expr(val_node, depth + 1);
                    elem_ty = te;
                    self.scratch.push(ce);
                }
                let (es, el) = self.chunk.push_extra(&self.scratch[base..]);
                self.scratch.truncate(base);
                let core_tag = match tag {
                    AST_EXPR_TUPLE => if b == 0 { CORE_UNIT } else { CORE_TUPLE },
                    AST_EXPR_LIST => CORE_LIST,
                    _ => CORE_RECORD,
                };
                let out_ty = if tag == AST_EXPR_LIST {
                    self.cells.mk_list(elem_ty)
                } else if b == 0 {
                    TID_UNIT
                } else {
                    TID_PTR
                };
                let rep = if b == 0 && tag == AST_EXPR_TUPLE { CT_UNIT } else { CT_PTR };
                let c = self.chunk.push(core_tag, rep, 0, es, el);
                (c, out_ty)
            }
            AST_EXPR_PROJ => {
                let (cb, _tb) = self.check_expr(a, depth + 1);
                let fh = self.tokens.hash[tok as usize] as u32;
                let fv = self.cells.fresh_var();
                let c = self.chunk.push(CORE_PROJ, CT_I64, 0, cb, fh);
                (c, fv)
            }
            AST_EXPR_ANN => self.check_expr(a, depth + 1),
            AST_EXPR_WHERE => {
                let mark = self.locals.len();
                if b != NO_NODE && (b as usize) < self.ast.tag.len() {
                    let es = self.ast.data_a[b as usize] as usize;
                    let el = self.ast.data_b[b as usize] as usize;
                    for k in 0..el {
                        let sub = self.ast.extra[es + k];
                        if (sub as usize) < self.ast.tag.len() && self.ast.tag[sub as usize] == AST_DECL_VAL_DEF {
                            let st = self.ast.tok[sub as usize];
                            let sh = self.tokens.hash[st as usize];
                            let fv = self.cells.fresh_var();
                            self.bind_local(sh, fv, MULT_MANY);
                            let _ = self.check_expr(self.ast.data_b[sub as usize], depth + 1);
                        }
                    }
                }
                let res = self.check_expr(a, depth + 1);
                self.exit_scope(mark);
                res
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

    #[inline]
    fn instantiate_scheme(&mut self, mut tid: u32) -> u32 {
        let mut hops = 0;
        while hops < 8 && (tid as usize) < self.hdr.global_types.tag.len() {
            if self.hdr.global_types.tag[tid as usize] == TY_FORALL {
                tid = self.hdr.global_types.data_b[tid as usize];
                hops += 1;
            } else {
                break;
            }
        }
        tid
    }
}

/// Execute Phase 3 end-to-end across all 524 stdlib modules:
/// Wave 0 (global header index + `TypeSlab`) + Wave 1 (18-core parallel body check & `CoreSlab`).
pub fn check_and_lower_all(slab: &SourceSlab, tokens: &CpuTokenSlab, ast: &AstSlab) -> (HeaderIndex, CoreSlab) {
    let t_hdr = Instant::now();
    let hdr = build_header_index(slab, tokens, ast);
    let header_ms = t_hdr.elapsed().as_secs_f64() * 1000.0;

    let t_chk = Instant::now();
    let total_fns = hdr.fn_def_ids.len();
    let num_groups = 72usize.min(total_fns.max(1));
    let fns_per_group = (total_fns + num_groups - 1) / num_groups;
    let src_bytes = slab.bytes.as_slice();

    let chunks: Vec<LocalCoreChunk> = (0..num_groups)
        .into_par_iter()
        .map(|g| {
            let f0 = g * fns_per_group;
            let f1 = ((g + 1) * fns_per_group).min(total_fns);
            if f0 >= f1 {
                return LocalCoreChunk::with_capacity(0, 0);
            }
            let mut chunk = LocalCoreChunk::with_capacity((f1 - f0) * 24, f1 - f0);
            let mut cells = LocalCellStore::new();
            let mut locals = Vec::with_capacity(32);
            let mut scratch = Vec::with_capacity(64);

            for i in f0..f1 {
                let def_id = hdr.fn_def_ids[i];
                let info = hdr.defs[def_id as usize];
                cells.reset();
                locals.clear();
                scratch.clear();
                let node_start = chunk.tag.len() as u32;

                let mut checker = BodyChecker {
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
                };

                // Bind function parameters from `AST_DECL_VAL_DEF`'s pattern tuple + scheme arrows
                let mut expected_ret = checker.instantiate_scheme(info.scheme_ty);
                if (info.root_node as usize) < ast.tag.len()
                    && ast.tag[info.root_node as usize] == AST_DECL_VAL_DEF
                {
                    let pat_node = ast.data_a[info.root_node as usize];
                    if pat_node != NO_NODE && (pat_node as usize) < ast.tag.len() {
                        let es = ast.data_a[pat_node as usize] as usize;
                        let el = ast.data_b[pat_node as usize] as usize;
                        for k in 0..el {
                            let p = ast.extra[es + k];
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
                            checker.bind_pattern(p, param_ty, mult, 0);
                        }
                    }
                }

                let (root_core, body_ty) = checker.check_expr(info.body_node, 0);
                checker.chunk.unifications += 1;
                if !checker.cells.unify(&hdr.global_types, body_ty, expected_ret, 0) {
                    checker.chunk.type_warnings += 1;
                }
                let ret_rep = checker.cells.core_rep(&hdr.global_types, body_ty);
                let local_count = checker.next_slot;
                let effect_mask = checker.effect_mask;
                let is_leaf = if checker.is_leaf { 1 } else { 0 };
                let ownership_ok = if checker.ownership_ok { 1 } else { 0 };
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
            chunk
        })
        .collect();
    let check_ms = t_chk.elapsed().as_secs_f64() * 1000.0;

    // Parallel offset-rebase & scatter into one global flat `CoreSlab`!
    let t_merge = Instant::now();
    let mut node_bases = Vec::with_capacity(chunks.len());
    let mut extra_bases = Vec::with_capacity(chunks.len());
    let mut fn_bases = Vec::with_capacity(chunks.len());
    let mut total_nodes = 0usize;
    let mut total_extra = 0usize;
    let mut total_fn_metas = 0usize;
    let mut total_resolved_refs = 0usize;
    let mut total_unifications = 0usize;
    let mut type_warnings = 0usize;
    let mut ownership_violations = 0usize;

    for ch in &chunks {
        node_bases.push(total_nodes as u32);
        extra_bases.push(total_extra as u32);
        fn_bases.push(total_fn_metas);
        total_nodes += ch.tag.len();
        total_extra += ch.extra.len();
        total_fn_metas += ch.fns.len();
        total_resolved_refs += ch.resolved_refs;
        total_unifications += ch.unifications;
        type_warnings += ch.type_warnings;
        ownership_violations += ch.ownership_violations;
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

    chunks.par_iter().enumerate().for_each(|(i, ch)| {
        let nb = node_bases[i];
        let eb = extra_bases[i];
        let fb = fn_bases[i];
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
                    if m.root_core != NO_CORE { m.root_core += nb; }
                    m.node_start += nb;
                    *f_out.add(k) = m;
                }
            }
        }
    });
    let merge_ms = t_merge.elapsed().as_secs_f64() * 1000.0;

    let core = CoreSlab {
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
