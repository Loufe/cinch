//! Flat Structure-of-Arrays (SoA) `CoreSlab` — aligned with `compiler/cinch/core/arena.cinch`.
//!
//! Typed, name-resolved, ownership-annotated Core IR in contiguous arrays ready for
//! GPU/SIMD bitvector dataflow (Phase 4) and direct AArch64 dev codegen (Phase 5).

pub const NO_CORE: u32 = u32::MAX;

// ── Core IR node tags ───────────────────────────────────────────────────────
pub const CORE_LOCAL: u8 = 1;     // data_a = local_slot, data_b = 0
pub const CORE_GLOBAL: u8 = 2;    // data_a = def_id, data_b = 0
pub const CORE_CTOR: u8 = 3;      // data_a = ctor_tag, data_b = def_id or NO_NODE, aux = arity
pub const CORE_LIT_INT: u8 = 4;   // data_a = imm_lo, data_b = imm_hi (full 64-bit i64!)
pub const CORE_LIT_FLOAT: u8 = 5; // data_a = f64_lo, data_b = f64_hi
pub const CORE_LIT_STR: u8 = 6;   // data_a = src_off, data_b = src_len
pub const CORE_LIT_CHAR: u8 = 7;  // data_a = char_val, data_b = 0
pub const CORE_APP: u8 = 8;       // data_a = fn_node, data_b = arg_node
pub const CORE_PRIMOP: u8 = 9;    // data_a = lhs_node, data_b = rhs_node, aux = prim_opcode
pub const CORE_LAM: u8 = 10;      // data_a = param_slot, data_b = body_node
pub const CORE_LET: u8 = 11;      // data_a = val_node, data_b = body_node, aux = local_slot
pub const CORE_IF: u8 = 12;       // data_a = extra_start, data_b = 3 ([cond, then, else])
pub const CORE_CASE: u8 = 13;     // data_a = extra_start, data_b = len ([scrut, alt0..])
pub const CORE_ALT: u8 = 14;      // data_a = pat_tag, data_b = rhs_node
pub const CORE_TUPLE: u8 = 15;    // data_a = extra_start, data_b = len
pub const CORE_LIST: u8 = 16;     // data_a = extra_start, data_b = len
pub const CORE_RECORD: u8 = 17;   // data_a = extra_start, data_b = len
pub const CORE_PROJ: u8 = 18;     // data_a = base_node, data_b = field_idx, aux = known result type parameter + 1 (0 if unknown)
pub const CORE_NEG: u8 = 19;      // data_a = inner_node, data_b = 0
pub const CORE_UNIT: u8 = 20;     // unit literal `()`
pub const CORE_DICT_ALLOC: u8 = 21; // data_a = inst_id, data_b = extra_start (dict slots), aux = method_count
pub const CORE_DICT_PROJ: u8 = 22;  // data_a = dict_node, data_b = method_slot
pub const CORE_COERCE: u8 = 23;     // data_a = inner_node, data_b = represent_id (zero-cost!)
pub const CORE_PERFORM: u8 = 24;    // data_a = arg_node, data_b = eff_op_id, aux = eff_id
pub const CORE_HANDLE: u8 = 25;     // data_a = extra_start, data_b = extra_len ([body, ret, op_clauses...]), aux = eff_id
pub const CORE_CLOSURE: u8 = 26;    // data_a = fn_def_id, data_b = extra_start (captures), aux = cap_count
pub const CORE_EXTERN_CALL: u8 = 27;// data_a = extern_sym_id, data_b = extra_start (args), aux = arg_count
pub const CORE_INTRINSIC: u8 = 28;  // data_a = extra_start (args), data_b = arg_count, aux = rt_intrinsic_id

pub const CORE_GUARDED_ALT: u8 = 29; // data_a = Boolean condition, data_b = rhs_node

pub const CORE_BYTES: u8 = 31; // extra_start, count of checked U8 expressions
pub const CORE_CTOR_TAG: u8 = 30; // data_a = scrutinee

// ── Pattern alternative kinds (stored in `CoreSlab.aux` for `CORE_ALT`) ─────
pub const ALT_KIND_CTOR: u16 = 0;     // compare heap/unboxed constructor tag == pat_tag
pub const ALT_KIND_INT: u16 = 1;      // compare raw scalar int/char/bool == pat_tag
pub const ALT_KIND_WILDCARD: u16 = 2; // unconditional wildcard / variable match

