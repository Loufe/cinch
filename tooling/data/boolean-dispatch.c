#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t count, remaining, start_ns;

static int64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

int64_t boolean_start(void) {
    const char *input = getenv("BOOLEAN_COUNT");
    if (!input || start_ns) abort();
    count = remaining = strtoll(input, NULL, 10);
    start_ns = now_ns();
    return count;
}

int64_t boolean_visit(int64_t n, int64_t tag) {
    if (n != remaining || (n & 3) != tag) abort();
    return --remaining;
}

int64_t boolean_end(int64_t checksum) {
    if (!start_ns) abort();
    printf("%" PRId64 " %" PRIu64 " %" PRId64 "\n",
           now_ns() - start_ns, (uint64_t)checksum, count - remaining);
    return 0;
}
