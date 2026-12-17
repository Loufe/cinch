#include <metal_stdlib>
using namespace metal;

// Exact #[repr(C)] layout matching `tools/cinch-stage4/src/classes.rs`.
struct InstanceInfo {
    uint  inst_id;
    uint  class_id;
    ulong class_hash;
    uint  mod_id;
    uint  _pad_align0;
    ulong name_hash;
    ulong head_hashes[4];
    uchar head_arity;
    uchar var_mask;
    uchar ctx_count;
    uchar is_represent;
    uint  impl_start;
    ushort impl_len;
    ushort _pad0;
    uint  ctx_start;
};

struct InstanceCtx {
    uint  class_id;
    uchar arg_arity;
    uchar var_mask;
    uchar head_var_slot[4];
    ushort _pad0;
    uint  _pad_align0;
    ulong class_hash;
    ulong arg_hashes[4];
};

struct DictGoalQuery {
    uint  class_id;
    uchar arity;
    uchar _pad[3];
    ulong arg_hashes[4];
};

struct DictResolveOut {
    uint inst_id;
    uint status;
};

struct DictGpuParams {
    uint num_queries;
    uint num_classes;
    uint num_ctxs;
    uint table_mask;
};

constant uint DICT_STATUS_SOLVED      = 1u;
constant uint DICT_STATUS_NO_INSTANCE = 2u;
constant uint DICT_STATUS_CYCLE       = 3u;
constant uint DICT_STATUS_DEPTH_LIMIT = 4u;

constant uint TBL_EMPTY   = 0u;
constant uint TBL_WRITING = 1u;
constant uint TBL_READY   = 2u;

constant uint MAX_STACK_DEPTH = 32u;

inline ulong2 hash_goal(uint class_id, uchar arity, thread const ulong args[4]) {
    ulong lo = ulong(class_id) * 0x9e3779b97f4a7c15ULL ^ ulong(arity);
    ulong hi = (ulong(class_id) ^ 0xbf58476d1ce4e5b9ULL) * 0x94d049bb133111ebULL;
    uint n = min(uint(arity), 4u);
    for (uint i = 0u; i < n; ++i) {
        ulong a = args[i];
        lo = (lo ^ a) * 1099511628211ULL;
        hi = (((hi << 13) | (hi >> 51)) ^ (a * 0x9e3779b97f4a7c15ULL)) * 0xbf58476d1ce4e5b9ULL;
    }
    lo ^= (lo >> 33);
    hi ^= (hi >> 31);
    return ulong2(lo, hi);
}

inline int match_csr_instance(
    device const uint* offsets,
    device const InstanceInfo* csr_insts,
    uint num_classes,
    uint cid,
    uchar arity,
    thread const ulong qargs[4]
) {
    if (cid >= num_classes) return -1;
    uint s = offsets[cid];
    uint e = offsets[cid + 1u];
    int best_idx = -1;
    int best_spec = -1;
    for (uint idx = s; idx < e; ++idx) {
        InstanceInfo inst = csr_insts[idx];
        if (inst.head_arity != arity && inst.head_arity != 0u) continue;
        uint n = min(min(uint(inst.head_arity), uint(arity)), 4u);
        uint active = ((1u << n) - 1u) & (~uint(inst.var_mask));
        bool ok = true;
        int spec = 0;
        for (uint i = 0u; i < n; ++i) {
            if ((active & (1u << i)) != 0u) {
                if (inst.head_hashes[i] != qargs[i]) {
                    ok = false;
                    break;
                }
                spec += 1;
            }
        }
        if (ok && spec > best_spec) {
            best_spec = spec;
            best_idx = int(idx);
        }
    }
    return best_idx;
}

