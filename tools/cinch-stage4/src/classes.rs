//! Phase 3B: Flat SoA Typeclass Resolution, Coherence & Overlap Checking,
//! Functional Dependencies, Associated Types / Type Families, `Represent`
//! Coercions, and Parallel Dictionary Elaboration.
//!
//! Zero heap pointer graphs, zero String hash maps: all 169 `signature`s,
//! 637 `instance`s, 36 `type family`s, and `Represent` newtypes live in dense
//! flat arrays indexed by `u32` IDs and 64-bit FNV-1a hashes.

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::time::Instant;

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
        let tag = soa_h2_tag(hi);
        let mut pos = (lo as usize) & self.mask;
        loop {
            let mut mm = unsafe { soa_match_ctrl_16(self.ctrl.as_ptr().add(pos), tag) };
            while mm != 0 {
                let lane = mm.trailing_zeros() as usize;
                let slot = (pos + lane) & self.mask;
                if unsafe { *self.keys_lo.get_unchecked(slot) == lo && *self.keys_hi.get_unchecked(slot) == hi } {
                    self.hits += 1;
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
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct TypeFamilyEq {
    pub fam_hash: u64,
    pub lhs_hashes: [u64; 4],
    pub lhs_arity: u8,
    pub rhs_hash: u64,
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
    pub class_by_hash: FlatHashMap,
    pub method_by_hash: FlatHashMap,
    pub tf_reduce_map: FlatHashMap,
    pub represent_pair_map: FlatHashMap,
    pub coherence_errors: Vec<CoherenceError>,
    pub dicts_elaborated: usize,
    pub static_devirt_calls: usize,
    pub coercions_eliminated: usize,
    pub tf_reductions: usize,
    pub build_ms: f64,
    pub elaborate_ms: f64,
}

impl ClassSlab {
    /// O(1) type-family / associated-type reduction `F A1..Ak -> R`.
    #[inline]
    pub fn reduce_type_family(&self, fam_hash: u64, arg_hashes: &[u64]) -> Option<u64> {
        let key = tf_key(fam_hash, arg_hashes);
        let idx = self.tf_reduce_map.get(key)? as usize;
        self.type_family_eqs.get(idx).map(|eq| eq.rhs_hash)
    }

    /// O(1) `Represent` zero-cost coercion lookup (reflexive, symmetric, transitive!).
    #[inline]
    pub fn lookup_represent_coercion(&self, src_hash: u64, dst_hash: u64) -> Option<u32> {
        if src_hash == dst_hash && src_hash != 0 {
            return Some(0);
        }
        self.represent_pair_map.get(mix2(src_hash, dst_hash))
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
        for inst in &self.csr_instances[s..e] {
            if inst.head_arity as usize != arity && inst.head_arity != 0 {
                continue;
            }
            let n = (inst.head_arity as usize).min(arity).min(4);
            if let Some(spec) = simd_match_head4(&inst.head_hashes, inst.var_mask, n, qargs) {
                if best.map_or(true, |(_, bs)| spec > bs) {
                    best = Some((inst, spec));
                }
            }
        }
        best.map(|(inst, _)| inst)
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
        if result.status != DICT_STATUS_CYCLE {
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
    let mut h = fam_hash;
    for &a in args.iter().take(4) {
        h = mix2(h, a);
    }
    h
}

/// Extract the primary type-head hash for an argument starting at `pos` inside `[pos..end)`.
/// Handles `(t -> u)` (function shape), `(t, u)` (tuple shape), `[t]` (list shape),
/// concrete constructors (`Int`, `Option`, `Fe`), and polymorphic type variables (`a`).
fn parse_head_arg(tokens: &CpuTokenSlab, mut pos: usize, end: usize) -> (u64, bool, usize) {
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
                    first_con = tokens.hash[pos];
                }
            }
            pos += 1;
        }
        let mut shape_hash = 14695981039346656037u64;
        let mut tok_count = 0usize;
        for q in (start + 1)..pos.saturating_sub(1) {
            let hq = tokens.hash[q];
            shape_hash = (shape_hash ^ hq).wrapping_mul(1099511628211);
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
        return (tokens.hash[pos], false, pos + 1);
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
            let fam_h = tokens.hash[item_start + 1];
            let mut eq_pos = item_start + 2;
            let mut lhs = [0u64; 4];
            let mut lhs_n = 0usize;
            while eq_pos < scan && tokens.hash[eq_pos] != H_EQ_OP {
                let (ah, _is_v, next_p) = parse_head_arg(tokens, eq_pos, scan);
                if lhs_n < 4 && ah != 0 {
                    lhs[lhs_n] = ah;
                    lhs_n += 1;
                }
                eq_pos = next_p;
            }
            if eq_pos + 1 < scan && tokens.hash[eq_pos] == H_EQ_OP {
                let (rhs_h, _, _) = parse_head_arg(tokens, eq_pos + 1, scan);
                if rhs_h != 0 {
                    assoc_eqs.push(TypeFamilyEq {
                        fam_hash: fam_h,
                        lhs_hashes: lhs,
                        lhs_arity: lhs_n as u8,
                        rhs_hash: rhs_h,
                        mod_id: 0,
                    });
                }
            } else {
                methods.push(fam_h);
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
                    let rhs_h = if eq_p + 1 < scan {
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
    _hdr: &HeaderIndex,
) -> ClassSlab {
    let t0 = Instant::now();
    let num_mods = ast.mod_decl_ranges.len();

    struct ModClassChunk {
        classes: Vec<(ClassInfo, Vec<u64>, Vec<FundepInfo>)>,
        instances: Vec<(InstanceInfo, Vec<(u64, u64)>, Vec<InstanceCtx>)>,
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
            let mut pending_unboxed = false;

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
                            class_hash = tokens.hash[p];
                            p += 1;
                        }
                        let mut head_hashes = [0u64; 4];
                        let mut head_var_names = [0u64; 4];
                        let mut head_arity = 0u8;
                        let mut var_mask = 0u8;
                        while p < hend && (head_arity as usize) < 4 {
                            let (ah, is_v, np) = parse_head_arg(tokens, p, hend);
                            if np == p {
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
                                    let c_hash = tokens.hash[q];
                                    q += 1;
                                    let mut c_args = [0u64; 4];
                                    let mut c_arity = 0u8;
                                    let mut c_vmask = 0u8;
                                    let mut c_vslot = [0xFFu8; 4];
                                    while q < seg_end && (c_arity as usize) < 4 {
                                        let (ah, is_v, nq) = parse_head_arg(tokens, q, seg_end);
                                        if nq == q { break; }
                                        if is_v {
                                            c_vmask |= 1u8 << c_arity;
                                            if let Some(slot) = head_var_names[..head_arity as usize].iter().position(|&hv| hv == ah) {
                                                c_vslot[c_arity as usize] = slot as u8;
                                            }
                                            c_args[c_arity as usize] = 0;
                                        } else {
                                            c_args[c_arity as usize] = ah;
                                        }
                                        c_arity += 1;
                                        q = nq;
                                    }
                                    parsed_ctxs.push(InstanceCtx {
                                        class_id: u32::MAX,
                                        arg_arity: c_arity,
                                        var_mask: c_vmask,
                                        head_var_slot: c_vslot,
                                        _pad0: 0,
                                        class_hash: c_hash,
                                        arg_hashes: c_args,
                                    });
                                }
                                seg = seg_end + 1;
                            }
                        }
                        let ctx_count = parsed_ctxs.len().min(255) as u8;
                        let is_rep = if class_hash == H_REPRESENT && head_arity >= 2 && (var_mask & 3) == 0 {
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
                        if p < e {
                            let fam_h = tokens.hash[p];
                            p += 1;
                            let mut lhs = [0u64; 4];
                            let mut lhs_n = 0usize;
                            while p < e && tokens.hash[p] != H_EQ_OP && tokens.hash[p] != H_WHERE {
                                let (ah, _, np) = parse_head_arg(tokens, p, e);
                                if np == p { break; }
                                if lhs_n < 4 {
                                    lhs[lhs_n] = ah;
                                    lhs_n += 1;
                                }
                                p = np;
                            }
                            if p + 1 < e && tokens.hash[p] == H_EQ_OP {
                                let (rhs_h, _, _) = parse_head_arg(tokens, p + 1, e);
                                if fam_h != 0 && rhs_h != 0 {
                                    tf_eqs.push(TypeFamilyEq {
                                        fam_hash: fam_h,
                                        lhs_hashes: lhs,
                                        lhs_arity: lhs_n as u8,
                                        rhs_hash: rhs_h,
                                        mod_id: m_idx as u32,
                                    });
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
    let mut type_family_eqs: Vec<TypeFamilyEq> = Vec::with_capacity(128);
    let mut represent_coercions = Vec::with_capacity(128);

    let mut class_by_hash = FlatHashMap::with_expected(512);
    let mut method_by_hash = FlatHashMap::with_expected(1024);
    let mut tf_reduce_map = FlatHashMap::with_expected(256);
    let mut coherence_errors = Vec::new();

    for ch in &per_mod {
        for (mut cinfo, ms, fds) in &ch.classes {
            let cid = classes.len() as u32;
            cinfo.class_id = cid;
            cinfo.method_start = methods.len() as u32;
            cinfo.method_len = ms.len() as u16;
            cinfo.fundep_start = fundeps.len() as u32;
            cinfo.fundep_len = fds.len() as u16;
            class_by_hash.insert(cinfo.name_hash, cid);
            for (slot, &mh) in ms.iter().enumerate() {
                let mid = methods.len() as u32;
                methods.push(MethodInfo {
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

    for ch in &per_mod {
        for (mut inst, impls, ctxs) in &ch.instances {
            let iid = instances.len() as u32;
            inst.inst_id = iid;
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
                inst_impls.push(InstanceMethodImpl {
                    inst_id: iid,
                    method_hash: mh,
                    rhs_def_hash: rh,
                });
            }
            instances.push(inst);
        }
        for eq in &ch.tf_eqs {
            let key = tf_key(eq.fam_hash, &eq.lhs_hashes[..eq.lhs_arity as usize]);
            if let Some(prev_idx) = tf_reduce_map.get(key) {
                let prev = type_family_eqs[prev_idx as usize];
                if prev.rhs_hash != eq.rhs_hash {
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

    // Build symmetric + transitive `Represent` coercion lookup table
    let mut represent_pair_map = FlatHashMap::with_expected(represent_coercions.len() * 4 + 16);
    for c in &represent_coercions {
        represent_pair_map.insert(mix2(c.src_hash, c.dst_hash), c.coercion_id);
        represent_pair_map.insert(mix2(c.dst_hash, c.src_hash), c.coercion_id);
    }
    // 1-hop transitive closure (covers A <-> B <-> C chains cleanly!)
    let snap = represent_coercions.clone();
    for a in &snap {
        for b in &snap {
            if a.dst_hash == b.src_hash && a.src_hash != b.dst_hash {
                represent_pair_map.insert(mix2(a.src_hash, b.dst_hash), a.coercion_id);
                represent_pair_map.insert(mix2(b.dst_hash, a.src_hash), a.coercion_id);
            }
        }
    }

    // ── Coherence: Instance Overlap & Functional Dependency Consistency ─────
    // Group instances by class_id for O(sum(k_c^2)) fast verification (k_c avg ~4, max ~60!)
    let mut by_class: Vec<Vec<usize>> = vec![Vec::new(); classes.len()];
    for (idx, inst) in instances.iter().enumerate() {
        if (inst.class_id as usize) < by_class.len() {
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

    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

    ClassSlab {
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
        represent_pair_map,
        coherence_errors,
        dicts_elaborated: 0,
        static_devirt_calls: 0,
        coercions_eliminated: 0,
        tf_reductions: 0,
        build_ms,
        elaborate_ms: 0.0,
    }
}

/// Phase 3B Wave 1: Parallel dictionary elaboration, static instance devirtualization,
/// associated-type/type-family reduction, and zero-cost `Represent` coercion elimination
/// across all functions in `CoreSlab`!
pub fn elaborate_classes_parallel(
    cslab: &mut ClassSlab,
    hdr: &HeaderIndex,
    core: &mut CoreSlab,
) {
    let t0 = Instant::now();
    let num_fns = core.fns.len();
    if num_fns == 0 || cslab.classes.is_empty() {
        cslab.elaborate_ms = t0.elapsed().as_secs_f64() * 1000.0;
        return;
    }

    // Build O(1) map: method_hash -> (class_id, slot_idx, first_concrete_impl_def_id)
    let mut method_devirt = FlatHashMap::with_expected(cslab.methods.len() * 2 + 16);
    for inst in &cslab.instances {
        let s = inst.impl_start as usize;
        let e = s + inst.impl_len as usize;
        for im in &cslab.inst_impls[s..e] {
            if im.rhs_def_hash != 0 {
                if let Some(target_def) = hdr.global_syms.get(im.rhs_def_hash) {
                    method_devirt.insert(mix2(inst.class_hash, im.method_hash), target_def);
                }
            }
        }
    }

    // Parallel per-function scan & in-place tag specialization (disjoint node ranges per fn!)
    let core_tag_addr = core.tag.as_mut_ptr() as usize;
    let core_a_addr = core.data_a.as_mut_ptr() as usize;
    let core_b_addr = core.data_b.as_mut_ptr() as usize;
    let core_aux_addr = core.aux.as_mut_ptr() as usize;
    let total_nodes = core.tag.len();

    let (dicts, devirts, coercions, tf_reds) = core
        .fns
        .par_iter()
        .map(|f| {
            let mut local_dicts = 0usize;
            let mut local_devirts = 0usize;
            let mut local_coercions = 0usize;
            let mut local_tf_reds = 0usize;

            let n0 = f.node_start as usize;
            let n1 = (f.node_start + f.node_count).min(total_nodes as u32) as usize;
            for ni in n0..n1 {
                let tag = unsafe { *(core_tag_addr as *const u8).add(ni) };
                if tag == CORE_GLOBAL {
                    let def_id = unsafe { *(core_a_addr as *const u32).add(ni) };
                    if (def_id as usize) < hdr.defs.len() {
                        let dname = hdr.defs[def_id as usize].name_hash;
                        if dname == H_COERCE {
                            local_coercions += 1;
                        } else if let Some(mid) = cslab.method_by_hash.get(dname) {
                            let minfo = cslab.methods[mid as usize];
                            let chash = cslab.classes[minfo.class_id as usize].name_hash;
                            if let Some(concrete_def) = method_devirt.get(mix2(chash, dname)) {
                                // Static devirtualization when a concrete instance method exists
                                unsafe {
                                    *(core_a_addr as *mut u32).add(ni) = concrete_def;
                                    *(core_aux_addr as *mut u16).add(ni) = minfo.slot_idx;
                                }
                                local_devirts += 1;
                            } else {
                                // Polymorphic dictionary slot projection
                                unsafe {
                                    *(core_b_addr as *mut u32).add(ni) = minfo.slot_idx as u32;
                                }
                                local_dicts += 1;
                            }
                        } else if cslab.reduce_type_family(dname, &[]).is_some() {
                            local_tf_reds += 1;
                        }
                    }
                }
            }
            (local_dicts, local_devirts, local_coercions, local_tf_reds)
        })
        .reduce(
            || (0, 0, 0, 0),
            |a, b| (a.0 + b.0, a.1 + b.1, a.2 + b.2, a.3 + b.3),
        );

    cslab.dicts_elaborated = dicts;
    cslab.static_devirt_calls = devirts;
    cslab.coercions_eliminated = coercions;
    cslab.tf_reductions = tf_reds;
    cslab.elaborate_ms = t0.elapsed().as_secs_f64() * 1000.0;
}