// ── Primitive binary/unary opcodes (stored in `CoreSlab.aux` for `CORE_PRIMOP`) ──
pub const PRIM_ADD: u16 = 1;
pub const PRIM_SUB: u16 = 2;
pub const PRIM_MUL: u16 = 3;
pub const PRIM_DIV: u16 = 4;
pub const PRIM_MOD: u16 = 5;
pub const PRIM_EQ: u16 = 6;
pub const PRIM_NEQ: u16 = 7;
pub const PRIM_LT: u16 = 8;
pub const PRIM_LE: u16 = 9;
pub const PRIM_GT: u16 = 10;
pub const PRIM_GE: u16 = 11;
pub const PRIM_AND: u16 = 12;
pub const PRIM_OR: u16 = 13;
// Shared by case discrimination, list literals and infix list construction.
pub const LIST_NIL_TAG: u32 = 0;
pub const LIST_CONS_TAG: u32 = 1;
pub const PRIM_CONS: u16 = 14;
pub const PRIM_APPEND: u16 = 15;
pub const PRIM_CALL_OP: u16 = 16; // generic operator call
pub const PRIM_BIT_AND: u16 = 17;
pub const PRIM_BIT_OR: u16 = 18;
pub const PRIM_BIT_XOR: u16 = 19;
pub const PRIM_SHL: u16 = 20;
pub const PRIM_SHR: u16 = 21;
pub const PRIM_ULT: u16 = 22;
pub const PRIM_ULE: u16 = 23;
pub const PRIM_UGT: u16 = 24;
pub const PRIM_UGE: u16 = 25;
pub const PRIM_UDIV: u16 = 26;
pub const PRIM_UMOD: u16 = 27;
pub const PRIM_NOT: u16 = 28;
pub const PRIM_BNOT: u16 = 29;
pub const PRIM_UMULH: u16 = 30;
pub const PRIM_ASHR: u16 = 31;
pub const PRIM_LOAD_U8: u16 = 32;
pub const PRIM_LOAD_U16: u16 = 33;
pub const PRIM_LOAD_U32: u16 = 34;
pub const PRIM_LOAD_U64: u16 = 35;

// ── Core node layout for parallel chunk rebasing ────────────────────────────
pub const CLAY_NONE: u8 = 0;
pub const CLAY_A: u8 = 1;
pub const CLAY_B: u8 = 2;
pub const CLAY_AB: u8 = 3;
pub const CLAY_EXTRA: u8 = 4;
pub const CLAY_CLOSURE: u8 = 5; // data_a = def_id (unrebased), data_b = extra_start (+eb if aux>0), aux = cap_count

pub const CORE_LAYOUT: [u8; 32] = {
    let mut t = [CLAY_NONE; 32];
    t[CORE_APP as usize] = CLAY_AB;
    t[CORE_PRIMOP as usize] = CLAY_AB;
    t[CORE_LAM as usize] = CLAY_B;
    t[CORE_LET as usize] = CLAY_AB;
    t[CORE_IF as usize] = CLAY_EXTRA;
    t[CORE_CASE as usize] = CLAY_EXTRA;
    t[CORE_CTOR_TAG as usize] = CLAY_A;
    t[CORE_GUARDED_ALT as usize] = CLAY_AB;
    t[CORE_ALT as usize] = CLAY_B;
    t[CORE_TUPLE as usize] = CLAY_EXTRA;
    t[CORE_LIST as usize] = CLAY_EXTRA;
    t[CORE_BYTES as usize] = CLAY_EXTRA;
    t[CORE_RECORD as usize] = CLAY_EXTRA;
    t[CORE_PROJ as usize] = CLAY_A;
    t[CORE_NEG as usize] = CLAY_A;
    t[CORE_DICT_PROJ as usize] = CLAY_A;
    t[CORE_COERCE as usize] = CLAY_A;
    t[CORE_PERFORM as usize] = CLAY_A;
    t[CORE_HANDLE as usize] = CLAY_EXTRA;
    t[CORE_CLOSURE as usize] = CLAY_CLOSURE;
    t[CORE_EXTERN_CALL as usize] = CLAY_EXTRA;
    t[CORE_INTRINSIC as usize] = CLAY_EXTRA;
    t
};

