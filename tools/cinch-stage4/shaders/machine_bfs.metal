#include <metal_stdlib>
using namespace metal;

// Flat 64-byte (8 x i64) cache-line-aligned state tuple in Unified Memory.
constant uint MAX_FIELDS = 8;
constant uint MAX_STACK  = 32;
constant uint MAX_LOCALS = 16;

// Bytecode opcodes (matching tools/cinch-stage4/src/gpu_bfs.rs)
constant uint OP_PUSH_CONST  = 1;
constant uint OP_LOAD_FIELD  = 2;
constant uint OP_LOAD_LOCAL  = 3;
constant uint OP_STORE_LOCAL = 4;
constant uint OP_ADD         = 5;
constant uint OP_SUB         = 6;
constant uint OP_MUL         = 7;
constant uint OP_DIV         = 8;
constant uint OP_MOD         = 9;
constant uint OP_NEG         = 10;
constant uint OP_BIT_AND     = 11;
constant uint OP_BIT_OR      = 12;
constant uint OP_BIT_XOR     = 13;
constant uint OP_SHL         = 14;
constant uint OP_SHR         = 15;
constant uint OP_EQ          = 16;
constant uint OP_NEQ         = 17;
constant uint OP_LT          = 18;
constant uint OP_LE          = 19;
constant uint OP_GT          = 20;
constant uint OP_GE          = 21;
constant uint OP_AND         = 22;
constant uint OP_OR          = 23;
constant uint OP_NOT         = 24;
constant uint OP_JMP_IF_ZERO = 25;
constant uint OP_JMP         = 26;
constant uint OP_EMIT_FIELD  = 27;
constant uint OP_RET_STATE   = 28;
constant uint OP_RET_BOOL    = 29;

struct GpuBcInst {
    uint op;
    uint arg0;
    int64_t imm;
};

struct GpuState {
    int64_t f[MAX_FIELDS];
};

struct GpuProgRange {
    uint start;
    uint len;
};

struct BfsParams {
    uint frontier_count;
    uint num_fields;
    uint num_actions;
    uint num_invs;
    uint table_mask;       // power-of-2 - 1
    uint max_frontier_out;
    uint _pad0;
    uint _pad1;
};

struct BfsCounters {
    atomic_uint out_count;
    atomic_uint transitions;
    atomic_uint violations;
    atomic_uint overflowed;
    atomic_uint cex_recorded;
    uint _pad0;
    int64_t cex_fields[MAX_FIELDS];
};

inline uint64_t hash_state(thread const GpuState& st, uint num_fields) {
    uint64_t h = 14695981039346656037ULL;
    for (uint i = 0; i < num_fields && i < MAX_FIELDS; ++i) {
        uint64_t v = as_type<uint64_t>(st.f[i]);
        h ^= (v & 0xFFFFFFFFULL);
        h *= 1099511628211ULL;
        h ^= (v >> 32);
        h *= 1099511628211ULL;
    }
    // Non-zero tag (0 = empty, 1 = reserved)
    if (h < 2ULL) h += 2ULL;
    return h;
}

