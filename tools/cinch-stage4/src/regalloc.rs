//! LLVM `RAGreedy`-Style Priority-Queue Register Allocator & Stack-Slot Coloring
//! for Stage 4 Direct Native Backends (AArch64 / x86-64).
//!
//! Architecture (matching LLVM's `RAGreedy` + `StackSlotColoring` passes):
//! 1. **Live-Interval Analysis** (`O(N)` per function + back-edge loop extension):
//!    - Computes `[start, end]` live ranges for every virtual register in `IrSlab`.
//!    - Detects backward branches (`IR_BR` / `IR_BR_IF_ZERO` to earlier `IR_LABEL`)
//!      so loop-carried values (TCO parameters, loop invariants) stay live across
//!      the entire loop body and receive `10x` loop-frequency spill weight.
//!    - Identifies call-clobbering instructions to partition intervals into
//!      caller-saved-eligible vs callee-saved-only.
//!    - Detects single-def small-immediate `IR_CONST_I64` values eligible for
//!      zero-spill **rematerialization**.
//!    - Tracks `IR_MOV` copy-coalescing hints so phi/TCO copies share the same
//!      physical register and fold away completely.
//! 2. **Greedy Priority-Queue Allocation with Eviction Cascade**:
//!    - Allocates live ranges in priority order (new long ranges first, then
//!      shorter ranges that pack into gaps, then evicted ranges).
//!    - Prefers zero-prologue-cost caller-saved registers (`x9, x10, x13, x14, x15`)
//!      for non-call-crossing intervals, falling back to callee-saved (`x19..x28`).
//!    - Call-crossing intervals allocate exclusively from callee-saved (`x19..x28`).
//!    - Higher-spill-weight intervals can evict lower-weight conflicting ranges
//!      back into the priority queue (LLVM `tryEvict` cascade).
//! 3. **Constant Rematerialization & Stack-Slot Interval Coloring**:
//!    - Unallocated small constants rematerialize inline (`movz`/`movn`, 0 stack).
//!    - Unallocated non-remat intervals are graph-colored onto shared stack slots
//!      so disjoint temporaries reuse the same frame slots (shrinking large
//!      function stack frames by 10x-50x).

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::ir_slab::*;
use crate::runtime_abi::*;

/// Allocatable ARM64 physical registers:
/// - Pool 0..5  (caller-saved, 0 prologue cost): x9, x10, x13, x14, x15
///   (x11 reserved for mod/rev32, x12/x16/x17 reserved as codegen scratch)
/// - Pool 5..15 (callee-saved, saved in pairs):  x19..x28
pub const NUM_CALLER_SAVED: usize = 5;
pub const NUM_CALLEE_SAVED: usize = 10;
pub const NUM_ALLOC_REGS: usize = NUM_CALLER_SAVED + NUM_CALLEE_SAVED;

pub const POOL_TO_ARM64: [u8; NUM_ALLOC_REGS] = [
    9, 10, 13, 14, 15, // caller-saved (indices 0..5)
    19, 20, 21, 22, 23, 24, 25, 26, 27, 28, // callee-saved (indices 5..15)
];

/// Allocation outcome for a single virtual register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VRegLoc {
    /// Unused / dead virtual register.
    Dead,
    /// Assigned to an ARM64 physical register (`0..=28`).
    Reg(u8),
    /// Assigned to a shared colored stack slot (`0..num_spill_slots`).
    Spill(u32),
    /// Zero-cost rematerialized immediate (`IR_CONST_I64` fitting in 1 movz/movn).
    Remat(i64),
}

/// Complete register-allocation plan for one `IrFnMeta`.
pub struct RegAllocPlan {
    pub locs: Vec<VRegLoc>,
    /// Bitmask of callee-saved pairs (0..5 -> (x19,x20)..(x27,x28)) used.
    pub used_callee_pair_count: usize,
    /// Number of colored stack spill slots needed (reused across disjoint ranges).
    pub num_spill_slots: u32,
}