/// Metadata for every checked & lowered function/value in the global `CoreSlab`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreFnMeta {
    pub def_id: u32,
    pub mod_id: u32,
    pub name_tok: u32,
    pub name_hash: u64,
    pub root_core: u32,
    pub node_start: u32,
    pub node_count: u32,
    pub arity: u16,
    pub local_count: u16,
    pub ret_rep: u8,
    pub effect_mask: u8,
    pub is_leaf: u8,
    pub ownership_ok: u8,
}

pub struct CoreSlab {
    pub tag: Vec<u8>,
    pub rep: Vec<u8>,       // machine rep CT_I64 / CT_F64 / CT_BOOL / CT_PTR / CT_CLOSURE / CT_UNIT
    pub aux: Vec<u16>,      // prim_opcode / local_slot / flags
    pub data_a: Vec<u32>,
    pub data_b: Vec<u32>,
    pub extra: Vec<u32>,
    pub fns: Vec<CoreFnMeta>,
    // Sparse type evidence for annotations and projections. A machine
    // word alone cannot identify the instance required by a caller.
    pub(crate) pending_fields: Vec<(u32, u64)>,
    pub(crate) nominals: Vec<(u32, crate::projections::TypeName)>,
    pub total_resolved_refs: usize,
    pub total_unifications: usize,
    pub type_warnings: usize,
    pub byte_literal_error: Option<(u32, u32, &'static str)>,
    pub ownership_violations: usize,
    pub header_ms: f64,
    pub check_ms: f64,
    pub merge_ms: f64,
}

impl CoreSlab {
    pub fn validate_byte_literals(&self, slab: &crate::slab::SourceSlab, tokens: &crate::cpu_lex::CpuTokenSlab) -> Result<(), String> {
        let Some((module, token, error)) = self.byte_literal_error else { return Ok(()); };
        let file = &slab.files[module as usize];
        let offset = tokens.off.get(token as usize).copied().unwrap_or(file.start_off);
        let prefix = &slab.bytes.as_slice()[file.start_off as usize..offset as usize];
        let line = prefix.iter().filter(|&&b| b == b'\n').count() + 1;
        let column = prefix.iter().rev().take_while(|&&b| b != b'\n').count() + 1;
        Err(format!("{}:{line}:{column}: {error}", file.path.display()))
    }
}

pub struct LocalCoreChunk {
    pub tag: Vec<u8>,
    pub rep: Vec<u8>,
    pub aux: Vec<u16>,
    pub data_a: Vec<u32>,
    pub data_b: Vec<u32>,
    pub extra: Vec<u32>,
    pub fns: Vec<CoreFnMeta>,
    // Sparse type evidence for annotations and projections. A machine
    // word alone cannot identify the instance required by a caller.
    pub(crate) pending_fields: Vec<(u32, u64)>,
    pub(crate) nominals: Vec<(u32, crate::projections::TypeName)>,
    pub resolved_refs: usize,
    pub unifications: usize,
    pub type_warnings: usize,
    pub byte_literal_error: Option<(u32, u32, &'static str)>,
    pub ownership_violations: usize,
}

impl LocalCoreChunk {
    pub fn with_capacity(nodes: usize, fns: usize) -> Self {
        Self {
            tag: Vec::with_capacity(nodes),
            rep: Vec::with_capacity(nodes),
            aux: Vec::with_capacity(nodes),
            data_a: Vec::with_capacity(nodes),
            data_b: Vec::with_capacity(nodes),
            extra: Vec::with_capacity(nodes / 4),
            fns: Vec::with_capacity(fns),
            pending_fields: Vec::new(),
            nominals: Vec::new(),
            resolved_refs: 0,
            unifications: 0,
            type_warnings: 0,
            byte_literal_error: None,
            ownership_violations: 0,
        }
    }

    #[inline(always)]
    pub fn push(&mut self, tag: u8, rep: u8, aux: u16, data_a: u32, data_b: u32) -> u32 {
        let id = self.tag.len() as u32;
        self.tag.push(tag);
        self.rep.push(rep);
        self.aux.push(aux);
        self.data_a.push(data_a);
        self.data_b.push(data_b);
        id
    }

    #[inline(always)]
    pub fn push_extra(&mut self, items: &[u32]) -> (u32, u32) {
        let s = self.extra.len() as u32;
        self.extra.extend_from_slice(items);
        (s, items.len() as u32)
    }
}