inline bool eval_bc(
    device const GpuBcInst* bc,
    uint start,
    uint len,
    thread const GpuState& in_st,
    uint num_fields,
    thread GpuState& out_st,
    thread int64_t& out_scalar
) {
    int64_t stack[MAX_STACK];
    int64_t locals[MAX_LOCALS];
    uint sp = 0;
    for (uint i = 0; i < MAX_LOCALS; ++i) locals[i] = 0;
    out_st = in_st;

    uint pc = 0;
    uint steps = 0;
    while (pc < len && steps < 4096) {
        ++steps;
        GpuBcInst ins = bc[start + pc];
        ++pc;
        switch (ins.op) {
            case OP_PUSH_CONST:
                if (sp < MAX_STACK) stack[sp++] = ins.imm;
                break;
            case OP_LOAD_FIELD:
                if (sp < MAX_STACK) {
                    stack[sp++] = (ins.arg0 < num_fields && ins.arg0 < MAX_FIELDS) ? in_st.f[ins.arg0] : 0;
                }
                break;
            case OP_LOAD_LOCAL:
                if (sp < MAX_STACK) {
                    stack[sp++] = (ins.arg0 < MAX_LOCALS) ? locals[ins.arg0] : 0;
                }
                break;
            case OP_STORE_LOCAL:
                if (sp > 0) {
                    int64_t v = stack[--sp];
                    if (ins.arg0 < MAX_LOCALS) locals[ins.arg0] = v;
                }
                break;
            case OP_ADD: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] += b; } break;
            case OP_SUB: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] -= b; } break;
            case OP_MUL: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] *= b; } break;
            case OP_DIV: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (b != 0) ? (stack[sp - 1] / b) : 0; } break;
            case OP_MOD: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (b != 0) ? (stack[sp - 1] % b) : 0; } break;
            case OP_NEG: if (sp >= 1) { stack[sp - 1] = -stack[sp - 1]; } break;
            case OP_BIT_AND: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] &= b; } break;
            case OP_BIT_OR:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] |= b; } break;
            case OP_BIT_XOR: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] ^= b; } break;
            case OP_SHL: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] <<= (b & 63); } break;
            case OP_SHR: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = int64_t(uint64_t(stack[sp - 1]) >> (b & 63)); } break;
            case OP_EQ:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] == b) ? 1 : 0; } break;
            case OP_NEQ: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] != b) ? 1 : 0; } break;
            case OP_LT:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] <  b) ? 1 : 0; } break;
            case OP_LE:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] <= b) ? 1 : 0; } break;
            case OP_GT:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] >  b) ? 1 : 0; } break;
            case OP_GE:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] >= b) ? 1 : 0; } break;
            case OP_AND: if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] != 0 && b != 0) ? 1 : 0; } break;
            case OP_OR:  if (sp >= 2) { int64_t b = stack[--sp]; stack[sp - 1] = (stack[sp - 1] != 0 || b != 0) ? 1 : 0; } break;
            case OP_NOT: if (sp >= 1) { stack[sp - 1] = (stack[sp - 1] == 0) ? 1 : 0; } break;
            case OP_JMP_IF_ZERO:
                if (sp > 0) {
                    int64_t c = stack[--sp];
                    if (c == 0) pc = ins.arg0;
                }
                break;
            case OP_JMP:
                pc = ins.arg0;
                break;
            case OP_EMIT_FIELD:
                if (sp > 0) {
                    int64_t v = stack[--sp];
                    if (ins.arg0 < MAX_FIELDS) out_st.f[ins.arg0] = v;
                }
                break;
            case OP_RET_STATE:
                if (num_fields == 1 && sp > 0) {
                    out_st.f[0] = stack[--sp];
                }
                out_scalar = out_st.f[0];
                return true;
            case OP_RET_BOOL:
                out_scalar = (sp > 0) ? stack[--sp] : 0;
                return true;
            default:
                return false;
        }
    }
    out_scalar = (sp > 0) ? stack[sp - 1] : 0;
    return true;
}

// Kernel 1: Evaluate all invariants on every state in `frontier_in` in parallel.
kernel void bfs_check_invariants(
    device const GpuBcInst*    bc          [[buffer(0)]],
    device const GpuProgRange* inv_ranges  [[buffer(1)]],
    device const GpuState*     frontier_in [[buffer(2)]],
    constant BfsParams&        params      [[buffer(3)]],
    device BfsCounters*        counters    [[buffer(4)]],
    uint tid [[thread_position_in_grid]]
) {
    if (tid >= params.frontier_count) return;
    GpuState st = frontier_in[tid];
    GpuState dummy;
    for (uint ii = 0; ii < params.num_invs; ++ii) {
        GpuProgRange r = inv_ranges[ii];
        int64_t ok = 1;
        eval_bc(bc, r.start, r.len, st, params.num_fields, dummy, ok);
        if (ok == 0) {
            atomic_fetch_add_explicit(&counters->violations, 1, memory_order_relaxed);
            uint prev = atomic_exchange_explicit(&counters->cex_recorded, 1, memory_order_relaxed);
            if (prev == 0) {
                for (uint k = 0; k < MAX_FIELDS; ++k) {
                    counters->cex_fields[k] = st.f[k];
                }
            }
        }
    }
}

// Kernel 2: Expand every `(state, action)` pair in parallel and emit candidate successors
// into `frontier_out` (`candidates` buffer — deduplicated deterministically across threads!).
kernel void bfs_expand_actions(
    device const GpuBcInst*    bc          [[buffer(0)]],
    device const GpuProgRange* act_ranges  [[buffer(1)]],
    device const GpuState*     frontier_in [[buffer(2)]],
    device GpuState*           candidates  [[buffer(3)]],
    device uint64_t*           cand_hashes [[buffer(4)]],
    constant BfsParams&        params      [[buffer(5)]],
    device BfsCounters*        counters    [[buffer(6)]],
    uint tid [[thread_position_in_grid]]
) {
    uint total = params.frontier_count * params.num_actions;
    if (tid >= total) return;
    uint s_idx = tid / params.num_actions;
    uint a_idx = tid % params.num_actions;
    GpuState st = frontier_in[s_idx];
    GpuProgRange r = act_ranges[a_idx];
    GpuState nxt;
    int64_t scalar = 0;
    eval_bc(bc, r.start, r.len, st, params.num_fields, nxt, scalar);
    atomic_fetch_add_explicit(&counters->transitions, 1, memory_order_relaxed);
    if (tid < params.max_frontier_out) {
        candidates[tid] = nxt;
        cand_hashes[tid] = hash_state(nxt, params.num_fields);
    } else {
        atomic_store_explicit(&counters->overflowed, 1, memory_order_relaxed);
    }
}
