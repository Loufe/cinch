//! Phase 3B: Flat SoA Typeclass Resolution, Coherence & Overlap Checking,
//! Functional Dependencies, Associated Types / Type Families, `Represent`
//! Coercions, and Parallel Dictionary Elaboration.
//!
//! Zero heap pointer graphs, zero String hash maps: all 169 `signature`s,
//! 637 `instance`s, 36 `type family`s, and `Represent` newtypes live in dense
//! flat arrays indexed by `u32` IDs and 64-bit FNV-1a hashes.

mod family;
mod specialize;
mod signatures;
use crate::projections;
use family::{Patterns, family_equation};
use crate::ast_slab::*;
use crate::check::{FlatHashMap, GlobalId, HeaderIndex, ModuleScope};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;
use std::collections::HashMap;

const H_EQ_OP: u64 = fnv1a(b"=");
const H_DARROW: u64 = fnv1a(b"=>");
const H_ARROW: u64 = fnv1a(b"->");
const H_PIPE: u64 = fnv1a(b"|");
const H_COMMA: u64 = fnv1a(b",");
const H_WHERE: u64 = fnv1a(b"where");
const H_LAW: u64 = fnv1a(b"law");
const H_TYPE: u64 = fnv1a(b"type");
const H_REPRESENT: u64 = fnv1a(b"Represent");
const H_COERCE: u64 = fnv1a(b"coerce");
const H_UNBOXED: u64 = fnv1a(b"unboxed");
const H_REPR: u64 = fnv1a(b"repr");