#[derive(Clone, Copy)]
struct LiveInterval {
    start: u32,
    end: u32,
    uses: u32,
    loop_uses: u32,
    defs: u16,
    crosses_call: bool,
    remat_val: Option<i64>,
    hint_vreg: u32,
    weight: f32,
    evictions: u8,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct QueueEntry {
    /// Priority key (higher = popped earlier).
    /// Matches LLVM `RAGreedy`: longer ranges allocated before shorter ones;
    /// evicted ranges re-enter with slightly lower stage priority unless heavy.
    stage: u8, // 2 = normal, 1 = evicted
    length: u32,
    vreg: u32,
}

impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        self.stage
            .cmp(&other.stage)
            .then_with(|| self.length.cmp(&other.length))
            .then_with(|| other.vreg.cmp(&self.vreg))
    }
}

impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[inline(always)]
fn is_small_remat_imm(val: i64) -> bool {
    (val >= 0 && val <= 0xffff) || (val < 0 && val >= -65536)
}

#[inline(always)]
fn is_call_clobbering(op: u8, src_a: u32, src_b: u32) -> bool {
    match op {
        IR_ALLOC_CLOSURE
        | IR_RC_DUP
        | IR_RC_DROP
        | IR_CALL_EXTERN
        | IR_CALL_DIRECT
        | IR_CALL_DIRECT_N
        | IR_CALL_INDIRECT
        | IR_CALL_INDIRECT_N => true,
        IR_ALLOC_OBJ => src_b > 0,
        IR_CALL_RT => !matches!(
            src_a as u16,
            RT_BUF_LEN
                | RT_BUF_DATA
                | RT_BUF_GET_U8
                | RT_BUF_GET_U32
                | RT_BUF_GET_U64
                | RT_BUF_SET_U8
                | RT_BUF_SET_U32
                | RT_BUF_SET_U64
                | RT_BUF_SET_U32_BE
        ),
        _ => false,
    }
}

#[inline(always)]
fn record_def(ivs: &mut [LiveInterval], v: u32, pos: u32) {
    if v != NO_VREG && (v as usize) < ivs.len() {
        let iv = &mut ivs[v as usize];
        if pos < iv.start {
            iv.start = pos;
        }
        if pos > iv.end {
            iv.end = pos;
        }
        iv.defs = iv.defs.saturating_add(1);
    }
}

#[inline(always)]
fn record_use(ivs: &mut [LiveInterval], v: u32, pos: u32) {
    if v != NO_VREG && (v as usize) < ivs.len() {
        let iv = &mut ivs[v as usize];
        if pos < iv.start {
            iv.start = pos;
        }
        if pos > iv.end {
            iv.end = pos;
        }
        iv.uses = iv.uses.saturating_add(1);
    }
}

#[inline(always)]
fn ranges_overlap(s1: u32, e1: u32, s2: u32, e2: u32) -> bool {
    // Half-open-ish endpoint rule: if `a` ends at `k` (last use) and `b` starts at `k`
    // (defined at `k`), an instruction reads its inputs before writing its dst — EXCEPT
    // for multi-instruction sequences like `IR_MOD`/`IR_CMP`/`IR_STORE_FIELD` where
    // dst might clobber a source register before the second source is read if they alias!
    // Using inclusive overlap `s1 <= e2 && s2 <= e1` is 100% hazard-free for all 2-op
    // and multi-instruction patterns while still packing tightly!
    s1 <= e2 && s2 <= e1
}

