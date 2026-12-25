// Validation is part of every sample. Timings include the same two opaque
// callback implementations in both the generated and handwritten versions.
#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t remaining, misses, start_ns;

static int64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

int64_t uniform_start(void) {
    const char *input = getenv("UNIFORM_COUNT");
    if (!input || start_ns) abort();
    remaining = strtoll(input, NULL, 10);
    start_ns = now_ns();
    return remaining;
}

int64_t uniform_even(int64_t n) {
    if (n != remaining-- || (n & 1)) abort();
    return n;
}

int64_t uniform_odd(int64_t n) {
    if (n != remaining-- || !(n & 1)) abort();
    return n;
}

int64_t uniform_miss(int64_t n) {
    if (n != remaining + 1 || !(n & 1)) abort();
    ++misses;
    return 3;
}

int64_t uniform_end(int64_t checksum) {
    int64_t elapsed = now_ns() - start_ns;
    if (remaining || !start_ns) abort();
    printf("%" PRId64 " %" PRId64 " %" PRId64 "\n", elapsed, checksum, misses);
    return 0;
}