inline bool gpu_table_lookup(
    device const atomic_uint* tbl_state,
    device const ulong2* tbl_keys,
    device const DictResolveOut* tbl_vals,
    uint table_mask,
    ulong2 key,
    thread DictResolveOut& out
) {
    uint slot = uint(key.x) & table_mask;
    for (uint probe = 0u; probe < 16u; ++probe) {
        uint st = atomic_load_explicit(&tbl_state[slot], memory_order_relaxed);
        if (st == TBL_EMPTY) return false;
        if (st == TBL_READY) {
            ulong2 k = tbl_keys[slot];
            if (k.x == key.x && k.y == key.y) {
                out = tbl_vals[slot];
                return true;
            }
        }
        slot = (slot + 1u) & table_mask;
    }
    return false;
}

inline void gpu_table_insert(
    device atomic_uint* tbl_state,
    device ulong2* tbl_keys,
    device DictResolveOut* tbl_vals,
    uint table_mask,
    ulong2 key,
    DictResolveOut val
) {
    uint slot = uint(key.x) & table_mask;
    for (uint probe = 0u; probe < 16u; ++probe) {
        uint expected = TBL_EMPTY;
        if (atomic_compare_exchange_weak_explicit(
                &tbl_state[slot], &expected, TBL_WRITING,
                memory_order_relaxed, memory_order_relaxed)) {
            tbl_keys[slot] = key;
            tbl_vals[slot] = val;
            atomic_store_explicit(&tbl_state[slot], TBL_READY, memory_order_relaxed);
            return;
        }
        if (expected == TBL_READY) {
            ulong2 k = tbl_keys[slot];
            if (k.x == key.x && k.y == key.y) return;
        }
        slot = (slot + 1u) & table_mask;
    }
}

struct Frame {
    uint  class_id;
    uchar arity;
    uint  inst_id;
    uint  ctx_idx;
    uint  ctx_end;
    ulong args[4];
    ulong2 key;
};