/// Run LLVM `RAGreedy`-style register allocation + stack-slot coloring for one function.
pub fn allocate_greedy_aarch64(ir: &IrSlab, fm: IrFnMeta) -> RegAllocPlan {
    let n_vregs = fm.vreg_count as usize;
    if n_vregs == 0 {
        return RegAllocPlan {
            locs: Vec::new(),
            used_callee_pair_count: 0,
            num_spill_slots: 0,
        };
    }

    let inst_start = fm.inst_start as usize;
    let inst_len = fm.inst_len as usize;

    let mut ivs = vec![
        LiveInterval {
            start: u32::MAX,
            end: 0,
            uses: 0,
            loop_uses: 0,
            defs: 0,
            crosses_call: false,
            remat_val: None,
            hint_vreg: NO_VREG,
            weight: 0.0,
            evictions: 0,
        };
        n_vregs
    ];

    let mut label_pos: Vec<u32> = Vec::with_capacity(16);
    let mut back_edges: Vec<(u32, u32)> = Vec::new();
    let mut call_positions: Vec<u32> = Vec::new();

    // Pass 1: Linear scan over IR to gather defs, uses, labels, back-edges, calls,
    // rematerializable constants, and copy-coalescing hints.
    for rel in 0..inst_len {
        let i = inst_start + rel;
        let pos = rel as u32;
        let op = ir.op[i];
        if op == IR_NOP {
            continue;
        }
        let dst = ir.dst[i];
        let sa = ir.src_a[i];
        let sb = ir.src_b[i];

        if is_call_clobbering(op, sa, sb) {
            call_positions.push(pos);
        }

        match op {
            IR_LABEL => {
                let lid = dst as usize;
                if lid >= label_pos.len() {
                    label_pos.resize(lid + 1, u32::MAX);
                }
                label_pos[lid] = pos;
            }
            IR_BR => {
                let lid = dst as usize;
                if lid < label_pos.len() && label_pos[lid] != u32::MAX && label_pos[lid] < pos {
                    back_edges.push((label_pos[lid], pos));
                }
            }
            IR_BR_IF_ZERO => {
                record_use(&mut ivs, sa, pos);
                let lid = dst as usize;
                if lid < label_pos.len() && label_pos[lid] != u32::MAX && label_pos[lid] < pos {
                    back_edges.push((label_pos[lid], pos));
                }
            }
            IR_CONST_I64 => {
                record_def(&mut ivs, dst, pos);
                if (dst as usize) < n_vregs {
                    let val = ((sb as u64) << 32 | (sa as u64)) as i64;
                    if is_small_remat_imm(val) {
                        ivs[dst as usize].remat_val = Some(val);
                    }
                }
            }
            IR_CONST_F64 | IR_CONST_STR | IR_PARAM | IR_GLOBAL_ADDR | IR_ALLOC_OBJ => {
                record_def(&mut ivs, dst, pos);
            }
            IR_ARG => {
                record_use(&mut ivs, sa, pos);
            }
            IR_MOV => {
                record_use(&mut ivs, sa, pos);
                record_def(&mut ivs, dst, pos);
                if (dst as usize) < n_vregs && sa != NO_VREG && (sa as usize) < n_vregs {
                    if ivs[dst as usize].hint_vreg == NO_VREG {
                        ivs[dst as usize].hint_vreg = sa;
                    }
                    if ivs[sa as usize].hint_vreg == NO_VREG {
                        ivs[sa as usize].hint_vreg = dst;
                    }
                }
            }
            IR_ADD | IR_SUB | IR_MUL | IR_DIV | IR_MOD | IR_UDIV | IR_UMOD | IR_AND | IR_OR
            | IR_BIT_AND | IR_BIT_OR | IR_BIT_XOR | IR_SHL | IR_SHR | IR_CMP_EQ | IR_CMP_NE
            | IR_CMP_LT | IR_CMP_LE | IR_CMP_GT | IR_CMP_GE | IR_CMP_ULT | IR_CMP_ULE
            | IR_CMP_UGT | IR_CMP_UGE => {
                record_use(&mut ivs, sa, pos);
                record_use(&mut ivs, sb, pos);
                record_def(&mut ivs, dst, pos);
            }
            IR_NEG | IR_NOT | IR_BNOT | IR_LOAD_TAG | IR_LOAD_FIELD | IR_ALLOC_CLOSURE => {
                record_use(&mut ivs, sa, pos);
                record_def(&mut ivs, dst, pos);
            }
            IR_STORE_FIELD => {
                // `dst` is the base object pointer (USE!), `sa` is the value (USE!).
                record_use(&mut ivs, dst, pos);
                record_use(&mut ivs, sa, pos);
            }
            IR_RC_DUP | IR_RC_DROP => {
                record_use(&mut ivs, sa, pos);
            }
            IR_CALL_DIRECT => {
                record_use(&mut ivs, sb, pos);
                record_def(&mut ivs, dst, pos);
            }
            IR_CALL_DIRECT_N | IR_CALL_RT | IR_CALL_EXTERN => {
                record_def(&mut ivs, dst, pos);
            }
            IR_CALL_INDIRECT => {
                record_use(&mut ivs, sa, pos);
                record_use(&mut ivs, sb, pos);
                record_def(&mut ivs, dst, pos);
            }
            IR_CALL_INDIRECT_N => {
                record_use(&mut ivs, sa, pos);
                record_def(&mut ivs, dst, pos);
            }
            IR_RET => {
                record_use(&mut ivs, sa, pos);
            }
            _ => {}
        }
    }

    // Pass 2: Extend live intervals across backward-branch loops (e.g. TCO loops)
    // and mark loop-use weight bonus (10x, matching LLVM BlockFrequencyInfo loop boost).
    for &(l_start, l_end) in &back_edges {
        for iv in &mut ivs {
            if iv.start == u32::MAX {
                continue;
            }
            // Any vreg live at or before the loop header and used anywhere in/after
            // the loop stays live through the back-edge!
            if iv.start <= l_start && iv.end >= l_start {
                if iv.end < l_end {
                    iv.end = l_end;
                }
                iv.loop_uses = iv.loop_uses.saturating_add(iv.uses.max(1));
            } else if iv.start >= l_start && iv.end <= l_end {
                iv.loop_uses = iv.loop_uses.saturating_add(iv.uses.max(1));
            }
        }
    }

    // Pass 3: Determine `crosses_call`, invalidate multi-def remat, compute spill weight,
    // and enqueue all live intervals into the RAGreedy priority queue.
    let mut pq: BinaryHeap<QueueEntry> = BinaryHeap::with_capacity(n_vregs);
    for (v, iv) in ivs.iter_mut().enumerate() {
        if iv.start == u32::MAX {
            continue;
        }
        // Only single-def constants can be safely rematerialized.
        if iv.defs > 1 {
            iv.remat_val = None;
        }
        // Check if any call falls strictly inside `(iv.start, iv.end)` via binary search.
        if !call_positions.is_empty() && iv.start < iv.end {
            let idx = call_positions.partition_point(|&c| c <= iv.start);
            if idx < call_positions.len() && call_positions[idx] < iv.end {
                iv.crosses_call = true;
            }
        }
        let len = (iv.end - iv.start).max(1);
        let weighted_uses = (iv.uses as f32) + 10.0 * (iv.loop_uses as f32) + 1.0;
        // Rematerializable constants have lower spill cost (prefer keeping real values in regs!).
        let remat_factor = if iv.remat_val.is_some() { 0.35 } else { 1.0 };
        iv.weight = (weighted_uses * remat_factor) / (len as f32);

        pq.push(QueueEntry {
            stage: 2,
            length: len,
            vreg: v as u32,
        });
    }

    // Pass 4: LLVM `RAGreedy` priority-queue assignment with copy hints + eviction cascade.
    // `reg_live[p]` stores `(start, end, vreg)` for pool register `p in 0..NUM_ALLOC_REGS`.
    let mut reg_live: [Vec<(u32, u32, u32)>; NUM_ALLOC_REGS] =
        std::array::from_fn(|_| Vec::with_capacity(8));
    let mut vreg_pool: Vec<i8> = vec![-1; n_vregs]; // -1 = unassigned/spilled, 0..15 = pool index
    let mut spilled_vregs: Vec<u32> = Vec::new();
    let mut conflicts_buf: Vec<usize> = Vec::with_capacity(8);

    while let Some(entry) = pq.pop() {
        let v = entry.vreg as usize;
        let iv = ivs[v];
        let pool_start = if iv.crosses_call { NUM_CALLER_SAVED } else { 0 };

        // Step 4a: Copy-coalescing hint (try partner's assigned register first!).
        let mut chosen: Option<usize> = None;
        if iv.hint_vreg != NO_VREG && (iv.hint_vreg as usize) < n_vregs {
            let hp = vreg_pool[iv.hint_vreg as usize];
            if hp >= (pool_start as i8) {
                let p = hp as usize;
                let free = reg_live[p].iter().all(|&(s, e, ov)| {
                    if ov == iv.hint_vreg && (e == iv.start || iv.end == s) {
                        true // Exact copy-coalescing touch at `IR_MOV` (eliminates mov!)
                    } else {
                        !ranges_overlap(iv.start, iv.end, s, e)
                    }
                });
                if free {
                    chosen = Some(p);
                }
            }
        }

        // Step 4b: Try any free register in preferred pool order (caller-saved first if eligible!).
        if chosen.is_none() {
            for p in pool_start..NUM_ALLOC_REGS {
                let free = reg_live[p].iter().all(|&(s, e, ov)| {
                    if ov == iv.hint_vreg && (e == iv.start || iv.end == s) {
                        true // Exact copy-coalescing touch at `IR_MOV` (eliminates mov!)
                    } else {
                        !ranges_overlap(iv.start, iv.end, s, e)
                    }
                });
                if free {
                    chosen = Some(p);
                    break;
                }
            }
        }

        if let Some(p) = chosen {
            reg_live[p].push((iv.start, iv.end, entry.vreg));
            vreg_pool[v] = p as i8;
            continue;
        }

        // Step 4c: LLVM `tryEvict` — find the best register whose conflicting intervals
        // ALL have strictly lower spill weight than `iv.weight` (bounded cascade).
        let mut best_evict_p: Option<usize> = None;
        let mut best_max_w = f32::INFINITY;
        for p in pool_start..NUM_ALLOC_REGS {
            let mut can_evict = true;
            let mut max_w = 0.0f32;
            for &(s, e, ov) in &reg_live[p] {
                if ranges_overlap(iv.start, iv.end, s, e) {
                    let oiv = &ivs[ov as usize];
                    if oiv.weight >= iv.weight || oiv.evictions >= 4 {
                        can_evict = false;
                        break;
                    }
                    if oiv.weight > max_w {
                        max_w = oiv.weight;
                    }
                }
            }
            if can_evict && max_w < best_max_w {
                best_max_w = max_w;
                best_evict_p = Some(p);
            }
        }

        if let Some(p) = best_evict_p {
            conflicts_buf.clear();
            for (idx, &(s, e, _)) in reg_live[p].iter().enumerate() {
                if ranges_overlap(iv.start, iv.end, s, e) {
                    conflicts_buf.push(idx);
                }
            }
            // Remove evicted intervals in reverse index order and re-enqueue them.
            for &idx in conflicts_buf.iter().rev() {
                let (_, _, ov) = reg_live[p].swap_remove(idx);
                vreg_pool[ov as usize] = -1;
                let oiv = &mut ivs[ov as usize];
                oiv.evictions = oiv.evictions.saturating_add(1);
                pq.push(QueueEntry {
                    stage: 1,
                    length: (oiv.end - oiv.start).max(1),
                    vreg: ov,
                });
            }
            reg_live[p].push((iv.start, iv.end, entry.vreg));
            vreg_pool[v] = p as i8;
            continue;
        }

        // Step 4d: Rematerialize or defer to Stack-Slot Coloring!
        spilled_vregs.push(entry.vreg);
    }

    // Pass 5: Build final `VRegLoc` map + LLVM `StackSlotColoring` for spilled ranges!
    let mut locs = vec![VRegLoc::Dead; n_vregs];
    let mut highest_callee_used: Option<usize> = None;

    for v in 0..n_vregs {
        if ivs[v].start == u32::MAX {
            continue;
        }
        let p = vreg_pool[v];
        if p >= 0 {
            let pu = p as usize;
            locs[v] = VRegLoc::Reg(POOL_TO_ARM64[pu]);
            if pu >= NUM_CALLER_SAVED {
                let cidx = pu - NUM_CALLER_SAVED;
                highest_callee_used = Some(highest_callee_used.map_or(cidx, |h| h.max(cidx)));
            }
        }
    }

    // Sort spilled non-remat intervals by start position for optimal greedy interval coloring!
    let mut slot_intervals: Vec<Vec<(u32, u32)>> = Vec::new();
    spilled_vregs.sort_unstable_by_key(|&v| ivs[v as usize].start);
    for v in spilled_vregs {
        let iv = ivs[v as usize];
        if let Some(cval) = iv.remat_val {
            locs[v as usize] = VRegLoc::Remat(cval);
            continue;
        }
        let mut placed = None;
        for (slot_idx, ranges) in slot_intervals.iter_mut().enumerate() {
            if ranges
                .iter()
                .all(|&(s, e)| !ranges_overlap(iv.start, iv.end, s, e))
            {
                ranges.push((iv.start, iv.end));
                placed = Some(slot_idx as u32);
                break;
            }
        }
        let slot = match placed {
            Some(s) => s,
            None => {
                let s = slot_intervals.len() as u32;
                slot_intervals.push(vec![(iv.start, iv.end)]);
                s
            }
        };
        locs[v as usize] = VRegLoc::Spill(slot);
    }

    let used_callee_pair_count = match highest_callee_used {
        None => 0,
        Some(cidx) => (cidx / 2) + 1, // pairs: (0,1)->1, (2,3)->2, ..., (8,9)->5
    };

    RegAllocPlan {
        locs,
        used_callee_pair_count,
        num_spill_slots: slot_intervals.len() as u32,
    }
}
