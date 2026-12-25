#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static int64_t count, stop, offset, alias, length, started, visits;
static unsigned char *x, *y, *dst;

static int64_t clock_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

static int64_t option(const char *key, int64_t max) {
    const char *s = getenv(key);
    if (!s) return 0;
    char *end;
    int64_t value = strtoll(s, &end, 10);
    if (s == end || *end || value < 0 || value > max) abort();
    return value;
}

int64_t lane_count(void) { return count = option("LANE_COUNT", INT64_MAX / 8); }
int64_t lane_stop(void) { return stop = option("LANE_STOP", INT64_MAX / 8); }
int64_t lane_offset(void) { return offset = option("LANE_OFFSET", 15); }
int64_t lane_alias(void) { return alias = option("LANE_ALIAS", 3); }

/* Explicit little-endian accesses keep odd byte offsets well defined. */
static void put(unsigned char *p, uint32_t value) {
    for (unsigned j = 0; j < 4; ++j) p[j] = value >> (8 * j);
}

static uint32_t get(const unsigned char *p) {
    uint32_t value = 0;
    for (unsigned j = 0; j < 4; ++j) value |= (uint32_t)p[j] << (8 * j);
    return value;
}

static uint32_t first(int64_t i) { return (uint32_t)count - 37u * (uint32_t)i; }
static uint32_t second(int64_t i) { return 19u * (uint32_t)i - 2u; }

int64_t lane_init(int64_t a, int64_t b, int64_t d) {
    x = (unsigned char *)(uintptr_t)a;
    y = (unsigned char *)(uintptr_t)b;
    dst = (unsigned char *)(uintptr_t)d;
    length = stop && stop < count ? stop : count;
    if (length && ((x == y) != (alias == 1) || (x == dst) != (alias >= 2) || y == dst))
        abort();
    if (offset) {
        memset(x, 0xa5, offset);
        memset(y, 0xa5, offset);
        memset(dst, 0xa5, offset);
    }
    for (int64_t i = 0; i < length; ++i) {
        int64_t at = offset + 4 * i;
        put(x + at, first(i));
        if (alias != 1) put(y + at, second(i));
        if (alias < 2) put(dst + at, 0xfeedfaceu);
    }
    if (alias == 3) put(dst + offset + 4 * length, 0xfeedfaceu);
    return 0;
}

#ifdef LANE_GUARD
/* The replay checks every lowered payload access before execution. The
   ranges reflect the logical input and output lengths, even when
   the allocator rounds up or the shifted output shares the first buffer. */
static uint64_t read_bytes, written_bytes;

static int inside(uintptr_t p, uintptr_t base, uint64_t width) {
    uint64_t size = (uint64_t)length * 4;
    return width <= size && p >= base && p - base <= size - width;
}

void lane_guard(void *ptr, uint64_t width, int32_t store) {
    if (!started) return;
    uintptr_t p = (uintptr_t)ptr;
    if (visits || alias == 3) {
        /* Each opaque visit authorizes exactly one word. Shifted writes
           must complete before reading the corresponding next word. */
        if (width != 4 || (visits && written_bytes != (uint64_t)(visits - 1) * 4)) abort();
        if (store && read_bytes != 2 * written_bytes + 8) abort();
        if (!store && p != (uintptr_t)x + offset + written_bytes &&
            p != (uintptr_t)y + offset + written_bytes) abort();
    }
    if (store) {
        if (!inside(p, (uintptr_t)dst + offset + (alias == 3 ? 4 : 0), width)) abort();
        written_bytes += width;
    } else {
        if (!inside(p, (uintptr_t)x + offset, width) &&
            !inside(p, (uintptr_t)y + offset, width)) abort();
        read_bytes += width;
    }
}
#endif

int64_t lane_start(void) {
    if (started) abort();
    started = clock_ns();
    return 0;
}

/* The opaque client learns whether it may load the next word only
   here. A duplicate visit or any call beyond the first stop aborts. */
int64_t lane_visit(int64_t at) {
    if (!started || visits > length || visits >= count || at != offset + 4 * visits)
        abort();
#ifdef LANE_GUARD
    if (read_bytes != (uint64_t)visits * 8 || written_bytes != (uint64_t)visits * 4) abort();
#endif
    return visits++ == length;
}

int64_t lane_end(int64_t a, int64_t b, int64_t d) {
    int64_t ns = clock_ns() - started;
#ifdef LANE_GUARD
    if (read_bytes != (uint64_t)length * 8 || written_bytes != (uint64_t)length * 4) {
        fprintf(stderr, "expected two reads and one store per word, saw %" PRIu64
                        " bytes read and %" PRIu64 " written\n", read_bytes, written_bytes);
        abort();
    }
#endif
    if (!started || (uintptr_t)x != (uintptr_t)a || (uintptr_t)y != (uintptr_t)b ||
        (uintptr_t)dst != (uintptr_t)d) abort();
    started = 0;
    for (int64_t i = 0; i < offset; ++i)
        if (x[i] != 0xa5 || y[i] != 0xa5 || dst[i] != 0xa5) abort();

    /* With dst one word ahead, each store supplies the next input. Read
       expected values from the recurrence, never the overwritten array. */
    uint32_t prev = first(0), checksum = 0;
    if (alias == 3 && get(x + offset) != (length ? prev : 0xfeedfaceu)) abort();
    for (int64_t i = 0; i < length; ++i) {
        int64_t at = offset + 4 * i;
        uint32_t lhs = alias == 3 ? prev : first(i);
        uint32_t rhs = alias == 1 ? first(i) : second(i);
        uint32_t expected = 3u * lhs + rhs;
        uint32_t observed = get(dst + at + (alias == 3 ? 4 : 0));
        if (observed != expected || (alias < 2 && get(x + at) != lhs) || get(y + at) != rhs) {
            fprintf(stderr, "lane %" PRId64 ": got %u, expected %u (alias=%" PRId64 ")\n",
                    i, observed, expected, alias);
            abort();
        }
        checksum += observed;
        prev = expected;
    }
    printf("%" PRId64 " %" PRId64 " %u %" PRId64 "\n", ns, length, checksum, visits);
    return 0;
}