// GPU Kernel: Massively parallel tabled typeclass resolution with active-stack cycle
// detection and lock-free shared device-memory memoization table.
kernel void dict_resolve_tabled_batch(
    constant DictGpuParams&       params      [[buffer(0)]],
    device const uint*            offsets     [[buffer(1)]],
    device const InstanceInfo*    csr_insts   [[buffer(2)]],
    device const InstanceCtx*     inst_ctxs   [[buffer(3)]],
    device const DictGoalQuery*   queries     [[buffer(4)]],
    device DictResolveOut*        outputs     [[buffer(5)]],
    device atomic_uint*           tbl_state   [[buffer(6)]],
    device ulong2*                tbl_keys    [[buffer(7)]],
    device DictResolveOut*        tbl_vals    [[buffer(8)]],
    uint                          gid         [[thread_position_in_grid]]
) {
    if (gid >= params.num_queries) return;

    DictGoalQuery root = queries[gid];
    ulong root_args[4];
    for (uint i = 0u; i < 4u; ++i) root_args[i] = root.arg_hashes[i];

    // Fast path: check shared GPU table first
    ulong2 root_key = hash_goal(root.class_id, root.arity, root_args);
    DictResolveOut cached;
    if (gpu_table_lookup(tbl_state, tbl_keys, tbl_vals, params.table_mask, root_key, cached)) {
        outputs[gid] = cached;
        return;
    }

    Frame stack[MAX_STACK_DEPTH];
    uint sp = 0u;

    int root_idx = match_csr_instance(offsets, csr_insts, params.num_classes, root.class_id, root.arity, root_args);
    if (root_idx < 0) {
        DictResolveOut miss = { 0xFFFFFFFFu, DICT_STATUS_NO_INSTANCE };
        gpu_table_insert(tbl_state, tbl_keys, tbl_vals, params.table_mask, root_key, miss);
        outputs[gid] = miss;
        return;
    }
    InstanceInfo rinst = csr_insts[uint(root_idx)];
    stack[0].class_id = root.class_id;
    stack[0].arity    = root.arity;
    stack[0].inst_id  = rinst.inst_id;
    stack[0].ctx_idx  = rinst.ctx_start;
    stack[0].ctx_end  = min(rinst.ctx_start + uint(rinst.ctx_count), params.num_ctxs);
    for (uint i = 0u; i < 4u; ++i) stack[0].args[i] = root_args[i];
    stack[0].key      = root_key;
    sp = 1u;

    DictResolveOut final_out = { rinst.inst_id, DICT_STATUS_SOLVED };

    while (sp > 0u) {
        thread Frame& cur = stack[sp - 1u];
        if (cur.ctx_idx >= cur.ctx_end) {
            DictResolveOut solved = { cur.inst_id, DICT_STATUS_SOLVED };
            gpu_table_insert(tbl_state, tbl_keys, tbl_vals, params.table_mask, cur.key, solved);
            final_out = solved;
            sp -= 1u;
            continue;
        }

        InstanceCtx ctx = inst_ctxs[cur.ctx_idx];
        cur.ctx_idx += 1u;

        if (ctx.class_id == 0xFFFFFFFFu) {
            final_out = { 0xFFFFFFFFu, DICT_STATUS_NO_INSTANCE };
            break;
        }

        ulong sub_args[4];
        for (uint i = 0u; i < 4u; ++i) sub_args[i] = ctx.arg_hashes[i];
        uint an = min(uint(ctx.arg_arity), 4u);
        for (uint i = 0u; i < an; ++i) {
            if ((ctx.var_mask & (1u << i)) != 0u) {
                uchar slot = ctx.head_var_slot[i];
                if (slot < 4u) sub_args[i] = cur.args[slot];
            }
        }

        ulong2 sub_key = hash_goal(ctx.class_id, ctx.arg_arity, sub_args);

        // Active-stack cycle detection (`A -> B -> A`)
        bool cycle = false;
        for (uint k = 0u; k < sp; ++k) {
            if (stack[k].key.x == sub_key.x && stack[k].key.y == sub_key.y) {
                cycle = true;
                break;
            }
        }
        if (cycle) {
            final_out = { 0xFFFFFFFFu, DICT_STATUS_CYCLE };
            break;
        }

        // Shared GPU table probe
        DictResolveOut hit;
        if (gpu_table_lookup(tbl_state, tbl_keys, tbl_vals, params.table_mask, sub_key, hit)) {
            if (hit.status != DICT_STATUS_SOLVED) {
                final_out = hit;
                break;
            }
            continue;
        }

        if (sp >= MAX_STACK_DEPTH) {
            final_out = { 0xFFFFFFFFu, DICT_STATUS_DEPTH_LIMIT };
            break;
        }

        int sub_idx = match_csr_instance(offsets, csr_insts, params.num_classes, ctx.class_id, ctx.arg_arity, sub_args);
        if (sub_idx < 0) {
            DictResolveOut miss = { 0xFFFFFFFFu, DICT_STATUS_NO_INSTANCE };
            gpu_table_insert(tbl_state, tbl_keys, tbl_vals, params.table_mask, sub_key, miss);
            final_out = miss;
            break;
        }

        InstanceInfo sinst = csr_insts[uint(sub_idx)];
        stack[sp].class_id = ctx.class_id;
        stack[sp].arity    = ctx.arg_arity;
        stack[sp].inst_id  = sinst.inst_id;
        stack[sp].ctx_idx  = sinst.ctx_start;
        stack[sp].ctx_end  = min(sinst.ctx_start + uint(sinst.ctx_count), params.num_ctxs);
        for (uint i = 0u; i < 4u; ++i) stack[sp].args[i] = sub_args[i];
        stack[sp].key      = sub_key;
        sp += 1u;
    }

    if (final_out.status != DICT_STATUS_CYCLE) {
        gpu_table_insert(tbl_state, tbl_keys, tbl_vals, params.table_mask, root_key, final_out);
    }
    outputs[gid] = final_out;
}
