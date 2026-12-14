#include <metal_stdlib>
using namespace metal;

// Exact 1-byte token tags aligned with `compiler/cinch/parse/token-soa.cinch`.
constant uchar TOK_VAR        = 0;
constant uchar TOK_CON        = 1;
constant uchar TOK_OP         = 2;
constant uchar TOK_INT        = 3;
constant uchar TOK_FLOAT      = 4;
constant uchar TOK_STR        = 5;
constant uchar TOK_CHAR       = 6;
constant uchar TOK_WORD       = 7;
constant uchar TOK_PUNCT      = 8;
constant uchar TOK_ATTR       = 9;
constant uchar TOK_INNER_ATTR = 10;
constant uchar TOK_COLON      = 11;
constant uchar TOK_QUAL_SLASH = 12;
constant uchar TOK_PROJ_DOT   = 13;
constant uchar TOK_OPTIC_DOT  = 14;
constant uchar TOK_LARROW_OPT = 15;
constant uchar TOK_PRIM_FRAG  = 16;
constant uchar TOK_TICK_NAME  = 17;
constant uchar TOK_TICK_TYPE  = 18;
constant uchar TOK_EOF        = 19;

// Token flags
constant uchar FLAG_LINE_START  = 1;
constant uchar FLAG_COL0        = 2;
constant uchar FLAG_OPEN_DELIM  = 4;
constant uchar FLAG_CLOSE_DELIM = 8;

struct SliceDesc {
    uint start_off;
    uint end_off;
    uint mod_id;
    uint flags;
};

struct ModuleSpan {
    uint slice_start;
    uint slice_count;
    uint mod_id;
    uint pad;
};

struct DeclEntry {
    uint mod_id;
    uint tok_start;
    uint tok_len;
    uint decl_kind;
    ulong content_hash;
};

constant ulong FNV_OFFSET = 14695981039346656037ULL;
constant ulong FNV_PRIME  = 1099511628211ULL;