#[inline(always)]
fn mix2(a: u64, b: u64) -> u64 {
    let mut h = a ^ 0x9e37_79b9_7f4a_7c15;
    h = (h ^ b).wrapping_mul(1099511628211);
    h ^ (h >> 33)
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ClassInfo {
    pub class_id: u32,
    pub name_hash: u64,
    pub mod_id: u32,
    pub arity: u16,
    pub method_start: u32,
    pub method_len: u16,
    pub fundep_start: u32,
    pub fundep_len: u16,
    pub assoc_start: u32,
    pub assoc_len: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct MethodInfo {
    pub class_id: u32,
    pub name_hash: u64,
    pub slot_idx: u16,
    // Saturation arity and bare class parameter returned by this method.
    result_param: Option<(usize, usize, usize)>,
    /// Range of (method argument, class parameter) pairs in ClassSlab.
    pub slot_start: u32,
    pub slot_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct FundepInfo {
    pub class_id: u32,
    /// Bitmask of determining type parameter positions (0..32).
    pub det_mask: u32,
    /// Bitmask of determined type parameter positions (0..32).
    pub dep_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InstanceInfo {
    pub inst_id: u32,
    pub class_id: u32,
    pub class_hash: u64,
    pub mod_id: u32,
    pub name_hash: u64,
    /// Up to 4 head type constructor/shape hashes (0 = wildcard / type variable!).
    pub head_hashes: [u64; 4],
    pub head_arity: u8,
    /// Bit `i` is 1 iff head argument `i` is a polymorphic type variable.
    pub var_mask: u8,
    pub ctx_count: u8,
    pub is_represent: u8,
    pub impl_start: u32,
    pub impl_len: u16,
    pub _pad0: u16,
    /// Start index into `ClassSlab::inst_ctxs` (length = `ctx_count`).
    pub ctx_start: u32,
}

/// Flat POD representation of an instance premise constraint `(Class A0..Ak) => ...`.
/// Shared verbatim with `shaders/dict_resolve.metal` for zero-copy Metal GPU dispatch.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InstanceCtx {
    pub class_id: u32,
    pub arg_arity: u8,
    /// Bit `i` is 1 iff premise argument `i` refers to a head type variable.
    pub var_mask: u8,
    /// When `var_mask` bit `i` is 1, `head_var_slot[i]` is the head arg index (0..3) to substitute, else 0xFF.
    pub head_var_slot: [u8; 4],
    pub _pad0: u16,
    pub class_hash: u64,
    pub arg_hashes: [u64; 4],
}

/// Flat POD constraint query (`Class A0..Ak`), shared verbatim with `shaders/dict_resolve.metal`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DictGoalQuery {
    pub class_id: u32,
    pub arity: u8,
    pub _pad: [u8; 3],
    pub arg_hashes: [u64; 4],
}

/// Compact resolution status returned by CPU SIMD/tabled and Metal GPU solvers.
pub const DICT_STATUS_SOLVED: u32 = 1;
pub const DICT_STATUS_NO_INSTANCE: u32 = 2;
pub const DICT_STATUS_CYCLE: u32 = 3;
pub const DICT_STATUS_DEPTH_LIMIT: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DictResolveOut {
    pub inst_id: u32,
    pub status: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictResolveResult {
    Solved(u32),
    NoInstance,
    Cycle,
    DepthExceeded,
}

impl DictResolveResult {
    #[inline(always)]
    pub fn from_out(o: DictResolveOut) -> Self {
        match o.status {
            DICT_STATUS_SOLVED => Self::Solved(o.inst_id),
            DICT_STATUS_CYCLE => Self::Cycle,
            DICT_STATUS_DEPTH_LIMIT => Self::DepthExceeded,
            _ => Self::NoInstance,
        }
    }
}

#[inline(always)]
pub fn hash_dict_goal(q: &DictGoalQuery) -> (u64, u64) {
    let mut lo = (q.class_id as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (q.arity as u64);
    let mut hi = ((q.class_id as u64) ^ 0xbf58_476d_1ce4_e5b9).wrapping_mul(0x94d0_49bb_1331_11eb);
    let n = (q.arity as usize).min(4);
    for i in 0..n {
        let a = q.arg_hashes[i];
        lo = (lo ^ a).wrapping_mul(1099511628211);
        hi = (hi.rotate_left(13) ^ a.wrapping_mul(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    }
    lo ^= lo >> 33;
    hi ^= hi >> 31;
    (lo, hi)
}

const SOA_CTRL_EMPTY: u8 = 0x00;

#[inline(always)]
fn soa_h2_tag(hi: u64) -> u8 {
    0x80 | ((hi >> 57) as u8)
}

#[inline(always)]
unsafe fn soa_match_ctrl_16(ptr: *const u8, needle: u8) -> u16 {
    #[cfg(target_arch = "aarch64")]
    {
        use core::arch::aarch64::{
            vaddv_u8, vandq_u8, vceqq_u8, vdupq_n_u8, vget_high_u8, vget_low_u8, vld1q_u8,
        };
        const WEIGHTS: [u8; 16] = [1, 2, 4, 8, 16, 32, 64, 128, 1, 2, 4, 8, 16, 32, 64, 128];
        let cmp = vceqq_u8(vld1q_u8(ptr), vdupq_n_u8(needle));
        let masked = vandq_u8(cmp, vld1q_u8(WEIGHTS.as_ptr()));
        let lo = vaddv_u8(vget_low_u8(masked)) as u16;
        let hi = vaddv_u8(vget_high_u8(masked)) as u16;
        return lo | (hi << 8);
    }
    #[cfg(target_arch = "x86_64")]
    {
        use core::arch::x86_64::{_mm_cmpeq_epi8, _mm_loadu_si128, _mm_movemask_epi8, _mm_set1_epi8, __m128i};
        let cmp = _mm_cmpeq_epi8(_mm_loadu_si128(ptr as *const __m128i), _mm_set1_epi8(needle as i8));
        return _mm_movemask_epi8(cmp) as u16;
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    {
        let mut mask = 0u16;
        for lane in 0..16 {
            if *ptr.add(lane) == needle {
                mask |= 1u16 << lane;
            }
        }
        mask
    }
}

/// Flat SoA SwissTable for tabled typeclass resolution (16-way SIMD control-byte probing).
pub struct SoaDictTable {
    ctrl: Vec<u8>,
    keys_lo: Vec<u64>,
    keys_hi: Vec<u64>,
    out_inst: Vec<u32>,
    out_status: Vec<u32>,
    mask: usize,
    pub len: usize,
    pub hits: usize,
}

impl SoaDictTable {
    pub fn with_capacity(cap_hint: usize) -> Self {
        let cap = cap_hint.next_power_of_two().max(32);
        Self {
            ctrl: vec![SOA_CTRL_EMPTY; cap + 16],
            keys_lo: vec![0u64; cap],
            keys_hi: vec![0u64; cap],
            out_inst: vec![u32::MAX; cap],
            out_status: vec![0u32; cap],
            mask: cap - 1,
            len: 0,
            hits: 0,
        }
    }

    pub fn clear(&mut self) {
        self.ctrl.fill(SOA_CTRL_EMPTY);
        self.len = 0;
        self.hits = 0;
    }

    fn rehash(&mut self, new_cap: usize) {
        let new_mask = new_cap - 1;
        let mut n_ctrl = vec![SOA_CTRL_EMPTY; new_cap + 16];
        let mut n_lo = vec![0u64; new_cap];
        let mut n_hi = vec![0u64; new_cap];
        let mut n_inst = vec![u32::MAX; new_cap];
        let mut n_stat = vec![0u32; new_cap];
        let old_cap = self.mask + 1;
        for i in 0..old_cap {
            let tag = self.ctrl[i];
            if tag == SOA_CTRL_EMPTY {
                continue;
            }
            let lo = self.keys_lo[i];
            let mut pos = (lo as usize) & new_mask;
            loop {
                let em = unsafe { soa_match_ctrl_16(n_ctrl.as_ptr().add(pos), SOA_CTRL_EMPTY) };
                if em != 0 {
                    let slot = (pos + em.trailing_zeros() as usize) & new_mask;
                    n_ctrl[slot] = tag;
                    if slot < 16 {
                        n_ctrl[new_cap + slot] = tag;
                    }
                    n_lo[slot] = lo;
                    n_hi[slot] = self.keys_hi[i];
                    n_inst[slot] = self.out_inst[i];
                    n_stat[slot] = self.out_status[i];
                    break;
                }
                pos = (pos + 16) & new_mask;
            }
        }
        self.ctrl = n_ctrl;
        self.keys_lo = n_lo;
        self.keys_hi = n_hi;
        self.out_inst = n_inst;
        self.out_status = n_stat;
        self.mask = new_mask;
    }

    #[inline]
    pub fn get(&mut self, lo: u64, hi: u64) -> Option<DictResolveOut> {
        let value = self.lookup(lo, hi);
        self.hits += usize::from(value.is_some());
        value
    }

    fn lookup(&self, lo: u64, hi: u64) -> Option<DictResolveOut> {
        let tag = soa_h2_tag(hi);
        let mut pos = (lo as usize) & self.mask;
        loop {
            let mut mm = unsafe { soa_match_ctrl_16(self.ctrl.as_ptr().add(pos), tag) };
            while mm != 0 {
                let lane = mm.trailing_zeros() as usize;
                let slot = (pos + lane) & self.mask;
                if unsafe { *self.keys_lo.get_unchecked(slot) == lo && *self.keys_hi.get_unchecked(slot) == hi } {
                    return Some(DictResolveOut {
                        inst_id: unsafe { *self.out_inst.get_unchecked(slot) },
                        status: unsafe { *self.out_status.get_unchecked(slot) },
                    });
                }
                mm &= mm - 1;
            }
            let em = unsafe { soa_match_ctrl_16(self.ctrl.as_ptr().add(pos), SOA_CTRL_EMPTY) };
            if em != 0 {
                return None;
            }
            pos = (pos + 16) & self.mask;
        }
    }

    #[inline]
    pub fn insert(&mut self, lo: u64, hi: u64, out: DictResolveOut) {
        let cap = self.mask + 1;
        if (self.len + 1) * 8 >= cap * 7 {
            self.rehash(cap * 2);
        }
        let cap = self.mask + 1;
        let tag = soa_h2_tag(hi);
        let mut pos = (lo as usize) & self.mask;
        loop {
            let mut mm = unsafe { soa_match_ctrl_16(self.ctrl.as_ptr().add(pos), tag) };
            while mm != 0 {
                let lane = mm.trailing_zeros() as usize;
                let slot = (pos + lane) & self.mask;
                if self.keys_lo[slot] == lo && self.keys_hi[slot] == hi {
                    self.out_inst[slot] = out.inst_id;
                    self.out_status[slot] = out.status;
                    return;
                }
                mm &= mm - 1;
            }
            let em = unsafe { soa_match_ctrl_16(self.ctrl.as_ptr().add(pos), SOA_CTRL_EMPTY) };
            if em != 0 {
                let slot = (pos + em.trailing_zeros() as usize) & self.mask;
                self.ctrl[slot] = tag;
                if slot < 16 {
                    self.ctrl[cap + slot] = tag;
                }
                self.keys_lo[slot] = lo;
                self.keys_hi[slot] = hi;
                self.out_inst[slot] = out.inst_id;
                self.out_status[slot] = out.status;
                self.len += 1;
                return;
            }
            pos = (pos + 16) & self.mask;
        }
    }
}

/// SIMD-accelerated 4-argument head match (`head_hashes[0..4]` vs `query_args[0..4]`) with `var_mask`.
/// Returns `Some(specificity)` if matched, or `None`.
#[inline(always)]
fn simd_match_head4(head: &[u64; 4], var_mask: u8, n: usize, query: &[u64; 4]) -> Option<u8> {
    let active_mask = ((1u8 << n) - 1) & !var_mask;
    if active_mask == 0 {
        return Some(0);
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        use core::arch::aarch64::{vceqq_u64, vgetq_lane_u64, vld1q_u64};
        let c01 = vceqq_u64(vld1q_u64(head.as_ptr()), vld1q_u64(query.as_ptr()));
        let c23 = vceqq_u64(vld1q_u64(head.as_ptr().add(2)), vld1q_u64(query.as_ptr().add(2)));
        let eq_mask = ((vgetq_lane_u64::<0>(c01) != 0) as u8)
            | (((vgetq_lane_u64::<1>(c01) != 0) as u8) << 1)
            | (((vgetq_lane_u64::<0>(c23) != 0) as u8) << 2)
            | (((vgetq_lane_u64::<1>(c23) != 0) as u8) << 3);
        if (eq_mask & active_mask) == active_mask {
            return Some(active_mask.count_ones() as u8);
        }
        return None;
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        for i in 0..n {
            if (active_mask & (1u8 << i)) != 0 && head[i] != query[i] {
                return None;
            }
        }
        Some(active_mask.count_ones() as u8)
    }
}

/// SIMD-accelerated SoA active-goal stack for immediate cycle detection (`A -> B -> A`).
#[derive(Default)]
struct SoaActiveStack {
    lo: Vec<u64>,
    hi: Vec<u64>,
}

impl SoaActiveStack {
    #[inline]
    fn contains(&self, k_lo: u64, k_hi: u64) -> bool {
        let len = self.lo.len();
        let mut i = 0;
        #[cfg(target_arch = "aarch64")]
        unsafe {
            use core::arch::aarch64::{vceqq_u64, vdupq_n_u64, vld1q_u64, vmaxvq_u32, vreinterpretq_u32_u64};
            let needle = vdupq_n_u64(k_lo);
            let ptr = self.lo.as_ptr();
            while i + 2 <= len {
                let cmp = vceqq_u64(vld1q_u64(ptr.add(i)), needle);
                if vmaxvq_u32(vreinterpretq_u32_u64(cmp)) != 0 {
                    if (*self.lo.get_unchecked(i) == k_lo && *self.hi.get_unchecked(i) == k_hi)
                        || (*self.lo.get_unchecked(i + 1) == k_lo && *self.hi.get_unchecked(i + 1) == k_hi)
                    {
                        return true;
                    }
                }
                i += 2;
            }
        }
        while i < len {
            if self.lo[i] == k_lo && self.hi[i] == k_hi {
                return true;
            }
            i += 1;
        }
        false
    }

    #[inline(always)]
    fn push(&mut self, k_lo: u64, k_hi: u64) {
        self.lo.push(k_lo);
        self.hi.push(k_hi);
    }

    #[inline(always)]
    fn pop(&mut self) {
        self.lo.pop();
        self.hi.pop();
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct InstanceMethodImpl {
    pub inst_id: u32,
    pub method_hash: u64,
    pub rhs_def_hash: u64,
    pub body_def: Option<u32>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeFamilyEq {
    pub fam_hash: u64,
    pub lhs_hashes: [u64; 4],
    pub lhs_arity: u8,
    pub lhs_vars: u8,
    /// 1-based LHS slot for the RHS head and each argument. Zero denotes a constant.
    pub rhs_bindings: [u8; 5],
    pub rhs_hash: u64,
    pub rhs_args: [u64; 4],
    pub rhs_arity: u8,
    pub mod_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RepresentCoercion {
    pub coercion_id: u32,
    pub src_hash: u64,
    pub dst_hash: u64,
    pub is_unboxed_newtype: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoherenceErrorKind {
    OverlappingInstance,
    FundepConflict,
    TypeFamilyConflict,
}

#[derive(Clone, Debug)]
pub struct CoherenceError {
    pub kind: CoherenceErrorKind,
    pub class_or_fam_hash: u64,
    pub mod_a: u32,
    pub mod_b: u32,
}

pub struct ClassSlab {
    pub classes: Vec<ClassInfo>,
    pub methods: Vec<MethodInfo>,
    pub fundeps: Vec<FundepInfo>,
    pub instances: Vec<InstanceInfo>,
    /// CSR offsets by `class_id`: `csr_instances[class_inst_offsets[cid]..class_inst_offsets[cid+1]]`.
    pub class_inst_offsets: Vec<u32>,
    /// Instances grouped contiguously by `class_id` for O(k_c) SIMD/GPU matching.
    pub csr_instances: Vec<InstanceInfo>,
    /// Flat SoA premise constraints referenced by `InstanceInfo::{ctx_start, ctx_count}`.
    pub inst_ctxs: Vec<InstanceCtx>,
    pub inst_impls: Vec<InstanceMethodImpl>,
    pub type_family_eqs: Vec<TypeFamilyEq>,
    pub represent_coercions: Vec<RepresentCoercion>,
    /// Nominal identities are erased by machine representations (Int and U8
    /// both lower to CT_I64). Keep the original argument names for dispatch.
    signatures: signatures::Signatures,
    callback_params: HashMap<u32, Vec<(usize, usize)>>,
    callback_results: HashMap<(u32, usize), (usize, u64)>,
    methods_by_def: Vec<u32>,
    argument_slots: Vec<MethodArgument>,
    applications: HashMap<u64, (u64, usize)>,
    record_decls: HashMap<u64, u32>,
    field_types: HashMap<(u64, u32), u64>,
    projected_premises: HashMap<u32, Vec<(usize, usize, u32)>>,
    composite_types: HashMap<u32, u64>,
    field_results: HashMap<(u64, u32, usize), u64>,
    constructor_fields: HashMap<u64, Vec<projections::Field>>,
    list_types: Vec<Option<u64>>,
    specialized_heads: std::collections::HashSet<(u32, u64)>,
    pub class_by_hash: FlatHashMap,
    pub method_by_hash: FlatHashMap,
    pub tf_reduce_map: FlatHashMap,
    patterns: Patterns,
    family_answers: SoaDictTable,
    representations: RepresentationGraph,
    pub coherence_errors: Vec<CoherenceError>,
    pub dicts_elaborated: usize,
    pub static_devirt_calls: usize,
    pub coercions_eliminated: usize,
    pub tf_reductions: usize,
    pub build_ms: f64,
    pub elaborate_ms: f64,
}

impl ClassSlab {
    /// Returns the first edge of a valid path, or zero for reflexivity.
    pub fn lookup_represent_coercion(&self, src_hash: u64, dst_hash: u64) -> Option<u32> {
        self.representations.first_edge(src_hash, dst_hash)
    }

    /// Resolve a concrete typeclass constraint `Class T0..Tk` using CSR lookup + NEON SIMD 4-arg matching.
    #[inline]
    pub fn resolve_instance_by_id(&self, cid: u32, arity: usize, qargs: &[u64; 4]) -> Option<&InstanceInfo> {
        let idx = cid as usize;
        if idx + 1 >= self.class_inst_offsets.len() {
            return None;
        }
        let s = self.class_inst_offsets[idx] as usize;
        let e = self.class_inst_offsets[idx + 1] as usize;
        let mut best: Option<(&InstanceInfo, u8)> = None;
        let mut tied = false;
        if arity > 4 { return None; }
        for inst in &self.csr_instances[s..e] {
            if inst.head_arity as usize != arity {
                continue;
            }
            let n = (inst.head_arity as usize).min(arity).min(4);
            if let Some(spec) = simd_match_head4(&inst.head_hashes, inst.var_mask, n, qargs) {
                if best.map_or(true, |(_, bs)| spec > bs) {
                    best = Some((inst, spec));
                    tied = false;
                } else if best.is_some_and(|(_, bs)| bs == spec) {
                    tied = true;
                }
            }
        }
        if tied { None } else { best.map(|(inst, _)| inst) }
    }

    /// Resolve a concrete typeclass constraint `Class T0..Tk` to its unique `InstanceInfo` index.
    pub fn resolve_instance(&self, class_hash: u64, arg_hashes: &[u64]) -> Option<u32> {
        let cid = self.class_by_hash.get(class_hash)?;
        let mut qargs = [0u64; 4];
        let n = arg_hashes.len().min(4);
        qargs[..n].copy_from_slice(&arg_hashes[..n]);
        self.resolve_instance_by_id(cid, arg_hashes.len(), &qargs).map(|inst| inst.inst_id)
    }

    /// Recursive tabled typeclass resolution with active-stack cycle detection and
    /// NEON-SIMD SwissTable subgoal memoization (Selsam, Ullrich, de Moura 2020).
    pub fn resolve_goal_tabled(&self, query: DictGoalQuery, table: &mut SoaDictTable) -> DictResolveResult {
        let mut active = SoaActiveStack::default();
        DictResolveResult::from_out(self.resolve_goal_rec(query, 0, table, &mut active))
    }

    fn resolve_goal_rec(
        &self,
        query: DictGoalQuery,
        depth: u32,
        table: &mut SoaDictTable,
        active: &mut SoaActiveStack,
    ) -> DictResolveOut {
        if depth > 64 {
            return DictResolveOut {
                inst_id: u32::MAX,
                status: DICT_STATUS_DEPTH_LIMIT,
            };
        }
        let (k_lo, k_hi) = hash_dict_goal(&query);
        if active.contains(k_lo, k_hi) {
            return DictResolveOut {
                inst_id: u32::MAX,
                status: DICT_STATUS_CYCLE,
            };
        }
        if let Some(cached) = table.get(k_lo, k_hi) {
            return cached;
        }
        let Some(inst) = self.resolve_instance_by_id(query.class_id, query.arity as usize, &query.arg_hashes) else {
            let out = DictResolveOut {
                inst_id: u32::MAX,
                status: DICT_STATUS_NO_INSTANCE,
            };
            table.insert(k_lo, k_hi, out);
            return out;
        };

        active.push(k_lo, k_hi);
        let c0 = inst.ctx_start as usize;
        let c1 = (c0 + inst.ctx_count as usize).min(self.inst_ctxs.len());
        let mut result = DictResolveOut {
            inst_id: inst.inst_id,
            status: DICT_STATUS_SOLVED,
        };
        for ctx in &self.inst_ctxs[c0..c1] {
            if ctx.class_id == u32::MAX {
                result = DictResolveOut {
                    inst_id: u32::MAX,
                    status: DICT_STATUS_NO_INSTANCE,
                };
                break;
            }
            let mut sub_args = ctx.arg_hashes;
            let an = (ctx.arg_arity as usize).min(4);
            for i in 0..an {
                if (ctx.var_mask & (1u8 << i)) != 0 {
                    let slot = ctx.head_var_slot[i] as usize;
                    if slot < 4 {
                        sub_args[i] = query.arg_hashes[slot];
                    }
                }
            }
            let sub_q = DictGoalQuery {
                class_id: ctx.class_id,
                arity: ctx.arg_arity,
                _pad: [0; 3],
                arg_hashes: sub_args,
            };
            let sub_out = self.resolve_goal_rec(sub_q, depth + 1, table, active);
            if sub_out.status != DICT_STATUS_SOLVED {
                result = sub_out;
                break;
            }
        }
        active.pop();
        if matches!(result.status, DICT_STATUS_SOLVED | DICT_STATUS_NO_INSTANCE) {
            table.insert(k_lo, k_hi, result);
        }
        result
    }

    /// Parallel multi-core batch constraint resolution using thread-local NEON-SIMD `SoaDictTable`s.
    pub fn resolve_batch_parallel(&self, queries: &[DictGoalQuery]) -> Vec<DictResolveResult> {
        if queries.len() < 64 {
            let mut table = SoaDictTable::with_capacity(queries.len().max(32));
            return queries.iter().map(|&q| self.resolve_goal_tabled(q, &mut table)).collect();
        }
        let chunk_size = (queries.len() / rayon::current_num_threads().max(1)).max(32);
        queries
            .par_chunks(chunk_size)
            .flat_map_iter(|chunk| {
                let mut table = SoaDictTable::with_capacity(chunk.len().min(4096));
                chunk
                    .iter()
                    .map(|&q| self.resolve_goal_tabled(q, &mut table))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

#[inline(always)]
fn tf_key(fam_hash: u64, args: &[u64]) -> u64 {
    let mut h = fam_hash.rotate_left(21) ^ args.len() as u64;
    for &a in args.iter().take(4) {
        h = mix2(h, a);
    }
    h
}

fn equation(eqs: &[TypeFamilyEq], index: &FlatHashMap, head: u64, args: &[u64]) -> Option<u32> {
    let id = index.get(tf_key(head, args))?;
    let eq = &eqs[id as usize];
    (eq.fam_hash == head && &eq.lhs_hashes[..eq.lhs_arity as usize] == args).then_some(id)
}

// The exact ground slab has at most one successor per equation. Memoize
// terminal equation IDs and cycles, including paths leading into a cycle.
fn normalize_equations(eqs: &[TypeFamilyEq], index: &FlatHashMap) -> SoaDictTable {
    let mut answers = SoaDictTable::with_capacity(eqs.len().max(16));
    let mut active = SoaActiveStack::default();
    for root in 0..eqs.len() as u32 {
        let mut id = root;
        let answer = loop {
            let eq = &eqs[id as usize];
            if let Some(done) = answers.get(id as u64, eq.fam_hash) { break done; }
            if active.contains(id as u64, eq.fam_hash) {
                break DictResolveOut { inst_id: u32::MAX, status: DICT_STATUS_CYCLE };
            }
            active.push(id as u64, eq.fam_hash);
            match equation(eqs, index, eq.rhs_hash, &eq.rhs_args[..eq.rhs_arity as usize]) {
                Some(next) => id = next,
                None => break DictResolveOut { inst_id: id, status: DICT_STATUS_SOLVED },
            }
        };
        while let Some(&key) = active.lo.last() {
            answers.insert(key, eqs[key as usize].fam_hash, answer);
            active.pop();
        }
    }
    answers
}

// A spanning forest tables reachability in linear space. A visited endpoint
// closes a diamond or a back edge. No quadratic transitive-closure expansion.
struct RepresentationGraph {
    vertices: SoaDictTable,
    // component, parent, edge to parent, depth
    paths: Vec<(usize, usize, u32, usize)>,
    direct: SoaDictTable,
}

impl RepresentationGraph {
    fn build(edges: &[RepresentCoercion]) -> Self {
        let mut vertices = SoaDictTable::with_capacity(edges.len().max(16));
        let mut direct = SoaDictTable::with_capacity(edges.len().max(16));
        let mut adj: HashMap<u64, Vec<(u64, u32)>> = HashMap::new();
        for edge in edges {
            for (a, b) in [(edge.src_hash, edge.dst_hash), (edge.dst_hash, edge.src_hash)] {
                adj.entry(a).or_default().push((b, edge.coercion_id));
                direct.insert(a, b, DictResolveOut { inst_id: edge.coercion_id, status: DICT_STATUS_SOLVED });
            }
        }
        let mut paths = Vec::new();
        for edge in edges {
            let root = paths.len();
            let mut work = vec![(edge.src_hash, root, 0, 0)];
            while let Some((node, parent, via, depth)) = work.pop() {
                if vertices.lookup(node, 0).is_some() { continue; }
                let id = paths.len();
                vertices.insert(node, 0, DictResolveOut { inst_id: id as u32, status: DICT_STATUS_SOLVED });
                paths.push((root, parent, via, depth));
                for &(dst, next) in &adj[&node] {
                    work.push((dst, id, next, depth + 1));
                }
            }
        }
        Self { vertices, paths, direct }
    }

    fn first_edge(&self, src: u64, dst: u64) -> Option<u32> {
        if src == 0 || dst == 0 { return None; }
        if src == dst { return Some(0); }
        if let Some(edge) = self.direct.lookup(src, dst) { return Some(edge.inst_id); }
        let a = self.vertices.lookup(src, 0)?.inst_id as usize;
        let mut b = self.vertices.lookup(dst, 0)?.inst_id as usize;
        let (component, _, via, depth) = self.paths[a];
        if component != self.paths[b].0 { return None; }
        while self.paths[b].3 > depth {
            let (_, parent, edge, _) = self.paths[b];
            if parent == a { return Some(edge); }
            b = parent;
        }
        Some(via)
    }
}

impl ClassSlab {
    fn projected_type(&self, name: projections::TypeName) -> Option<u64> {
        use projections::TypeName;
        match name {
            TypeName::Declared(id) => Some(id.class_key()),
            TypeName::Primitive(name) => Some(name),
            TypeName::Composite(node) => self.composite_types.get(&node).copied(),
        }
    }
}

impl GlobalId {
    // Pack only at the class slab boundary, where SIMD lanes hold one word.
    fn class_key(self) -> u64 {
        mix2(self.module as u64, self.member)
    }
}

impl ModuleScope {
    fn key(&self, name: u64) -> u64 {
        self.resolve(name).map_or(name, GlobalId::class_key)
    }

    fn reference(&self, tokens: &CpuTokenSlab, pos: usize, end: usize) -> (u64, usize) {
        let name = tokens.hash[pos];
        if pos + 2 < end && tokens.kind[pos + 1] == TOK_QUAL_SLASH {
            if let Some(id) = self.qualified(name, tokens.hash[pos + 2]) {
                return (id.class_key(), pos + 3);
            }
        }
        (self.key(name), pos + 1)
    }
}

struct MethodArgument {
    slot: usize,
    parameter: usize,
    applied: usize,
}

impl MethodInfo {
    fn slots(self, slots: &[MethodArgument]) -> &[MethodArgument] {
        &slots[self.slot_start as usize..][..self.slot_count as usize]
    }
}

fn shape_step(hash: u64, key: u64) -> u64 {
    (hash ^ key).wrapping_mul(1099511628211)
}

// Alpha-equivalent unconstrained applications share a key. Keep arity
// and the resolved type constructor, independent of binder spelling.
fn generic_head(head: u64, arity: usize) -> u64 {
    mix2(mix2(fnv1a(b"type-application"), head), arity as u64)
}

// Match the grouped shape of an instance head. A nested application is
// one argument, so (F (G A) B) must stay distinct from (F G A B).
fn closed_argument_shape(scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab,
                         arg: usize, mut shape: u64, context: u8) -> Option<u64> {
    let tag = *ast.tag.get(arg)?;
    // Application associates left, arrows associate right.
    let precedence = match tag { AST_TY_ARROW => 0, AST_TY_APP => 1, _ => 2 };
    let grouped = precedence < context;
    if grouped { shape = shape_step(shape, scope.key(fnv1a(b"("))); }
    match tag {
        AST_TY_APP | AST_TY_ARROW => {
            shape = closed_argument_shape(scope, ast, tokens, ast.data_a[arg] as usize, shape, 1)?;
            if tag == AST_TY_ARROW { shape = shape_step(shape, scope.key(H_ARROW)); }
            let right = if tag == AST_TY_ARROW { 0 } else { 2 };
            shape = closed_argument_shape(scope, ast, tokens, ast.data_b[arg] as usize, shape, right)?;
        }
        AST_TY_CON => shape = shape_step(shape, scope.key(tokens.hash[ast.tok[arg] as usize])),
        AST_TY_QUAL => {
            let id = scope.qualified(tokens.hash[ast.data_a[arg] as usize], tokens.hash[ast.data_b[arg] as usize])?;
            shape = shape_step(shape, id.class_key());
        }
        AST_TY_TUPLE => {
            // Preserve grouping and component identities just as in an
            // instance head. A variable component is not a closed type.
            let mut pos = ast.tok[arg] as usize;
            let mut depth = 0;
            loop {
                match *tokens.kind.get(pos)? {
                    TOK_VAR => return None,
                    TOK_PUNCT if tokens.hash[pos] == fnv1a(b"(") => depth += 1,
                    TOK_PUNCT if tokens.hash[pos] == fnv1a(b")") => depth -= 1,
                    _ => {}
                }
                let (key, next) = scope.reference(tokens, pos, tokens.hash.len());
                shape = shape_step(shape, key);
                pos = next;
                if depth <= 0 { break; }
            }
        }
        _ => return None,
    }
    if grouped { shape = shape_step(shape, scope.key(fnv1a(b")"))); }
    Some(shape)
}

/// Extract the primary type-head hash for an argument starting at `pos` inside `[pos..end)`.
/// Handles `(t -> u)` (function shape), `(t, u)` (tuple shape), `[t]` (list shape),
/// concrete constructors (`Int`, `Option`, `Fe`), and polymorphic type variables (`a`).
fn parse_head_arg(scope: &ModuleScope, tokens: &CpuTokenSlab, mut pos: usize, end: usize) -> (u64, bool, usize) {
    if pos >= end {
        return (0, true, pos);
    }
    let k = tokens.kind[pos];
    let fl = tokens.flags[pos];
    if (fl & FLAG_OPEN_DELIM) != 0 {
        let mut depth = 0i32;
        let start = pos;
        let mut has_arrow = false;
        let mut has_comma = false;
        let mut first_con = 0u64;
        while pos < end {
            let f = tokens.flags[pos];
            if (f & FLAG_OPEN_DELIM) != 0 {
                depth += 1;
            } else if (f & FLAG_CLOSE_DELIM) != 0 {
                depth -= 1;
                if depth == 0 {
                    pos += 1;
                    break;
                }
            } else if depth == 1 {
                if tokens.hash[pos] == H_ARROW {
                    has_arrow = true;
                } else if tokens.hash[pos] == H_COMMA {
                    has_comma = true;
                } else if first_con == 0 && tokens.kind[pos] == TOK_CON {
                    first_con = scope.reference(tokens, pos, end).0;
                }
            }
            pos += 1;
        }
        if first_con != 0 && tokens.hash[start] == fnv1a(b"(") && tokens.kind[start + 1] == TOK_CON {
            let (_, next) = scope.reference(tokens, start + 1, pos - 1);
            if next < pos - 1 && (next..pos - 1).all(|i| tokens.kind[i] == TOK_VAR
                && !tokens.hash[next..i].contains(&tokens.hash[i])) {
                return (generic_head(first_con, pos - 1 - next), false, pos);
            }
        }
        let mut shape_hash = 14695981039346656037u64;
        let mut tok_count = 0usize;
        let mut q = start + 1;
        while q < pos.saturating_sub(1) {
            let (hq, next) = scope.reference(tokens, q, pos - 1);
            q = next;
            shape_hash = shape_step(shape_hash, hq);
            tok_count += 1;
        }
        let shape_hash = if tokens.hash[start] == fnv1a(b"[") {
            mix2(fnv1a(b"[]"), shape_hash)
        } else if has_arrow {
            mix2(fnv1a(b"(->)"), shape_hash)
        } else if has_comma {
            mix2(fnv1a(b"(,)"), shape_hash)
        } else if first_con != 0 {
            if tok_count > 1 {
                mix2(first_con, shape_hash)
            } else {
                first_con
            }
        } else {
            return (0, true, pos);
        };
        return (shape_hash, false, pos);
    }
    if k == TOK_CON {
        let (key, next) = scope.reference(tokens, pos, end);
        return (key, false, next);
    }
    if k == TOK_VAR {
        return (tokens.hash[pos], true, pos + 1);
    }
    (0, true, pos + 1)
}

/// Extract header slice of a declaration (tokens on line 0 up to `where` or first newline at depth 0).
#[inline]
fn decl_header_end(tokens: &CpuTokenSlab, start: usize, end: usize) -> usize {
    let mut p = start + 1;
    let mut depth = 0i32;
    while p < end {
        let fl = tokens.flags[p];
        if depth == 0 && ((fl & FLAG_LINE_START) != 0 || tokens.hash[p] == H_WHERE) {
            break;
        }
        if (fl & FLAG_OPEN_DELIM) != 0 {
            depth += 1;
        } else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
            depth -= 1;
        }
        p += 1;
    }
    p
}

/// Scan an indented block body for method names (`name: ...`, `(op): ...`, `name = ...`, `(op) = ...`).
fn scan_block_methods(
    tokens: &CpuTokenSlab,
    body_start: usize,
    end: usize,
    is_instance: bool,
) -> (Vec<u64>, Vec<(u64, u64)>, Vec<TypeFamilyEq>) {
    let mut methods = Vec::new();
    let mut impls = Vec::new();
    let mut assoc_eqs = Vec::new();
    if body_start >= end {
        return (methods, impls, assoc_eqs);
    }
    let item_col = tokens.col[body_start];
    let mut p = body_start;
    while p < end {
        // Find end of this indented item
        let item_start = p;
        let mut scan = p + 1;
        let mut depth = 0i32;
        if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
            depth = 1;
        }
        while scan < end {
            let fl = tokens.flags[scan];
            if depth == 0 && (fl & FLAG_LINE_START) != 0 && tokens.col[scan] <= item_col {
                break;
            }
            if (fl & FLAG_OPEN_DELIM) != 0 {
                depth += 1;
            } else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 {
                depth -= 1;
            }
            scan += 1;
        }

        // Classify item starting at `item_start..scan`
        let h0 = tokens.hash[item_start];
        let k0 = tokens.kind[item_start];
        if h0 == H_LAW {
            // Class law — handled by verify.rs
        } else if h0 == H_TYPE && item_start + 1 < scan {
            // Associated type declaration or instance equation: `type Elem a = Int`
            if let Some(eq) = (item_start + 2..scan).find(|&p| tokens.hash[p] == H_EQ_OP) {
                if let Some(rule) = family_equation(tokens, item_start + 1, eq, scan, 0) {
                    assoc_eqs.push(rule);
                }
            } else {
                methods.push(tokens.hash[item_start + 1]);
            }
        } else {
            // Operator method `(<>): ...` or normal method `foo: ...` / `foo x = ...`
            let (mhash, after_name) = if tokens.hash[item_start] == fnv1a(b"(")
                && item_start + 2 < scan
                && tokens.hash[item_start + 2] == fnv1a(b")")
            {
                (tokens.hash[item_start + 1], item_start + 3)
            } else if k0 == TOK_VAR || k0 == TOK_OP {
                (h0, item_start + 1)
            } else {
                (0, item_start + 1)
            };

            if mhash != 0 {
                if !is_instance {
                    methods.push(mhash);
                } else {
                    // Find `=` and extract RHS primary target hash (if direct forwarding like `(+) = fe-add`)
                    let mut eq_p = after_name;
                    while eq_p < scan && tokens.hash[eq_p] != H_EQ_OP {
                        eq_p += 1;
                    }
                    let rhs_h = if eq_p == after_name && eq_p + 2 == scan {
                        tokens.hash[eq_p + 1]
                    } else {
                        0
                    };
                    impls.push((mhash, rhs_h));
                }
            }
        }
        p = scan;
    }
    (methods, impls, assoc_eqs)
}

/// Phase 3B Wave 0.5: Build the global `ClassSlab` (classes, instances, fundeps,
/// associated types/type families, `Represent` coercions) + verify coherence in parallel!
pub fn build_and_check_classes(
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
) -> ClassSlab {
    let t0 = Instant::now();
    let num_mods = ast.mod_decl_ranges.len();

    struct ModClassChunk {
        specialized: Vec<(u64, u64)>,
        classes: Vec<(ClassInfo, Vec<u64>, Vec<FundepInfo>, [u64; 16])>,
        instances: Vec<(InstanceInfo, Vec<(u64, u64)>, Vec<InstanceCtx>, u32, Vec<(usize, usize, u32)>)>,
        tf_eqs: Vec<TypeFamilyEq>,
        coercions: Vec<(u64, u64, u8)>,
    }

    let per_mod: Vec<ModClassChunk> = (0..num_mods)
        .into_par_iter()
        .map(|m_idx| {
            let (d0, d1) = ast.mod_decl_ranges[m_idx];
            let mut classes = Vec::new();
            let mut instances = Vec::new();
            let mut tf_eqs = Vec::new();
            let mut coercions = Vec::new();
            let scope = &hdr.scopes[m_idx];
            let mut pending_unboxed = false;
            let mut specialized = Vec::new();

            for d_idx in d0..d1 {
                let m = ast.decl_metas[d_idx as usize];
                let d_span = tokens.decls[m.decl_idx as usize];
                let s = d_span.tok_start as usize;
                let e = (d_span.tok_start + d_span.tok_len) as usize;
                if s >= e || e > tokens.kind.len() {
                    continue;
                }

                match m.decl_tag {
                    AST_DECL_ATTR => {
                        // Detect `#[repr(unboxed)]` attached to next `data` decl!
                        let mut saw_repr = false;
                        for p in s..e {
                            if tokens.hash[p] == H_REPR {
                                saw_repr = true;
                            } else if saw_repr && tokens.hash[p] == H_UNBOXED {
                                pending_unboxed = true;
                                break;
                            }
                        }
                    }
                    AST_DECL_DATA => {
                        if pending_unboxed {
                            pending_unboxed = false;
                            // Single-constructor single-field `#[repr(unboxed)]` newtype -> zero-cost Represent!
                            let root = m.root_node as usize;
                            if root < ast.tag.len() && ast.data_b[root] == 1 {
                                let ctor_node = ast.extra[ast.data_a[root] as usize] as usize;
                                if ctor_node < ast.tag.len() && ast.data_b[ctor_node] >= 1 {
                                    // Extract inner type token hash
                                    let field_ty_node = ast.extra[ast.data_a[ctor_node] as usize] as usize;
                                    if field_ty_node < ast.tag.len() {
                                        let ftok = ast.tok[field_ty_node] as usize;
                                        if ftok < tokens.hash.len() {
                                            // If GADT `Ctor: U64 -> MyId`, take domain of first arrow!
                                            let inner_h = if ast.tag[field_ty_node] == AST_TY_ARROW {
                                                let dom = ast.data_a[field_ty_node] as usize;
                                                if dom < ast.tok.len() && (ast.tok[dom] as usize) < tokens.hash.len() {
                                                    tokens.hash[ast.tok[dom] as usize]
                                                } else {
                                                    tokens.hash[ftok]
                                                }
                                            } else {
                                                tokens.hash[ftok]
                                            };
                                            if m.name_hash != 0 && inner_h != 0 && m.name_hash != inner_h {
                                                coercions.push((m.name_hash, inner_h, 1));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    AST_DECL_SIGNATURE => {
                        pending_unboxed = false;
                        let hend = decl_header_end(tokens, s, e);
                        // Header: `signature ClassName a b | a -> b`
                        let mut p = s + 1;
                        let mut cname = 0u64;
                        if p < hend && (tokens.kind[p] == TOK_CON || tokens.kind[p] == TOK_VAR) {
                            cname = tokens.hash[p];
                            p += 1;
                        }
                        let mut param_hashes = [0u64; 16];
                        let mut arity = 0usize;
                        let mut fundeps = Vec::new();
                        let mut in_fundep = false;
                        let mut det_mask = 0u32;
                        let mut dep_mask = 0u32;
                        let mut on_rhs = false;
                        while p < hend {
                            let h = tokens.hash[p];
                            if h == H_PIPE {
                                in_fundep = true;
                                det_mask = 0;
                                dep_mask = 0;
                                on_rhs = false;
                                p += 1;
                                continue;
                            }
                            if in_fundep {
                                if h == H_ARROW {
                                    on_rhs = true;
                                } else if h == H_COMMA {
                                    if det_mask != 0 && dep_mask != 0 {
                                        fundeps.push(FundepInfo { class_id: 0, det_mask, dep_mask });
                                    }
                                    det_mask = 0;
                                    dep_mask = 0;
                                    on_rhs = false;
                                } else if tokens.kind[p] == TOK_VAR {
                                    if let Some(pos_idx) = param_hashes[..arity].iter().position(|&ph| ph == h) {
                                        if on_rhs {
                                            dep_mask |= 1u32 << pos_idx;
                                        } else {
                                            det_mask |= 1u32 << pos_idx;
                                        }
                                    }
                                }
                                p += 1;
                                continue;
                            }
                            if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 {
                                // `(a: Kind)` parameter
                                if p + 1 < hend && tokens.kind[p + 1] == TOK_VAR && arity < 16 {
                                    param_hashes[arity] = tokens.hash[p + 1];
                                    arity += 1;
                                }
                                let mut d = 0i32;
                                while p < hend {
                                    if (tokens.flags[p] & FLAG_OPEN_DELIM) != 0 { d += 1; }
                                    else if (tokens.flags[p] & FLAG_CLOSE_DELIM) != 0 { d -= 1; if d == 0 { p += 1; break; } }
                                    p += 1;
                                }
                                continue;
                            }
                            if tokens.kind[p] == TOK_VAR && arity < 16 {
                                param_hashes[arity] = h;
                                arity += 1;
                            }
                            p += 1;
                        }
                        if in_fundep && det_mask != 0 && dep_mask != 0 {
                            fundeps.push(FundepInfo { class_id: 0, det_mask, dep_mask });
                        }
                        let body_start = if hend < e && tokens.hash[hend] == H_WHERE { hend + 1 } else { hend };
                        let (methods, _, _) = scan_block_methods(tokens, body_start, e, false);
                        if cname != 0 {
                            classes.push((
                                ClassInfo {
                                    class_id: 0,
                                    name_hash: cname,
                                    mod_id: m_idx as u32,
                                    arity: arity as u16,
                                    method_start: 0,
                                    method_len: methods.len() as u16,
                                    fundep_start: 0,
                                    fundep_len: fundeps.len() as u16,
                                    assoc_start: 0,
                                    assoc_len: 0,
                                },
                                methods,
                                fundeps,
                                param_hashes,
                            ));
                        }
                    }
                    AST_DECL_INSTANCE => {
                        pending_unboxed = false;
                        let hend = decl_header_end(tokens, s, e);
                        // Header formats:
                        //   `instance Name params: (ctx) => Class Arg0 Arg1`
                        //   `instance Class Arg0`
                        let mut p = s + 1;
                        let mut inst_name = 0u64;
                        // Scan for top-level `:` (instance name separator) or `=>` (context separator)
                        let mut colon_pos = None;
                        let mut darrow_pos = None;
                        let mut depth = 0i32;
                        for q in p..hend {
                            let fl = tokens.flags[q];
                            if (fl & FLAG_OPEN_DELIM) != 0 { depth += 1; }
                            else if (fl & FLAG_CLOSE_DELIM) != 0 && depth > 0 { depth -= 1; }
                            else if depth == 0 {
                                if colon_pos.is_none() && tokens.kind[q] == TOK_COLON {
                                    colon_pos = Some(q);
                                }
                                if tokens.hash[q] == H_DARROW {
                                    darrow_pos = Some(q);
                                }
                            }
                        }
                        if let Some(cp) = colon_pos {
                            if p < cp {
                                inst_name = tokens.hash[p];
                            }
                            p = cp + 1;
                        }
                        let ctx_span = darrow_pos.map(|dp| (p, dp));
                        if let Some(dp) = darrow_pos {
                            p = dp + 1;
                        }
                        let mut class_hash = 0u64;
                        if p < hend && (tokens.kind[p] == TOK_CON || tokens.kind[p] == TOK_VAR) {
                            (class_hash, p) = scope.reference(tokens, p, hend);
                        }
                        let mut head_hashes = [0u64; 4];
                        let mut head_var_names = [0u64; 4];
                        let mut parameters = &tokens.hash[0..0];
                        let mut projections = Vec::new();
                        let mut head_arity = 0u8;
                        let mut var_mask = 0u8;
                        let mut malformed = false;
                        while p < hend && (head_arity as usize) < 4 {
                            let (ah, is_v, np) = parse_head_arg(scope, tokens, p, hend);
                            if tokens.hash[p] == fnv1a(b"(") && p + 1 < np && tokens.kind[p + 1] == TOK_CON {
                                let (head, next) = scope.reference(tokens, p + 1, np);
                                if next + 1 < np && ah != generic_head(head, np - 1 - next) {
                                    specialized.push((class_hash, head));
                                } else if head_arity == 0 && next + 1 < np {
                                    parameters = &tokens.hash[next..np - 1];
                                }
                            }
                            if np == p || ah == 0 {
                                malformed = true;
                                break;
                            }
                            if is_v {
                                var_mask |= 1u8 << head_arity;
                                head_var_names[head_arity as usize] = ah;
                                head_hashes[head_arity as usize] = 0;
                            } else {
                                head_hashes[head_arity as usize] = ah;
                            }
                            head_arity += 1;
                            p = np;
                        }
                        // Parse premise constraints `(D0 a, D0 a) =>` or `(again: LoopCls a) =>` into flat `InstanceCtx`
                        let mut parsed_ctxs: Vec<InstanceCtx> = Vec::new();
                        if let Some((mut cs, mut ce)) = ctx_span {
                            // Strip outer `(...)` if present
                            if cs < ce && (tokens.flags[cs] & FLAG_OPEN_DELIM) != 0 && (tokens.flags[ce - 1] & FLAG_CLOSE_DELIM) != 0 {
                                cs += 1;
                                ce -= 1;
                            }
                            let mut seg = cs;
                            while seg < ce {
                                // Find next top-level comma
                                let mut seg_end = seg;
                                let mut d = 0i32;
                                while seg_end < ce {
                                    let fl = tokens.flags[seg_end];
                                    if (fl & FLAG_OPEN_DELIM) != 0 { d += 1; }
                                    else if (fl & FLAG_CLOSE_DELIM) != 0 && d > 0 { d -= 1; }
                                    else if d == 0 && tokens.hash[seg_end] == H_COMMA { break; }
                                    seg_end += 1;
                                }
                                let mut q = seg;
                                // Optional named binder `again: LoopCls a`
                                if q + 1 < seg_end && tokens.kind[q + 1] == TOK_COLON {
                                    q += 2;
                                }
                                if q < seg_end && (tokens.kind[q] == TOK_CON || tokens.kind[q] == TOK_VAR) {
                                    let (c_hash, next) = scope.reference(tokens, q, seg_end);
                                    q = next;
                                    let mut c_args = [0u64; 4];
                                    let mut c_arity = 0u8;
                                    let mut c_vmask = 0u8;
                                    let mut c_vslot = [0xFFu8; 4];
                                    while q < seg_end && (c_arity as usize) < 4 {
                                        let (ah, is_v, nq) = parse_head_arg(scope, tokens, q, seg_end);
                                        if nq == q || ah == 0 { malformed = true; break; }
                                        if is_v {
                                            c_vmask |= 1u8 << c_arity;
                                            if let Some(slot) = head_var_names[..head_arity as usize].iter().position(|&hv| hv == ah) {
                                                c_vslot[c_arity as usize] = slot as u8;
                                            } else if head_arity == 1 {
                                                if let Some(field) = parameters.iter().position(|&name| name == ah) {
                                                    projections.push((parsed_ctxs.len(), c_arity as usize, field as u32));
                                                    // Filled from a closed application before CSR publication.
                                                    c_vmask &= !(1 << c_arity);
                                                }
                                            }
                                            c_args[c_arity as usize] = 0;
                                        } else {
                                            c_args[c_arity as usize] = ah;
                                        }
                                        c_arity += 1;
                                        q = nq;
                                    }
                                    if q != seg_end { malformed = true; }
                                    parsed_ctxs.push(InstanceCtx {
                                        class_id: u32::MAX,
                                        arg_arity: c_arity,
                                        var_mask: c_vmask,
                                        head_var_slot: c_vslot,
                                        _pad0: 0,
                                        class_hash: c_hash,
                                        arg_hashes: c_args,
                                    });
                                } else { malformed = true; }
                                seg = seg_end + 1;
                            }
                        }
                        // Do not dispatch on truncated heads, missing substitutions,
                        // or repeated variables that the flat mask cannot constrain.
                        let unsupported = malformed || p < hend || parsed_ctxs.len() > 255 ||
                            head_var_names.iter().enumerate().any(|(i, h)| *h != 0 && head_var_names[..i].contains(h)) ||
                            parsed_ctxs.iter().any(|ctx| (0..ctx.arg_arity as usize).any(|i| {
                                ctx.var_mask & (1 << i) != 0 && ctx.head_var_slot[i] == 0xff
                            }));
                        if unsupported { continue; }
                        let ctx_count = parsed_ctxs.len() as u8;
                        let is_rep = if class_hash == scope.key(H_REPRESENT) && head_arity == 2 && var_mask == 0 && ctx_count == 0 {
                            coercions.push((head_hashes[0], head_hashes[1], 0));
                            1
                        } else {
                            0
                        };
                        let body_start = if hend < e && tokens.hash[hend] == H_WHERE { hend + 1 } else { hend };
                        let (_, impls, mut assoc_eqs) = scan_block_methods(tokens, body_start, e, true);
                        for eq in &mut assoc_eqs {
                            eq.mod_id = m_idx as u32;
                        }
                        tf_eqs.extend(assoc_eqs);
                        if class_hash != 0 {
                            instances.push((
                                InstanceInfo {
                                    inst_id: 0,
                                    class_id: u32::MAX,
                                    class_hash,
                                    mod_id: m_idx as u32,
                                    name_hash: inst_name,
                                    head_hashes,
                                    head_arity,
                                    var_mask,
                                    ctx_count,
                                    is_represent: is_rep,
                                    impl_start: 0,
                                    impl_len: impls.len() as u16,
                                    _pad0: 0,
                                    ctx_start: 0,
                                },
                                impls,
                                parsed_ctxs,
                                d_idx,
                                projections,
                            ));
                        }
                    }
                    AST_DECL_TYPE_FAMILY | AST_DECL_TYPE_INSTANCE => {
                        pending_unboxed = false;
                        // Format: `type family Int8 = I8` or `type instance AccumType U8 = U32`
                        // Skip `type`, `family`/`instance`
                        let mut p = s + 1;
                        if p < e && (tokens.kind[p] == TOK_WORD || tokens.kind[p] == TOK_VAR) {
                            p += 1;
                        }
                        if let Some(eq) = (p..e).find(|&i| tokens.hash[i] == H_EQ_OP || tokens.hash[i] == H_WHERE) {
                            if tokens.hash[eq] == H_EQ_OP {
                                if let Some(rule) = family_equation(tokens, p, eq, e, m_idx as u32) {
                                    tf_eqs.push(rule);
                                }
                            }
                        }
                    }
                    _ => {
                        pending_unboxed = false;
                    }
                }
            }

            ModClassChunk {
                specialized,
                classes,
                instances,
                tf_eqs,
                coercions,
            }
        })
        .collect();

    // Deterministic merge into flat ClassSlab
    let mut classes = Vec::with_capacity(256);
    let mut methods = Vec::with_capacity(512);
    let mut fundeps = Vec::with_capacity(64);
    let mut instances = Vec::with_capacity(1024);
    let mut inst_impls = Vec::with_capacity(2048);
    let mut inst_ctxs: Vec<InstanceCtx> = Vec::with_capacity(1024);
    let mut patterns = Patterns::default();
    let mut type_family_eqs: Vec<TypeFamilyEq> = Vec::with_capacity(128);
    let mut represent_coercions = Vec::with_capacity(128);

    let mut signatures = signatures::Signatures::new(hdr.defs.len());
    let mut methods_by_def = vec![u32::MAX; hdr.defs.len()];
    let mut argument_slots = Vec::new();
    let mut private_bodies = HashMap::new();
    for def in &hdr.defs {
        if def.decl_tag == AST_DECL_INSTANCE {
            let hash = tokens.hash[def.name_tok as usize];
            private_bodies.entry((def.decl_idx, hash)).and_modify(|id| *id = None).or_insert(Some(def.def_id));
        } else if def.is_ctor != 0 {
            let parent = &ast.decl_metas[def.decl_idx as usize];
            let after_name = parent.name_tok as usize + 1;
            // Do not collapse distinct instantiations of a polymorphic constructor.
            if tokens.kind.get(after_name) != Some(&TOK_VAR)
                && tokens.flags.get(after_name).is_some_and(|f| f & FLAG_OPEN_DELIM == 0) {
                signatures.allocate(def.def_id, def.arity as usize, hdr.scopes[def.mod_id as usize].key(parent.name_hash));
            }
        }
    }
    let mut class_by_hash = FlatHashMap::with_expected(2 * per_mod.iter().map(|m| m.classes.len()).sum::<usize>());
    let mut method_by_hash = FlatHashMap::with_expected(1024);
    let mut tf_reduce_map = FlatHashMap::with_expected(per_mod.iter().map(|m| m.tf_eqs.len()).sum());
    let mut coherence_errors = Vec::new();

    for ch in &per_mod {
        for (mut cinfo, ms, fds, params) in &ch.classes {
            let cid = classes.len() as u32;
            cinfo.class_id = cid;
            cinfo.method_start = methods.len() as u32;
            cinfo.method_len = ms.len() as u16;
            cinfo.fundep_start = fundeps.len() as u32;
            cinfo.fundep_len = fds.len() as u16;
            class_by_hash.insert(cinfo.name_hash, cid);
            class_by_hash.insert(hdr.scopes[cinfo.mod_id as usize].key(cinfo.name_hash), cid);
            for (slot, &mh) in ms.iter().enumerate() {
                let mid = methods.len() as u32;
                let slot_start = argument_slots.len() as u32;
                let mut result_param = None;
                if let Some(id) = hdr.mod_tables[cinfo.mod_id as usize].get(mh) {
                    let def = &hdr.defs[id as usize];
                    let node = def.root_node as usize;
                    if def.decl_tag == AST_DECL_SIGNATURE && ast.tag.get(node) == Some(&AST_DECL_VAL_SIG)
                        && ast.decl_metas[def.decl_idx as usize].name_hash == cinfo.name_hash {
                        result_param = method_arguments(ast, tokens, ast.data_b[node] as usize, params, &mut argument_slots);
                        methods_by_def[id as usize] = mid;
                    }
                }
                methods.push(MethodInfo {
                    result_param, slot_start, slot_count: argument_slots.len() as u32 - slot_start,
                    class_id: cid,
                    name_hash: mh,
                    slot_idx: slot as u16,
                });
                method_by_hash.insert(mh, mid);
            }
            for fd in fds {
                fundeps.push(FundepInfo {
                    class_id: cid,
                    det_mask: fd.det_mask,
                    dep_mask: fd.dep_mask,
                });
            }
            classes.push(cinfo);
        }
    }

    let mut projected = HashMap::new();
    for ch in &per_mod {
        for (mut inst, impls, ctxs, decl, projections) in &ch.instances {
            let iid = instances.len() as u32;
            inst.inst_id = iid;
            if !projections.is_empty() { projected.insert(iid, projections.clone()); }
            inst.class_id = class_by_hash.get(inst.class_hash).unwrap_or(u32::MAX);
            inst.impl_start = inst_impls.len() as u32;
            inst.impl_len = impls.len() as u16;
            inst.ctx_start = inst_ctxs.len() as u32;
            inst.ctx_count = ctxs.len().min(255) as u8;
            for ctx in ctxs {
                let mut resolved_ctx = *ctx;
                resolved_ctx.class_id = class_by_hash.get(ctx.class_hash).unwrap_or(u32::MAX);
                inst_ctxs.push(resolved_ctx);
            }
            for &(mh, rh) in impls {
                let body_def = private_bodies.get(&(*decl, mh)).copied().flatten();
                // A method's formal arguments acquire concrete types from the
                // selected instance head. This also exposes calls to prerequisites
                // inside the private equation, before we collect the batch.
                if let (Some(id), Some(class)) = (body_def, classes.get(inst.class_id as usize)) {
                    let start = class.method_start as usize;
                    let group = &methods[start..start + class.method_len as usize];
                    if let Some(method) = group.iter().find(|m| m.name_hash == mh) {
                        let count = hdr.defs[id as usize].arity as usize;
                        signatures.allocate(id, count, 0);
                        for &MethodArgument { slot, parameter: i, applied } in method.slots(&argument_slots) {
                            if applied != 0 { continue; }
                            if !projections.is_empty() && slot < count {
                                signatures.applied_receivers.entry(id).or_default().push(slot);
                            }
                            if inst.var_mask & (1 << i) == 0 {
                                if let Some(param) = signatures.parameters_mut(id).get_mut(slot) {
                                    *param = inst.head_hashes[i];
                                }
                            }
                        }
                    }
                }
                inst_impls.push(InstanceMethodImpl {
                    inst_id: iid,
                    method_hash: mh,
                    rhs_def_hash: rh,
                    body_def,
                });
            }
            instances.push(inst);
        }
        for eq in &ch.tf_eqs {
            if eq.lhs_vars != 0 {
                patterns.by_head.entry(eq.fam_hash).or_default().push(*eq);
                continue;
            }
            let key = tf_key(eq.fam_hash, &eq.lhs_hashes[..eq.lhs_arity as usize]);
            if let Some(prev_idx) = tf_reduce_map.get(key) {
                let prev = type_family_eqs[prev_idx as usize];
                if prev.rhs_hash != eq.rhs_hash || prev.rhs_args != eq.rhs_args || prev.rhs_arity != eq.rhs_arity {
                    coherence_errors.push(CoherenceError {
                        kind: CoherenceErrorKind::TypeFamilyConflict,
                        class_or_fam_hash: eq.fam_hash,
                        mod_a: prev.mod_id,
                        mod_b: eq.mod_id,
                    });
                }
            } else {
                let idx = type_family_eqs.len() as u32;
                type_family_eqs.push(*eq);
                tf_reduce_map.insert(key, idx);
            }
        }
        for &(src_h, dst_h, is_newtype) in &ch.coercions {
            let cid = represent_coercions.len() as u32 + 1;
            represent_coercions.push(RepresentCoercion {
                coercion_id: cid,
                src_hash: src_h,
                dst_hash: dst_h,
                is_unboxed_newtype: is_newtype,
            });
        }
    }

    let representations = RepresentationGraph::build(&represent_coercions);
    let family_answers = normalize_equations(&type_family_eqs, &tf_reduce_map);

    // ── Coherence: Instance Overlap & Functional Dependency Consistency ─────
    // Group instances by class_id for O(sum(k_c^2)) fast verification (k_c avg ~4, max ~60!)
    let mut by_class: Vec<Vec<usize>> = vec![Vec::new(); classes.len()];
    for (idx, inst) in instances.iter().enumerate() {
        if (inst.class_id as usize) < by_class.len() && !projected.contains_key(&inst.inst_id) {
            by_class[inst.class_id as usize].push(idx);
        }
    }
    for (cid, group) in by_class.iter().enumerate() {
        if group.len() < 2 {
            continue;
        }
        let cinfo = classes[cid];
        let fds = &fundeps[cinfo.fundep_start as usize..(cinfo.fundep_start as usize + cinfo.fundep_len as usize)];
        for i in 0..group.len() {
            let ia = instances[group[i]];
            for j in (i + 1)..group.len() {
                let ib = instances[group[j]];
                if ia.head_arity != ib.head_arity || ia.head_arity == 0 {
                    continue;
                }
                let n = (ia.head_arity as usize).min(4);
                // 1. Exact duplicate or overlapping concrete heads for same class!
                let mut all_unify = true;
                let mut same_concrete = true;
                for k in 0..n {
                    let va = (ia.var_mask & (1 << k)) != 0;
                    let vb = (ib.var_mask & (1 << k)) != 0;
                    if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                        all_unify = false;
                        same_concrete = false;
                        break;
                    }
                    if va != vb {
                        same_concrete = false;
                    }
                }
                if all_unify && (same_concrete || (ia.mod_id == ib.mod_id && ia.name_hash == ib.name_hash)) {
                    // Distinguish distinct named instances in different modules with polymorphic heads
                    // unless both heads are concrete and identical (true overlap)!
                    if ia.var_mask == 0 && ib.var_mask == 0 {
                        coherence_errors.push(CoherenceError {
                            kind: CoherenceErrorKind::OverlappingInstance,
                            class_or_fam_hash: cinfo.name_hash,
                            mod_a: ia.mod_id,
                            mod_b: ib.mod_id,
                        });
                    }
                }

                // 2. Functional dependency check: matching `det_mask` MUST imply matching `dep_mask`!
                for fd in fds {
                    let mut det_matches = true;
                    for k in 0..n {
                        if (fd.det_mask & (1u32 << k)) != 0 {
                            let va = (ia.var_mask & (1 << k)) != 0;
                            let vb = (ib.var_mask & (1 << k)) != 0;
                            if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                                det_matches = false;
                                break;
                            }
                        }
                    }
                    if det_matches {
                        for k in 0..n {
                            if (fd.dep_mask & (1u32 << k)) != 0 {
                                let va = (ia.var_mask & (1 << k)) != 0;
                                let vb = (ib.var_mask & (1 << k)) != 0;
                                if !va && !vb && ia.head_hashes[k] != ib.head_hashes[k] {
                                    coherence_errors.push(CoherenceError {
                                        kind: CoherenceErrorKind::FundepConflict,
                                        class_or_fam_hash: cinfo.name_hash,
                                        mod_a: ia.mod_id,
                                        mod_b: ib.mod_id,
                                    });
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Build CSR SoA instance table grouped contiguously by `class_id` for O(k_c) SIMD/GPU matching.
    let mut class_inst_offsets = vec![0u32; classes.len() + 1];
    for (cid, group) in by_class.iter().enumerate() {
        class_inst_offsets[cid + 1] = class_inst_offsets[cid] + group.len() as u32;
    }
    let mut csr_instances = Vec::with_capacity(instances.len());
    for group in &by_class {
        for &idx in group {
            csr_instances.push(instances[idx]);
        }
    }

    let specialized_heads = per_mod.iter().flat_map(|ch| &ch.specialized)
        .filter_map(|&(class, head)| Some((class_by_hash.get(class)?, head))).collect();
    let mut slab = ClassSlab {
        specialized_heads,
        signatures,
        callback_params: HashMap::new(),
        callback_results: HashMap::new(),
        methods_by_def,
        argument_slots,
        applications: HashMap::new(),
        record_decls: HashMap::new(),
        field_types: HashMap::new(),
        projected_premises: projected,
        composite_types: HashMap::new(),
        field_results: HashMap::new(),
        constructor_fields: hdr.constructor_fields.iter().map(|(&decl, fields)| {
            let parent = &ast.decl_metas[decl as usize];
            (hdr.scopes[parent.mod_id as usize].key(parent.name_hash), fields.clone())
        }).collect(),
        list_types: Vec::with_capacity(hdr.scopes.len()),
        classes,
        methods,
        fundeps,
        instances,
        class_inst_offsets,
        csr_instances,
        inst_ctxs,
        inst_impls,
        type_family_eqs,
        represent_coercions,
        class_by_hash,
        method_by_hash,
        tf_reduce_map,
        family_answers,
        patterns,
        representations,
        coherence_errors,
        dicts_elaborated: 0,
        static_devirt_calls: 0,
        coercions_eliminated: 0,
        tf_reductions: 0,
        build_ms: 0.0,
        elaborate_ms: 0.0,
    };
    for scope in &hdr.scopes {
        let list = scope.resolve(fnv1a(b"List")).map(|id| {
            let head = id.class_key();
            let key = generic_head(head, 1);
            slab.applications.insert(key, (head, 1));
            key
        });
        slab.list_types.push(list);
    }
    let mut records = signatures::Facts::default();
    for def in &hdr.defs {
        if def.decl_tag != AST_DATA_CTOR { continue; }
        let Some(fields) = hdr.variant_fields.get(&def.def_id) else { continue };
        let scope = &hdr.scopes[def.mod_id as usize];
        for &field in fields {
            let projections::Field::Named(projections::TypeName::Composite(node)) = field else { continue };
            if let Some(ty) = slab.signature_type(scope, ast, tokens, node as usize, &mut records) {
                slab.composite_types.insert(node, ty);
            }
        }
    }
    for (&key, fields) in &slab.constructor_fields {
        for (slot, &field) in fields.iter().enumerate() {
            if let projections::Field::Named(id) = field {
                if let Some(ty) = slab.projected_type(id) {
                    slab.field_types.insert((key, slot as u32), ty);
                }
            }
        }
    }
    for (decl, record) in ast.decl_metas.iter().enumerate().filter(|(_, d)| d.decl_tag == AST_DECL_RECORD) {
        slab.record_decls.insert(GlobalId { module: record.mod_id, member: record.name_hash }.class_key(), decl as u32);
        let scope = &hdr.scopes[record.mod_id as usize];
        let key = scope.key(record.name_hash);
        let root = record.root_node as usize;
        let start = ast.data_a[root] as usize;
        for slot in 0..ast.data_b[root] {
            let field = ast.extra[start + slot as usize] as usize;
            if ast.tag.get(field) != Some(&AST_FIELD_DECL) { continue; }
            let mut result = ast.value_type(ast.data_b[field] as usize);
            let mut arity = 0;
            while ast.tag.get(result) == Some(&AST_TY_ARROW) {
                result = ast.value_type(ast.data_b[result] as usize);
                arity += 1;
            }
            if let Some(ty) = slab.signature_type(scope, ast, tokens, result, &mut records) {
                if arity == 0 {
                    slab.field_types.insert((key, slot), ty);
                } else {
                    slab.field_results.insert((key, slot, arity), ty);
                }
            }
        }
    }
    // A constructor supplies its outer type even when some arguments
    // are open. Direct payloads also bind result parameters at each
    // call site through the same sources used by generic functions.
    for def in &hdr.defs {
        if def.decl_tag != AST_DATA_CTOR { continue; }
        let ctor = def.root_node as usize;
        if ast.data_b[ctor] != 1 { continue; }
        let mut ty = ast.extra[ast.data_a[ctor] as usize] as usize;
        while ast.tag.get(ty) == Some(&AST_TY_ARROW) { ty = ast.data_b[ty] as usize; }
        if ast.tag.get(ty) != Some(&AST_TY_APP) { continue; }
        if let Some(key) = slab.signature_type(&hdr.scopes[def.mod_id as usize], ast, tokens, ty, &mut records) {
            slab.signatures.allocate(def.def_id, def.arity as usize, key);
            if let Some(fields) = hdr.variant_fields.get(&def.def_id) {
                for (slot, field) in fields.iter().enumerate() {
                    let &projections::Field::Parameter(i) = field else { continue };
                    let Ok(param) = u16::try_from(i + 1) else { continue };
                    slab.signatures.outputs.entry((def.def_id, param)).or_default()
                        .push(signatures::Source { slot, path: Box::default() });
                }
            }
        }
    }
    slab.signatures.arguments.extend(records.arguments);
    slab.applications.extend(records.applications);
    slab.field_types.extend(records.fields);
    signatures::collect(&mut slab, hdr, ast, tokens);
    slab.build_ms = t0.elapsed().as_secs_f64() * 1000.0;
    slab
}

fn method_arguments(ast: &AstSlab, tokens: &CpuTokenSlab, mut node: usize, params: &[u64],
                    slots: &mut Vec<MethodArgument>) -> Option<(usize, usize, usize)> {
    node = ast.value_type(node);
    let mut slot = 0;
    while ast.tag.get(node) == Some(&AST_TY_ARROW) {
        let mut arg = ast.data_a[node] as usize;
        let mut applied = 0;
        while ast.tag.get(arg) == Some(&AST_TY_APP) {
            arg = ast.data_a[arg] as usize;
            applied += 1;
        }
        if ast.tag.get(arg) == Some(&AST_TY_VAR) {
            let hash = tokens.hash[ast.tok[arg] as usize];
            if let Some(parameter) = params.iter().take(4).position(|&p| p == hash && p != 0) {
                slots.push(MethodArgument { slot, parameter, applied });
            }
        }
        slot += 1;
        node = ast.data_b[node] as usize;
    }
    let mut applied = 0;
    while ast.tag.get(node) == Some(&AST_TY_APP) {
        applied += 1;
        node = ast.data_a[node] as usize;
    }
    if ast.tag.get(node) != Some(&AST_TY_VAR) { return None; }
    let hash = tokens.hash[ast.tok[node] as usize];
    params.iter().take(4).position(|&p| p == hash && p != 0).map(|param| (slot, param, applied))
}

// A method without a receiver can take its constructor from a known
// return type only in a tail position, never from an unrelated call.
fn returns_node(core: &CoreSlab, mut node: usize, target: usize) -> bool {
    while node > target {
        match core.tag[node] {
            CORE_LET | CORE_ALT | CORE_GUARDED_ALT => node = core.data_b[node] as usize,
            CORE_CASE | CORE_IF => {
                let start = core.data_a[node] as usize;
                return core.extra[start + 1..start + core.data_b[node] as usize].iter()
                    .any(|&child| returns_node(core, child as usize, target));
            }
            _ => return false,
        }
    }
    node == target
}

struct Site {
    end: usize,
    node: usize,
    method: MethodInfo,
    query: Option<DictGoalQuery>,
}

// Keep nominal identity through local aliases and saturated calls. The
// runtime representation alone cannot tell Int, Nat and U8 apart.
struct CallIndex {
    start: usize,
    reachable: Vec<bool>,
    function: u32,
    module: usize,
    parents: HashMap<usize, Option<usize>>,
    branches: HashMap<(usize, Vec<(u32, u16, usize)>), Option<u64>>,
    visiting: std::collections::HashSet<usize>,
    results: HashMap<usize, Option<u64>>,
    projected: HashMap<(usize, u16), Option<u64>>,
    locals: HashMap<usize, Option<usize>>,
}

impl CallIndex {
    fn owns(&self, n: usize) -> bool {
        self.reachable.is_empty() || self.reachable[n - self.start]
    }

    // A lifted body is physically embedded in its parent. Only follow
    // the closure's capture operands, never the child's own local slots.
    fn reachable(core: &CoreSlab, f: &CoreFnMeta) -> Vec<bool> {
        let start = f.node_start as usize;
        let end = start + f.node_count as usize;
        if !core.tag[start..end].contains(&CORE_CLOSURE) { return Vec::new(); }
        let mut live = vec![false; end - start];
        live[f.root_core as usize - start] = true;
        // Core children are emitted before their parents.
        for n in (start..end).rev() {
            if !live[n - start] { continue; }
            let mut visit = |child: u32| {
                let i = child as usize;
                if i >= start && i < n { live[i - start] = true; }
            };
            let (a, b) = (core.data_a[n], core.data_b[n]);
            match CORE_LAYOUT[core.tag[n] as usize] {
                CLAY_A => visit(a),
                CLAY_B => visit(b),
                CLAY_AB => { visit(a); visit(b); }
                CLAY_EXTRA if b > 0 => core.extra[a as usize..][..b as usize].iter().copied().for_each(visit),
                CLAY_CLOSURE if core.aux[n] > 0 => core.extra[b as usize..][..core.aux[n] as usize].iter().copied().for_each(visit),
                _ => {}
            }
        }
        live
    }

    fn new(core: &CoreSlab, f: &CoreFnMeta) -> Self {
        let start = f.node_start as usize;
        let end = start + f.node_count as usize;
        let mut parents = HashMap::new();
        let mut locals = HashMap::new();
        let reachable = Self::reachable(core, f);
        for n in start..end {
            if !reachable.is_empty() && !reachable[n - start] { continue; }
            let child = core.data_a[n] as usize;
            if child < start || child >= n { continue; }
            match core.tag[n] {
                CORE_APP => { parents.entry(child).and_modify(|v| *v = None).or_insert(Some(n)); }
                CORE_LET => {
                    // The guard and body can bind the same projection twice.
                    locals.entry(core.aux[n] as usize).and_modify(|v| {
                        if *v != Some(child) { *v = None; }
                    }).or_insert(Some(child));
                }
                _ => {}
            }
        }
        Self { start, reachable, function: f.def_id, module: f.mod_id as usize, parents, locals, visiting: Default::default(), branches: HashMap::new(), results: HashMap::new(), projected: HashMap::new() }
    }
}

impl ClassSlab {
    fn method(&self, def: u32) -> Option<&MethodInfo> {
        self.methods.get(*self.methods_by_def.get(def as usize)? as usize)
    }

    // Instantiate premises such as Eq a in Eq (List a) using the same
    // resolved application arguments as signature inference. Only publish
    // closed rows to the shared SIMD/Metal solver. Preserve explicit
    // instances and let the solver check every substituted premise.
    fn close_instance_premises(&mut self, keys: impl Iterator<Item = u64>) {
        if self.projected_premises.is_empty() { return; }
        // Only expand shapes reached from a call, including nested
        // prerequisites. Most declared types never need an instance.
        let mut pending: Vec<_> = keys.collect();
        if pending.is_empty() { return; }
        let mut seen = std::collections::HashSet::new();
        let mut shapes: HashMap<u64, Vec<u64>> = HashMap::new();
        while let Some(key) = pending.pop() {
            if !seen.insert(key) { continue; }
            let Some(&(head, count)) = self.applications.get(&key) else { continue };
            let generic = generic_head(head, count);
            if key == generic { continue; }
            shapes.entry(generic).or_default().push(key);
            for slot in 0..count {
                if let Some(&ty) = self.signatures.arguments.get(&(key, slot as u32)) {
                    pending.push(ty);
                }
            }
        }
        let mut added = Vec::new();
        for inst in &self.instances {
            let Some(fields) = self.projected_premises.get(&inst.inst_id) else { continue };
            let Some(keys) = shapes.get(&inst.head_hashes[0]) else { continue };
            let cid = inst.class_id as usize;
            if cid >= self.classes.len() { continue; }
            let group = &self.csr_instances[self.class_inst_offsets[cid] as usize..self.class_inst_offsets[cid+1] as usize];
            'shape: for &key in keys {
                if group.iter().any(|other| other.head_hashes[0] == key) { continue; }
                let mut row = *inst;
                row.head_hashes[0] = key;
                let first = inst.ctx_start as usize;
                let base = self.inst_ctxs.len();
                self.inst_ctxs.extend_from_within(first..first + inst.ctx_count as usize);
                row.ctx_start = base as u32;
                for &(premise, argument, field) in fields {
                    let Some(&ty) = self.signatures.arguments.get(&(key, field)) else {
                        self.inst_ctxs.truncate(base);
                        continue 'shape;
                    };
                    self.inst_ctxs[base + premise].arg_hashes[argument] = ty;
                }
                added.push(row);
            }
        }
        if added.is_empty() { return; }
        self.csr_instances.extend(added);
        self.csr_instances.sort_by_key(|row| row.class_id);
        let mut start = 0;
        for (cid, end) in self.class_inst_offsets.iter_mut().skip(1).enumerate() {
            while start < self.csr_instances.len() && self.csr_instances[start].class_id as usize == cid {
                start += 1;
            }
            *end = start as u32;
        }
    }

    fn signature_type(&self, scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab,
                      mut node: usize, facts: &mut signatures::Facts) -> Option<u64> {
        node = ast.value_type(node);
        if ast.tag.get(node) == Some(&AST_TY_TUPLE) {
            // A structural product has no defining module. Its fields do,
            // so compose their resolved keys in declaration order.
            let start = ast.data_a[node] as usize;
            let count = ast.data_b[node] as usize;
            let mut key = mix2(fnv1a(b"tuple-type"), count as u64);
            let mut fields = Vec::with_capacity(count);
            for &field in &ast.extra[start..][..count] {
                let ty = self.signature_type(scope, ast, tokens, field as usize, facts)?;
                key = shape_step(key, ty);
                fields.push(ty);
            }
            for (slot, ty) in fields.into_iter().enumerate() {
                facts.fields.insert((key, slot as u32), ty);
            }
            return Some(key);
        }
        if ast.tag.get(node) == Some(&AST_TY_QUAL) {
            return projections::named_type(scope, ast, tokens, node).map(GlobalId::class_key);
        }
        if let Some(name) = self.nominal_type(ast, tokens, node) {
            return Some(scope.key(name));
        }
        let mut args = Vec::new();
        while ast.tag.get(node) == Some(&AST_TY_APP) {
            args.push(ast.data_b[node] as usize);
            node = ast.data_a[node] as usize;
        }
        if args.is_empty() || ast.tag.get(node) != Some(&AST_TY_CON) { return None; }
        let name = tokens.hash[ast.tok[node] as usize];
        if self.tf_reduce_map.get(name).is_some() { return None; }
        let head = scope.key(name);
        let seed = shape_step(14695981039346656037, head);
        let Some(shape) = args.iter().rev().try_fold(seed, |shape, &arg| {
            closed_argument_shape(scope, ast, tokens, arg, shape, 2)
        }) else {
            // A nested open argument, e.g. List (Nat, a), still proves
            // the outer constructor. Never publish partial field evidence
            // under this shared key or select an element-specific instance.
            let key = generic_head(head, args.len());
            facts.applications.insert(key, (head, args.len()));
            return Some(key);
        };
        let exact = mix2(head, shape);
        if facts.applications.insert(exact, (head, args.len())).is_none() {
            for (slot, &arg) in args.iter().rev().enumerate() {
                if let Some(key) = self.signature_type(scope, ast, tokens, arg, facts) {
                    facts.arguments.insert((exact, slot as u32), key);
                }
            }
            if let Some(fields) = self.constructor_fields.get(&head) {
                for (slot, &field) in fields.iter().enumerate() {
                    let ty = match field {
                        projections::Field::Parameter(i) => {
                            let Some(&key) = facts.arguments.get(&(exact, i as u32)) else { continue };
                            key
                        }
                        projections::Field::Recursive => exact,
                        projections::Field::Named(id) => match self.projected_type(id) { Some(ty) => ty, None => continue },
                        projections::Field::Unknown => continue,
                    };
                    facts.fields.insert((exact, slot as u32), ty);
                }
            }
        }
        Some(exact)
    }

    // A polymorphic result retains its outer constructor. A second
    // occurrence can refine it, never override an incompatible closed type.
    fn common_type(&self, left: u64, right: u64) -> Option<u64> {
        if left == 0 || left == right { return Some(right); }
        let &(head, arity) = self.applications.get(&left)?;
        if self.applications.get(&right) != Some(&(head, arity)) { return None; }
        let generic = generic_head(head, arity);
        if right == generic { Some(left) } else if left == generic { Some(right) } else { None }
    }

    // An unannotated integer literal defaults to Int only after the other
    // occurrences of its binder have supplied their types.
    fn default_integer(core: &CoreSlab, node: usize) -> bool {
        core.tag[node] == CORE_LIT_INT && core.rep[node] != crate::type_slab::CT_BOOL
            && core.nominals.binary_search_by_key(&(node as u32), |&(n, _)| n).is_err()
    }

    fn binder_type(&self, core: &CoreSlab, params: &[u64], index: &mut CallIndex,
                   args: &[usize], sources: &[signatures::Source], mut literal: bool) -> Option<u64> {
        let mut common = 0;
        for source in sources {
            let &arg = args.get(source.slot)?;
            if source.path.is_empty() && Self::default_integer(core, arg) {
                literal = true;
            } else if let Some(ty) = self.source_type(core, params, index, arg, source) {
                common = self.common_type(common, ty)?;
            }
        }
        if common != 0 { Some(common) } else { literal.then(|| fnv1a(b"Int")) }
    }

    fn source_type(&self, core: &CoreSlab, params: &[u64], index: &mut CallIndex, arg: usize,
                   source: &signatures::Source) -> Option<u64> {
        let mut ty = self.argument_hash(core, params, index, arg)?;
        for step in &source.path {
            ty = match *step {
                signatures::Projection::Argument(head, field) => {
                    if self.applications.get(&ty)?.0 != head { return None; }
                    *self.signatures.arguments.get(&(ty, field))?
                }
                signatures::Projection::FromEnd(offset) => {
                    let (_, count) = *self.applications.get(&ty)?;
                    let field = (count as u32).checked_sub(offset)?;
                    *self.signatures.arguments.get(&(ty, field))?
                }
                signatures::Projection::Tuple(field) => *self.field_types.get(&(ty, field))?,
            };
        }
        Some(ty)
    }

    fn argument_hash(&self, core: &CoreSlab, params: &[u64], index: &mut CallIndex, arg: usize) -> Option<u64> {
        self.projected_hash(core, params, index, arg, Vec::new())
    }

    fn projected_hash(&self, core: &CoreSlab, params: &[u64], index: &mut CallIndex,
                      mut arg: usize, mut projections: Vec<(u32, u16, usize)>) -> Option<u64> {
        let mut applied = 0;
        // Pattern extraction lets are emitted after their body. Following
        // their local references can move forward, unlike ordinary lets.
        let mut followed = 0;
        let mut ty = loop {
            if applied == 0 {
                if let Ok(i) = core.nominals.binary_search_by_key(&(arg as u32), |&(node, _)| node) {
                    break self.projected_type(core.nominals[i].1)?;
                }
            }
            let a = *core.data_a.get(arg)? as usize;
            break match *core.tag.get(arg)? {
                CORE_LOCAL if !self.callback_results.is_empty() && self.callback_results.contains_key(&(index.function, a)) => {
                    let &(arity, result) = self.callback_results.get(&(index.function, a))?;
                    if arity != applied { return None; }
                    result
                }
                CORE_LOCAL if a >= params.len() => {
                    let rhs = (*index.locals.get(&a)?)?;
                    followed += 1;
                    if followed > index.locals.len() { return None; }
                    arg = rhs;
                    continue;
                }
                CORE_LOCAL if applied == 0 => *params.get(a)?,
                CORE_PROJ if a < arg => {
                    // A callable field only supplies its result after the
                    // declared number of arguments. Keep that count with
                    // the projection while following the record expression.
                    projections.push((core.data_b[arg], core.aux[arg], applied));
                    applied = 0;
                    arg = a;
                    continue;
                }
                CORE_APP if a < arg => { applied += 1; arg = a; continue; }
                CORE_GLOBAL | CORE_CTOR => {
                    let id = if core.tag[arg] == CORE_CTOR { core.data_b[arg] } else { a as u32 };
                    if let Some(&(_, param, 0)) = projections.last() {
                        if param != 0 && self.signatures.parameters(id).len() == applied {
                            let original = self.signatures.origins.get(&id).copied().unwrap_or(id);
                            let key = (original, param);
                            if let Some(&ty) = self.signatures.result_args.get(&key) {
                                projections.pop();
                                break ty;
                            }
                            if let Some(sources) = self.signatures.outputs.get(&key) {
                                projections.pop();
                                if let Some(&known) = index.projected.get(&(arg, param)) { break known?; }
                                index.projected.insert((arg, param), None);
                                let args = index.arguments(core, arg);
                                let common = self.binder_type(core, params, index, &args, sources, false)?;
                                index.projected.insert((arg, param), Some(common));
                                break common;
                            }
                        }
                    }
                    if let Some(&method) = self.method(id) {
                        let (arity, _, 0) = method.result_param? else { return None };
                        if applied != arity { return None; }
                        if let Some(&known) = index.results.get(&arg) { break known?; }
                        // Specialization can ask for a method result before
                        // dictionary elaboration. Share the same inference,
                        // recording an in-progress visit for cyclic aliases.
                        let args = index.arguments(core, arg);
                        if args.len() != arity { return None; }
                        index.results.insert(arg, None);
                        self.infer_method_arguments(core, params, arg, method, &args, index)?;
                        break index.results.get(&arg).copied().flatten()?;
                    }
                    if let Some(known) = self.signatures.result(id, applied) { break known; }
                    if applied != self.signatures.parameters(id).len() { return None; }
                    let original = self.signatures.origins.get(&id).copied().unwrap_or(id);
                    let sources = self.signatures.outputs.get(&(original, 0))?;
                    if let Some(&known) = index.results.get(&arg) { break known?; }
                    index.results.insert(arg, None);
                    let args = index.arguments(core, arg);
                    let ty = self.binder_type(core, params, index, &args, sources, false)?;
                    index.results.insert(arg, Some(ty));
                    ty
                }
                _ if applied != 0 => return None,
                CORE_LET if (core.data_b[arg] as usize) < arg => { arg = core.data_b[arg] as usize; continue; }
                CORE_LIST => self.list_types[index.module]?,
                CORE_PRIMOP if core.aux[arg] == PRIM_CONS => self.list_types[index.module]?,
                CORE_TUPLE if !projections.is_empty() => {
                    let (slot, _, count) = projections.pop()?;
                    applied = count;
                    if slot >= core.data_b[arg] { return None; }
                    arg = *core.extra.get(a + slot as usize)? as usize;
                    continue;
                }
                CORE_IF | CORE_CASE => {
                    // A join can establish one field even if the remaining
                    // fields are unknown. Cache each projection separately.
                    let key = (arg, projections);
                    if let Some(&known) = index.branches.get(&key) { return known; }
                    if !index.visiting.insert(arg) { return None; }
                    let end = a + core.data_b[arg] as usize;
                    let result = core.extra.get(a + 1..end)?.iter().try_fold(0, |common, &child| {
                        let mut arm = child as usize;
                        if core.tag[arg] == CORE_CASE {
                            if !matches!(core.tag[arm], CORE_ALT | CORE_GUARDED_ALT) { return None; }
                            arm = core.data_b[arm] as usize;
                        }
                        let ty = self.projected_hash(core, params, index, arm, key.1.clone())?;
                        self.common_type(common, ty)
                    }).filter(|&ty| ty != 0);
                    index.visiting.remove(&arg);
                    index.branches.insert(key, result);
                    return result;
                }
                CORE_LIT_INT if core.rep[arg] == crate::type_slab::CT_BOOL => fnv1a(b"Bool"),
                CORE_LIT_INT => fnv1a(b"Int"),
                CORE_LIT_FLOAT => fnv1a(b"Float"),
                CORE_LIT_STR => fnv1a(b"String"),
                CORE_LIT_CHAR => fnv1a(b"Char"),
                CORE_UNIT => fnv1a(b"Unit"),
                _ => return None,
            };
        };
        for (field, param, count) in projections.into_iter().rev() {
            // A matched variant identifies the type argument even when
            // another variant stores a different argument at this offset.
            ty = if count != 0 {
                *self.field_results.get(&(ty, field, count))?
            } else if param != 0 {
                *self.signatures.arguments.get(&(ty, u32::from(param - 1)))?
            } else {
                *self.field_types.get(&(ty, field))?
            };
        }
        (ty != 0).then_some(ty)
    }

    fn infer_method_arguments(&self, core: &CoreSlab, params: &[u64], node: usize, method: MethodInfo, args: &[usize], index: &mut CallIndex) -> Option<DictGoalQuery> {
        let class = self.classes[method.class_id as usize];
        if class.arity > 4 { return None; }
        let mut query = DictGoalQuery { class_id: method.class_id, arity: class.arity as u8, ..Default::default() };
        let mut literals = [false; 4];
        for &MethodArgument { slot, parameter: i, applied } in method.slots(&self.argument_slots) {
            let Some(&arg) = args.get(slot) else { continue };
            if applied == 0 && Self::default_integer(core, arg) {
                literals[i] = true;
                continue;
            }
            let Some(h) = self.argument_hash(core, params, index, arg) else { continue };
            let h = if applied == 0 {
                self.reduce_type_family(h, &[]).unwrap_or(h)
            } else {
                self.constructor_key(h, applied)?
            };
            query.arg_hashes[i] = self.common_type(query.arg_hashes[i], h)?;
        }
        for (ty, literal) in query.arg_hashes.iter_mut().zip(literals) {
            if literal && *ty == 0 { *ty = fnv1a(b"Int"); }
        }
        // Preserve the actual result before dictionary lookup erases
        // element types for instances polymorphic in their arguments.
        if let Some((arity, param, 0)) = method.result_param {
            let ty = query.arg_hashes[param];
            if args.len() == arity && ty != 0 { index.results.insert(node, Some(ty)); }
        }
        Some(query)
    }

    // Strip only the arguments supplied by the method, preserving any
    // parameters already bound by the instance (e.g. Result e).
    fn constructor_key(&self, ty: u64, supplied: usize) -> Option<u64> {
        let &(head, arity) = self.applications.get(&ty)?;
        let remaining = arity.checked_sub(supplied)?;
        Some(if remaining == 0 { head } else { generic_head(head, remaining) })
    }

    fn concrete_query(&self, core: &CoreSlab, f: &CoreFnMeta, node: usize, method: MethodInfo, args: &[usize], index: &mut CallIndex) -> Option<DictGoalQuery> {
        let class = self.classes[method.class_id as usize];
        let params = self.signatures.parameters(f.def_id);
        let mut query = self.infer_method_arguments(core, params, node, method, args, index)?;
        if let Some((arity, param, applied)) = method.result_param {
            if applied > 0 && args.len() == arity && query.arg_hashes[param] == 0 {
                let mut end = node;
                while let Some(&Some(next)) = index.parents.get(&end) { end = next; }
                if returns_node(core, f.root_core as usize, end) {
                    let ty = self.signatures.result(f.def_id, f.arity as usize)?;
                    query.arg_hashes[param] = self.constructor_key(ty, applied)?;
                }
            }
        }
        if query.arg_hashes[..class.arity as usize].contains(&0) { return None; }
        if class.arity == 1 {
            let cid = method.class_id as usize;
            let hash = query.arg_hashes[0];
            if let Some(&(head, arity)) = self.applications.get(&hash) {
                // An open result (e.g. f a -> List a) proves its outer
                // constructor, but cannot select between element-specific instances.
                if hash == generic_head(head, arity)
                    && self.specialized_heads.contains(&(method.class_id, head)) {
                    return None;
                }
                let range = self.class_inst_offsets[cid] as usize..self.class_inst_offsets[cid + 1] as usize;
                if !self.csr_instances[range].iter().any(|inst| inst.head_hashes[0] == hash) {
                    query.arg_hashes[0] = generic_head(head, arity);
                }
            }
        }
        Some(query)
    }

    fn target(&self, hdr: &HeaderIndex, method: MethodInfo, answer: DictResolveResult) -> Option<u32> {
        let DictResolveResult::Solved(id) = answer else { return None };
        let inst = self.instances.get(id as usize)?;
        if inst.class_id != method.class_id { return None; }
        let start = inst.impl_start as usize;
        let imp = self.inst_impls[start..start + inst.impl_len as usize].iter()
            .filter(|imp| imp.method_hash == method.name_hash);
        let mut choices = imp;
        let imp = choices.next()?;
        if choices.next().is_some() { return None; }
        if let Some(id) = imp.body_def { return Some(id); }
        if imp.rhs_def_hash == 0 { return None; }
        let module = inst.mod_id as usize;
        let target = hdr.resolve_global(module, imp.rhs_def_hash)?;
        let def = hdr.defs.get(target as usize)?;
        (def.decl_tag == AST_DECL_VAL_DEF).then_some(target)
    }
}

/// Shared by the native compiler, JIT, and fast test runner. The profiling
/// pipeline builds its own ClassSlab and retains it for diagnostics.
pub fn check_for_codegen(slab: &SourceSlab, tokens: &CpuTokenSlab, ast: &AstSlab) -> (HeaderIndex, CoreSlab) {
    let (mut hdr, mut core) = crate::check::check_and_lower_all(slab, tokens, ast);
    if !core.pending_fields.is_empty() || ast.decl_metas.iter().any(|d| d.decl_tag == AST_DECL_SIGNATURE) {
        let mut classes = build_and_check_classes(tokens, ast, &hdr);
        elaborate_for_codegen(&mut classes, &mut hdr, &mut core);
    }
    (hdr, core)
}

// A projection may have an ambiguous spelling until generic result
// arguments are substituted. Resolve in emission order, so a resolved
// inner field can establish the record type of the next projection.
fn resolve_fields(classes: &ClassSlab, hdr: &HeaderIndex, core: &mut CoreSlab) {
    if core.pending_fields.is_empty() { return; }
    for f in &core.fns {
        let start = core.pending_fields.partition_point(|&(n, _)| n < f.node_start);
        let mut calls = None;
        for &(node, name) in &core.pending_fields[start..] {
            if node >= f.node_start + f.node_count { break; }
            let index = calls.get_or_insert_with(|| CallIndex::new(core, f));
            if !index.owns(node as usize) { continue; }
            let params = classes.signatures.parameters(f.def_id);
            let base = core.data_a[node as usize] as usize;
            let Some(key) = classes.argument_hash(core, params, index, base) else { continue };
            let Some(&decl) = classes.record_decls.get(&key) else { continue };
            if let Some(&(slot, _)) = hdr.record_fields.get(&(decl, name)) {
                core.data_b[node as usize] = slot;
            }
        }
    }
}

// A reference to a lexical dictionary or an unknown constructor cannot
// be satisfied by a direct call to a standalone Core function.
fn standalone_body(core: &CoreSlab, f: &CoreFnMeta) -> bool {
    let start = f.node_start as usize;
    let end = (start + f.node_count as usize).min(core.tag.len());
    (start..end).all(|n| match core.tag[n] {
        CORE_GLOBAL => core.data_a[n] != u32::MAX,
        CORE_CTOR => core.data_b[n] != u32::MAX,
        _ => true,
    })
}

pub fn elaborate_for_codegen(classes: &mut ClassSlab, hdr: &mut HeaderIndex, core: &mut CoreSlab) {
    specialize::specialize(classes, hdr, core);
    elaborate_classes_parallel(classes, hdr, core);
}

/// Gather from immutable Core in function order, solve one flat batch, and
/// scatter by site index. A missing premise leaves the dictionary projection.
pub fn elaborate_classes_parallel(cslab: &mut ClassSlab, hdr: &HeaderIndex, core: &mut CoreSlab) {
    let t0 = Instant::now();
    let available: std::collections::HashSet<_> = core.fns.iter().filter(|f| {
        hdr.defs.get(f.def_id as usize).is_some_and(|d| d.decl_tag == AST_DECL_INSTANCE)
            && standalone_body(core, f)
    }).map(|f| f.def_id).collect();
    let chunks: Vec<_> = core.fns.par_iter().map(|f| {
        let mut sites = Vec::new();
        let mut coercions = 0;
        let mut reductions = 0;
        let start = f.node_start as usize;
        let end = (start + f.node_count as usize).min(core.tag.len());
        let mut calls = None;
        for n in start..end {
            if core.tag[n] != CORE_GLOBAL { continue; }
            let id = core.data_a[n];
            let Some(def) = hdr.defs.get(id as usize) else { continue };
            if let Some(&method) = cslab.method(id) {
                // Most functions have no methods. Build their reverse application
                // index only when needed. A shared callee has no unique spine.
                let calls = calls.get_or_insert_with(|| CallIndex::new(core, f));
                if !calls.owns(n) { continue; }
                let mut end = n;
                while let Some(&Some(next)) = calls.parents.get(&end) { end = next; }
                sites.push(Site { node: n, end, method, query: None });
            } else if def.name_hash == H_COERCE {
                coercions += 1;
            } else if cslab.reduce_type_family(def.name_hash, &[]).is_some() {
                reductions += 1;
            }
        }
        if let Some(mut calls) = calls {
            // Callees may precede their operands. The final application
            // follows all operands, so process nested results inside out.
            sites.sort_unstable_by_key(|s| s.end);
            for site in &mut sites {
                let args = calls.arguments(core, site.node);
                site.query = cslab.concrete_query(core, f, site.node, site.method, &args, &mut calls);
            }
        }
        (sites, coercions, reductions)
    }).collect();
    let queries: Vec<_> = chunks.iter().flat_map(|(sites, _, _)| sites.iter().filter_map(|s| s.query)).collect();
    let (results, _) = crate::metal_dict::resolve_batch_gpu_or_cpu(cslab, &queries);
    let mut answers = results.into_iter();
    cslab.static_devirt_calls = 0;
    cslab.dicts_elaborated = 0;
    cslab.coercions_eliminated = 0;
    cslab.tf_reductions = 0;
    for (sites, coercions, reductions) in chunks {
        cslab.coercions_eliminated += coercions;
        cslab.tf_reductions += reductions;
        for site in sites {
            let target = site.query.and_then(|_| answers.next())
                .and_then(|result| cslab.target(hdr, site.method, result))
                .filter(|id| hdr.defs[*id as usize].decl_tag != AST_DECL_INSTANCE || available.contains(id));
            if let Some(id) = target {
                core.data_a[site.node] = id;
                // CORE_GLOBAL.aux is the zero-arity thunk flag, not a slot.
                core.aux[site.node] = u16::from(hdr.defs[id as usize].arity == 0);
                cslab.static_devirt_calls += 1;
            } else if core.tag[site.end] == CORE_APP && matches!(core.aux[site.end], PRIM_EQ | PRIM_NEQ) {
                let partial = core.data_a[site.end] as usize;
                core.tag[site.end] = CORE_PRIMOP;
                core.data_a[site.end] = core.data_b[partial];
            } else {
                core.data_b[site.node] = site.method.slot_idx as u32;
                cslab.dicts_elaborated += 1;
            }
        }
    }
    debug_assert!(answers.next().is_none());
    cslab.elaborate_ms = t0.elapsed().as_secs_f64() * 1000.0;
}