inline bool is_alpha_lower(uchar c) { return (c >= 'a' && c <= 'z') || c == '_'; }
inline bool is_alpha_upper(uchar c) { return (c >= 'A' && c <= 'Z'); }
inline bool is_digit(uchar c)       { return (c >= '0' && c <= '9'); }
inline bool is_hex(uchar c)         { return is_digit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'); }
inline bool is_ident_cont(uchar c)  { return is_alpha_lower(c) || is_alpha_upper(c) || is_digit(c) || c == '\''; }

inline bool is_op_char(uchar c) {
    switch (c) {
        case '!': case '$': case '%': case '&': case '*': case '+':
        case '-': case '.': case '/': case '<': case '=': case '>':
        case '?': case '@': case '^': case '|': case '~': case ':':
            return true;
        default:
            return false;
    }
}

inline bool is_punct_char(uchar c) {
    return c == '(' || c == ')' || c == '[' || c == ']' || c == '{' || c == '}'
        || c == ',' || c == ';' || c == '\\';
}

inline bool is_keyword_bytes(device const uchar* src, uint start, uint len) {
    if (len < 2 || len > 9) return false;
    uchar c0 = src[start];
    uchar c1 = src[start + 1];
    if (len == 2) {
        return (c0 == 'i' && (c1 == 'f' || c1 == 'n'))
            || (c0 == 'o' && c1 == 'f')
            || (c0 == 'd' && c1 == 'o')
            || (c0 == 'a' && c1 == 's');
    }
    if (len == 3) {
        uchar c2 = src[start + 2];
        return (c0 == 'l' && c1 == 'e' && c2 == 't')
            || (c0 == 'l' && c1 == 'a' && c2 == 'w')
            || (c0 == 'v' && c1 == 'i' && c2 == 'a');
    }
    if (len == 4) {
        uchar c2 = src[start + 2], c3 = src[start + 3];
        return (c0 == 'd' && c1 == 'a' && c2 == 't' && c3 == 'a')
            || (c0 == 'c' && c1 == 'a' && c2 == 's' && c3 == 'e')
            || (c0 == 't' && c1 == 'h' && c2 == 'e' && c3 == 'n')
            || (c0 == 'e' && c1 == 'l' && c2 == 's' && c3 == 'e')
            || (c0 == 'w' && c1 == 'i' && c2 == 't' && c3 == 'h')
            || (c0 == 't' && c1 == 'y' && c2 == 'p' && c3 == 'e')
            || (c0 == 's' && c1 == 'p' && c2 == 'e' && c3 == 'c')
            || (c0 == 'p' && c1 == 'r' && c2 == 'i' && c3 == 'm')
            || (c0 == 'p' && c1 == 'r' && c2 == 'o' && c3 == 'p')
            || (c0 == 'm' && c1 == 'e' && c2 == 't' && c3 == 'a')
            || (c0 == 'r' && c1 == 'u' && c2 == 'l' && c3 == 'e')
            || (c0 == 'e' && c1 == 'm' && c2 == 'i' && c3 == 't');
    }
    if (len == 5) {
        uchar c2 = src[start + 2], c3 = src[start + 3], c4 = src[start + 4];
        return (c0 == 'w' && c1 == 'h' && c2 == 'e' && c3 == 'r' && c4 == 'e')
            || (c0 == 'p' && c1 == 'r' && c2 == 'o' && c3 == 'o' && c4 == 'f')
            || (c0 == 'c' && c1 == 'o' && c2 == 'r' && c3 == 'e' && c4 == 'c')
            || (c0 == 's' && c1 == 't' && c2 == 'a' && c3 == 'g' && c4 == 'e')
            || (c0 == 'm' && c1 == 'a' && c2 == 'c' && c3 == 'r' && c4 == 'o')
            || (c0 == 'i' && c1 == 'n' && c2 == 'f' && c3 == 'i' && c4 == 'x')
            || (c0 == 'u' && c1 == 's' && c2 == 'i' && c3 == 'n' && c4 == 'g');
    }
    if (len == 6) {
        uchar c2 = src[start + 2], c3 = src[start + 3], c4 = src[start + 4], c5 = src[start + 5];
        return (c0 == 'i' && c1 == 'm' && c2 == 'p' && c3 == 'o' && c4 == 'r' && c5 == 't')
            || (c0 == 'e' && c1 == 'x' && c2 == 'p' && c3 == 'o' && c4 == 'r' && c5 == 't')
            || (c0 == 'f' && c1 == 'o' && c2 == 'r' && c3 == 'a' && c4 == 'l' && c5 == 'l')
            || (c0 == 'e' && c1 == 'x' && c2 == 'i' && c3 == 's' && c4 == 't' && c5 == 's')
            || (c0 == 'e' && c1 == 'f' && c2 == 'f' && c3 == 'e' && c4 == 'c' && c5 == 't')
            || (c0 == 'h' && c1 == 'a' && c2 == 'n' && c3 == 'd' && c4 == 'l' && c5 == 'e')
            || (c0 == 'r' && c1 == 'e' && c2 == 'c' && c3 == 'o' && c4 == 'r' && c5 == 'd')
            || (c0 == 'c' && c1 == 'o' && c2 == 'd' && c3 == 'a' && c4 == 't' && c5 == 'a')
            || (c0 == 'f' && c1 == 'a' && c2 == 'm' && c3 == 'i' && c4 == 'l' && c5 == 'y')
            || (c0 == 'r' && c1 == 'e' && c2 == 'f' && c3 == 'i' && c4 == 'n' && c5 == 'e')
            || (c0 == 'o' && c1 == 'p' && c2 == 'a' && c3 == 'q' && c4 == 'u' && c5 == 'e')
            || (c0 == 's' && c1 == 't' && c2 == 'a' && c3 == 't' && c4 == 'i' && c5 == 'c')
            || (c0 == 'm' && c1 == 'o' && c2 == 'd' && c3 == 'u' && c4 == 'l' && c5 == 'e')
            || (c0 == 'h' && c1 == 'i' && c2 == 'd' && c3 == 'i' && c4 == 'n' && c5 == 'g')
            || (c0 == 'i' && c1 == 'n' && c2 == 'f' && c3 == 'i' && c4 == 'x' && (c5 == 'l' || c5 == 'r'));
    }
    if (len == 7) {
        uchar c2 = src[start + 2], c3 = src[start + 3], c4 = src[start + 4], c5 = src[start + 5], c6 = src[start + 6];
        return (c0 == 'f' && c1 == 'o' && c2 == 'r' && c3 == 'e' && c4 == 'i' && c5 == 'g' && c6 == 'n')
            || (c0 == 'r' && c1 == 'e' && c2 == 'w' && c3 == 'r' && c4 == 'i' && c5 == 't' && c6 == 'e')
            || (c0 == 'm' && c1 == 'a' && c2 == 'c' && c3 == 'h' && c4 == 'i' && c5 == 'n' && c6 == 'e')
            || (c0 == 'r' && c1 == 'e' && c2 == 'f' && c3 == 'i' && c4 == 'n' && c5 == 'e' && c6 == 's');
    }
    if (len == 8) {
        uchar c2 = src[start + 2], c3 = src[start + 3], c4 = src[start + 4], c5 = src[start + 5], c6 = src[start + 6], c7 = src[start + 7];
        return (c0 == 'i' && c1 == 'n' && c2 == 's' && c3 == 't' && c4 == 'a' && c5 == 'n' && c6 == 'c' && c7 == 'e')
            || (c0 == 'c' && c1 == 'o' && c2 == 'n' && c3 == 't' && c4 == 'r' && c5 == 'a' && c6 == 'c' && c7 == 't')
            || (c0 == 'g' && c1 == 'e' && c2 == 'n' && c3 == 'e' && c4 == 'r' && c5 == 'a' && c6 == 't' && c7 == 'e');
    }
    if (len == 9) {
        uchar c2 = src[start + 2], c3 = src[start + 3], c4 = src[start + 4], c5 = src[start + 5], c6 = src[start + 6], c7 = src[start + 7], c8 = src[start + 8];
        return (c0 == 's' && c1 == 'i' && c2 == 'g' && c3 == 'n' && c4 == 'a' && c5 == 't' && c6 == 'u' && c7 == 'r' && c8 == 'e');
    }
    return false;
}

constant uint SLICE_FLAG_MIDLINE     = 0x80000000u;
constant uint SLICE_FLAG_CPU_OUTLIER = 0x40000000u;

struct OutlierSliceInfo {
    uint tok_offset;
    uint tok_count;
    int  net_delta;
    uint pad;
};

struct OutlierToken {
    ulong hash;
    uint  off;
    ushort col;
    ushort len;
    uchar kind;
    uchar flags;
    ushort pad;
};

template <bool EMIT>
inline uint scan_slice_impl(
    device const uchar* src,
    uint start,
    uint end,
    uint slice_flags,
    uint out_base,
    device uchar* out_kind,
    device uchar* out_flags,
    device ushort* out_col,
    device ushort* out_len,
    device uint* out_off,
    device ulong* out_hash,
    thread int& net_delim_delta
) {
    uint pos = start;
    bool midline = (slice_flags & SLICE_FLAG_MIDLINE) != 0;
    uint col = midline ? (slice_flags & 0x3fffffffu) : 0u;
    bool line_start = !midline;
    uint count = 0;
    int delta = 0;

    while (pos < end) {
        uchar c = src[pos];

        if (c == ' ' || c == '\t' || c == '\r') {
            pos++;
            col++;
            continue;
        }
        if (c == '\n') {
            pos++;
            col = 0;
            line_start = true;
            continue;
        }

        if (c == '-' && pos + 1 < end && src[pos + 1] == '-') {
            pos += 2;
            while (pos < end && src[pos] != '\n') pos++;
            continue;
        }

        if (c == '{' && pos + 1 < end && src[pos + 1] == '-') {
            pos += 2;
            col += 2;
            uint depth = 1;
            while (pos < end && depth > 0) {
                uchar bc = src[pos];
                if (bc == '\n') {
                    pos++;
                    col = 0;
                    line_start = true;
                } else if (bc == '{' && pos + 1 < end && src[pos + 1] == '-') {
                    depth++;
                    pos += 2;
                    col += 2;
                } else if (bc == '-' && pos + 1 < end && src[pos + 1] == '}') {
                    depth--;
                    pos += 2;
                    col += 2;
                } else {
                    pos++;
                    col++;
                }
            }
            continue;
        }

        uint tok_start = pos;
        uint tok_col = col;
        uchar flags = 0;
        if (line_start) {
            flags |= FLAG_LINE_START;
            if (tok_col == 0) flags |= FLAG_COL0;
            line_start = false;
        }

        uchar kind = TOK_PUNCT;
        ulong h = FNV_OFFSET;

        if (is_alpha_lower(c)) {
            kind = TOK_VAR;
            while (pos < end) {
                uchar ch = src[pos];
                if (is_ident_cont(ch)) {
                    if (EMIT) h = (h ^ (ulong)ch) * FNV_PRIME;
                    pos++;
                } else if (ch == '-' && pos + 1 < end && (is_alpha_lower(src[pos + 1]) || is_digit(src[pos + 1]))) {
                    if (EMIT) h = (h ^ (ulong)ch) * FNV_PRIME;
                    pos++;
                } else {
                    break;
                }
            }
            if (EMIT) {
                uint tlen = pos - tok_start;
                if (is_keyword_bytes(src, tok_start, tlen)) kind = TOK_WORD;
            }
        } else if (is_alpha_upper(c)) {
            kind = TOK_CON;
            while (pos < end) {
                uchar ch = src[pos];
                if (is_ident_cont(ch)) {
                    if (EMIT) h = (h ^ (ulong)ch) * FNV_PRIME;
                    pos++;
                } else {
                    break;
                }
            }
        } else if (is_digit(c)) {
            kind = TOK_INT;
            if (c == '0' && pos + 1 < end && (src[pos + 1] == 'x' || src[pos + 1] == 'X' || src[pos + 1] == 'b' || src[pos + 1] == 'B')) {
                if (EMIT) {
                    h = (h ^ (ulong)c) * FNV_PRIME;
                    h = (h ^ (ulong)src[pos + 1]) * FNV_PRIME;
                }
                pos += 2;
                while (pos < end && (is_hex(src[pos]) || src[pos] == '_')) {
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                }
            } else {
                while (pos < end && (is_digit(src[pos]) || src[pos] == '_')) {
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                }
                if (pos + 1 < end && src[pos] == '.' && is_digit(src[pos + 1])) {
                    kind = TOK_FLOAT;
                    if (EMIT) h = (h ^ (ulong)'.') * FNV_PRIME;
                    pos++;
                    while (pos < end && (is_digit(src[pos]) || src[pos] == '_')) {
                        if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                        pos++;
                    }
                }
                if (pos < end && (src[pos] == 'e' || src[pos] == 'E')) {
                    kind = TOK_FLOAT;
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                    if (pos < end && (src[pos] == '+' || src[pos] == '-')) {
                        if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                        pos++;
                    }
                    while (pos < end && (is_digit(src[pos]) || src[pos] == '_')) {
                        if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                        pos++;
                    }
                }
            }
        } else if (c == '"') {
            kind = TOK_STR;
            pos++;
            while (pos < end) {
                uchar ch = src[pos];
                if (ch == '\\' && pos + 1 < end) {
                    if (EMIT) {
                        h = (h ^ (ulong)ch) * FNV_PRIME;
                        h = (h ^ (ulong)src[pos + 1]) * FNV_PRIME;
                    }
                    pos += 2;
                } else if (ch == '"') {
                    pos++;
                    break;
                } else if (ch == '\n') {
                    break;
                } else {
                    if (EMIT) h = (h ^ (ulong)ch) * FNV_PRIME;
                    pos++;
                }
            }
        } else if (c == '\'') {
            if (pos + 2 < end && src[pos + 1] == '\\') {
                kind = TOK_CHAR;
                pos += 2;
                while (pos < end && src[pos] != '\'' && src[pos] != '\n') {
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                }
                if (pos < end && src[pos] == '\'') pos++;
            } else if (pos + 2 < end && src[pos + 2] == '\'') {
                kind = TOK_CHAR;
                if (EMIT) h = (h ^ (ulong)src[pos + 1]) * FNV_PRIME;
                pos += 3;
            } else {
                kind = TOK_TICK_NAME;
                pos++;
                while (pos < end && (is_ident_cont(src[pos]) || src[pos] == '-')) {
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                }
            }
        } else if (c == '#') {
            if (pos + 2 < end && src[pos + 1] == '!' && src[pos + 2] == '[') {
                kind = TOK_INNER_ATTR;
                flags |= FLAG_OPEN_DELIM;
                delta++;
                pos += 3;
                if (EMIT) {
                    h = (h ^ (ulong)'#') * FNV_PRIME;
                    h = (h ^ (ulong)'!') * FNV_PRIME;
                    h = (h ^ (ulong)'[') * FNV_PRIME;
                }
            } else if (pos + 1 < end && src[pos + 1] == '[') {
                kind = TOK_ATTR;
                flags |= FLAG_OPEN_DELIM;
                delta++;
                pos += 2;
                if (EMIT) {
                    h = (h ^ (ulong)'#') * FNV_PRIME;
                    h = (h ^ (ulong)'[') * FNV_PRIME;
                }
            } else {
                kind = TOK_OP;
                pos++;
                if (EMIT) h = (h ^ (ulong)'#') * FNV_PRIME;
            }
        } else if (is_punct_char(c)) {
            kind = TOK_PUNCT;
            if (c == '(' || c == '[' || c == '{') { flags |= FLAG_OPEN_DELIM; delta++; }
            if (c == ')' || c == ']' || c == '}') { flags |= FLAG_CLOSE_DELIM; delta--; }
            if (c == '[' && pos + 1 < end && src[pos + 1] == '|') {
                if (EMIT) {
                    h = (h ^ (ulong)'[') * FNV_PRIME;
                    h = (h ^ (ulong)'|') * FNV_PRIME;
                }
                pos += 2;
            } else {
                if (EMIT) h = (h ^ (ulong)c) * FNV_PRIME;
                pos++;
            }
        } else if (is_op_char(c)) {
            if (c == '|' && pos + 1 < end && src[pos + 1] == ']') {
                kind = TOK_PUNCT;
                flags |= FLAG_CLOSE_DELIM;
                delta--;
                if (EMIT) {
                    h = (h ^ (ulong)'|') * FNV_PRIME;
                    h = (h ^ (ulong)']') * FNV_PRIME;
                }
                pos += 2;
            } else if (c == ':' && (pos + 1 >= end || !is_op_char(src[pos + 1]))) {
                kind = TOK_COLON;
                if (EMIT) h = (h ^ (ulong)':') * FNV_PRIME;
                pos++;
            } else if (c == '/' && (pos + 1 >= end || !is_op_char(src[pos + 1]))) {
                kind = TOK_QUAL_SLASH;
                if (EMIT) h = (h ^ (ulong)'/') * FNV_PRIME;
                pos++;
            } else if (c == '.' && (pos + 1 >= end || !is_op_char(src[pos + 1]))) {
                kind = TOK_PROJ_DOT;
                if (EMIT) h = (h ^ (ulong)'.') * FNV_PRIME;
                pos++;
            } else {
                kind = TOK_OP;
                while (pos < end && is_op_char(src[pos])) {
                    if (src[pos] == '-' && pos + 1 < end && src[pos + 1] == '-') break;
                    if (EMIT) h = (h ^ (ulong)src[pos]) * FNV_PRIME;
                    pos++;
                }
            }
        } else {
            kind = TOK_PUNCT;
            if (EMIT) h = (h ^ (ulong)c) * FNV_PRIME;
            pos++;
        }

        uint tlen = pos - tok_start;
        col += tlen;

        if (EMIT) {
            uint idx = out_base + count;
            out_kind[idx]  = kind;
            out_flags[idx] = flags;
            out_col[idx]   = (ushort)min(tok_col, 65535u);
            out_len[idx]   = (ushort)min(tlen, 65535u);
            out_off[idx]   = tok_start;
            out_hash[idx]  = h;
        }
        count++;
    }
    net_delim_delta = delta;
    return count;
}

// Pass 1: Count exact tokens + net delimiter delta per slice (7,800+ parallel threads).
// Outliers (> 8 KiB, e.g. 207 KB generated string literals) are pre-lexed on CPU P-cores in < 0.1 ms!
kernel void lex_count_slices(
    device const uchar* src                 [[buffer(0)]],
    device const SliceDesc* slices          [[buffer(1)]],
    device uint* slice_counts               [[buffer(2)]],
    device int* slice_deltas                [[buffer(3)]],
    device const OutlierSliceInfo* outliers [[buffer(4)]],
    constant uint& num_slices               [[buffer(5)]],
    uint gid                                [[thread_position_in_grid]]
) {
    if (gid >= num_slices) return;
    SliceDesc s = slices[gid];
    if ((s.flags & SLICE_FLAG_CPU_OUTLIER) != 0) {
        uint oi = s.flags & 0x3fffffffu;
        slice_counts[gid] = outliers[oi].tok_count;
        slice_deltas[gid] = outliers[oi].net_delta;
        return;
    }
    int delta = 0;
    slice_counts[gid] = scan_slice_impl<false>(
        src, s.start_off, s.end_off, s.flags, 0,
        nullptr, nullptr, nullptr, nullptr, nullptr, nullptr,
        delta
    );
    slice_deltas[gid] = delta;
}

// Pass 2A: Block-level exclusive prefix sum (256 threads/group).
kernel void prefix_sum_blocks(
    device const uint* counts           [[buffer(0)]],
    device uint* offsets                [[buffer(1)]],
    device uint* block_totals           [[buffer(2)]],
    constant uint& num_items            [[buffer(3)]],
    uint gid                            [[thread_position_in_grid]],
    uint lid                            [[thread_position_in_threadgroup]],
    uint tgid                           [[threadgroup_position_in_grid]],
    uint simd_lane                      [[thread_index_in_simdgroup]],
    uint simd_id                        [[simdgroup_index_in_threadgroup]]
) {
    threadgroup uint simd_sums[8];
    uint val = (gid < num_items) ? counts[gid] : 0u;
    uint lane_excl = simd_prefix_exclusive_sum(val);
    if (simd_lane == 31) simd_sums[simd_id] = lane_excl + val;
    threadgroup_barrier(mem_flags::mem_threadgroup);

    if (simd_id == 0) {
        uint sg_val = (simd_lane < 8) ? simd_sums[simd_lane] : 0u;
        uint sg_excl = simd_prefix_exclusive_sum(sg_val);
        if (simd_lane < 8) simd_sums[simd_lane] = sg_excl;
        if (simd_lane == 7) block_totals[tgid] = sg_excl + sg_val;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    if (gid < num_items) offsets[gid] = lane_excl + simd_sums[simd_id];
}

// Pass 2B: Spine prefix sum over up to 256 blocks (65,536 items) + total_out[0].
kernel void prefix_sum_spine(
    device uint* block_totals           [[buffer(0)]],
    device uint* total_out              [[buffer(1)]],
    constant uint& num_blocks           [[buffer(2)]],
    uint lid                            [[thread_position_in_threadgroup]],
    uint simd_lane                      [[thread_index_in_simdgroup]],
    uint simd_id                        [[simdgroup_index_in_threadgroup]]
) {
    threadgroup uint simd_sums[8];
    uint val = (lid < num_blocks) ? block_totals[lid] : 0u;
    uint lane_excl = simd_prefix_exclusive_sum(val);
    if (simd_lane == 31) simd_sums[simd_id] = lane_excl + val;
    threadgroup_barrier(mem_flags::mem_threadgroup);

    if (simd_id == 0) {
        uint sg_val = (simd_lane < 8) ? simd_sums[simd_lane] : 0u;
        uint sg_excl = simd_prefix_exclusive_sum(sg_val);
        if (simd_lane < 8) simd_sums[simd_lane] = sg_excl;
        if (simd_lane == 7) total_out[0] = sg_excl + sg_val;
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);

    if (lid < num_blocks) block_totals[lid] = lane_excl + simd_sums[simd_id];
}

// Pass 2C: Add scanned block totals into each offset.
kernel void prefix_sum_add(
    device uint* offsets                [[buffer(0)]],
    device const uint* block_totals     [[buffer(1)]],
    constant uint& num_items            [[buffer(2)]],
    uint gid                            [[thread_position_in_grid]],
    uint tgid                           [[threadgroup_position_in_grid]]
) {
    if (gid < num_items) offsets[gid] += block_totals[tgid];
}

// Pass 3A: Compute per-slice initial paren depth + per-module token end (524 threads, max ~400 ints/thread = <0.01ms!).
kernel void compute_slice_depths(
    device const ModuleSpan* mods       [[buffer(0)]],
    device const int* slice_deltas      [[buffer(1)]],
    device const uint* slice_offsets    [[buffer(2)]],
    device const uint* slice_counts     [[buffer(3)]],
    device int* slice_init_depth        [[buffer(4)]],
    device uint* mod_tok_end            [[buffer(5)]],
    constant uint& num_mods             [[buffer(6)]],
    uint gid                            [[thread_position_in_grid]]
) {
    if (gid >= num_mods) return;
    ModuleSpan m = mods[gid];
    if (m.slice_count == 0) {
        mod_tok_end[gid] = 0;
        return;
    }
    int d = 0;
    for (uint k = 0; k < m.slice_count; k++) {
        uint s = m.slice_start + k;
        slice_init_depth[s] = d;
        d += slice_deltas[s];
        if (d < 0) d = 0;
    }
    uint last = m.slice_start + m.slice_count - 1;
    mod_tok_end[gid] = slice_offsets[last] + slice_counts[last];
}

// Pass 3B: Emit flat SoA TokenSlab + count top-level decls in the SAME slice pass (zero extra pass!).
kernel void lex_emit_and_count_decls(
    device const uchar* src                 [[buffer(0)]],
    device const SliceDesc* slices          [[buffer(1)]],
    device const uint* slice_offsets        [[buffer(2)]],
    device const int* slice_init_depth      [[buffer(3)]],
    device uchar* out_kind                  [[buffer(4)]],
    device uchar* out_flags                 [[buffer(5)]],
    device ushort* out_col                  [[buffer(6)]],
    device ushort* out_len                  [[buffer(7)]],
    device uint* out_off                    [[buffer(8)]],
    device ulong* out_hash                  [[buffer(9)]],
    device uint* slice_decl_counts          [[buffer(10)]],
    device const OutlierSliceInfo* outliers [[buffer(11)]],
    device const OutlierToken* out_toks     [[buffer(12)]],
    constant uint& num_slices               [[buffer(13)]],
    uint gid                                [[thread_position_in_grid]]
) {
    if (gid >= num_slices) return;
    SliceDesc s = slices[gid];
    uint base = slice_offsets[gid];
    uint n = 0;
    if ((s.flags & SLICE_FLAG_CPU_OUTLIER) != 0) {
        uint oi = s.flags & 0x3fffffffu;
        uint toff = outliers[oi].tok_offset;
        n = outliers[oi].tok_count;
        for (uint i = 0; i < n; i++) {
            OutlierToken t = out_toks[toff + i];
            out_kind[base + i]  = t.kind;
            out_flags[base + i] = t.flags;
            out_col[base + i]   = t.col;
            out_len[base + i]   = t.len;
            out_off[base + i]   = t.off;
            out_hash[base + i]  = t.hash;
        }
    } else {
        int dummy_delta = 0;
        n = scan_slice_impl<true>(
            src, s.start_off, s.end_off, s.flags, base,
            out_kind, out_flags, out_col, out_len, out_off, out_hash,
            dummy_delta
        );
    }
    int depth = slice_init_depth[gid];
    uint dcount = 0;
    for (uint i = 0; i < n; i++) {
        uchar fl = out_flags[base + i];
        if ((fl & FLAG_COL0) != 0 && depth == 0) dcount++;
        if ((fl & FLAG_OPEN_DELIM) != 0) depth++;
        if ((fl & FLAG_CLOSE_DELIM) != 0 && depth > 0) depth--;
    }
    slice_decl_counts[gid] = dcount;
}

// Pass 4A: Emit decl start token index + mod_id across ALL 7,800+ slices in parallel!
kernel void decl_emit_starts(
    device const SliceDesc* slices      [[buffer(0)]],
    device const uint* slice_offsets    [[buffer(1)]],
    device const uint* slice_counts     [[buffer(2)]],
    device const int* slice_init_depth  [[buffer(3)]],
    device const uint* slice_doffsets   [[buffer(4)]],
    device const uchar* tok_flags       [[buffer(5)]],
    device uint* decl_tok_start         [[buffer(6)]],
    device uint* decl_mod_id            [[buffer(7)]],
    constant uint& num_slices           [[buffer(8)]],
    uint gid                            [[thread_position_in_grid]]
) {
    if (gid >= num_slices) return;
    uint base = slice_offsets[gid];
    uint n = slice_counts[gid];
    uint out_idx = slice_doffsets[gid];
    uint mid = slices[gid].mod_id;
    int depth = slice_init_depth[gid];

    for (uint i = 0; i < n; i++) {
        uchar fl = tok_flags[base + i];
        if ((fl & FLAG_COL0) != 0 && depth == 0) {
            decl_tok_start[out_idx] = base + i;
            decl_mod_id[out_idx] = mid;
            out_idx++;
        }
        if ((fl & FLAG_OPEN_DELIM) != 0) depth++;
        if ((fl & FLAG_CLOSE_DELIM) != 0 && depth > 0) depth--;
    }
}

// Pass 4B: Finalize all ~82,000 DeclEntry records + span-free FNV-1a content hashes in FULL PARALLEL (1 thread/decl)!
kernel void decl_finalize_and_hash(
    device const uint* decl_tok_start   [[buffer(0)]],
    device const uint* decl_mod_id      [[buffer(1)]],
    device const uint* mod_tok_end      [[buffer(2)]],
    device const uchar* tok_kind        [[buffer(3)]],
    device const ulong* tok_hash        [[buffer(4)]],
    device const uint* decl_total_buf   [[buffer(5)]],
    device DeclEntry* out_decls         [[buffer(6)]],
    uint gid                            [[thread_position_in_grid]]
) {
    uint total = decl_total_buf[0];
    if (gid >= total) return;
    uint mid = decl_mod_id[gid];
    uint start = decl_tok_start[gid];
    uint end = (gid + 1 < total && decl_mod_id[gid + 1] == mid)
        ? decl_tok_start[gid + 1]
        : mod_tok_end[mid];

    ulong h = FNV_OFFSET;
    for (uint i = start; i < end; i++) {
        h = (h ^ (ulong)tok_kind[i]) * FNV_PRIME;
        h = (h ^ tok_hash[i]) * FNV_PRIME;
    }

    DeclEntry e;
    e.mod_id = mid;
    e.tok_start = start;
    e.tok_len = end - start;
    e.decl_kind = (start < end) ? (uint)tok_kind[start] : 0u;
    e.content_hash = h;
    out_decls[gid] = e;
}
