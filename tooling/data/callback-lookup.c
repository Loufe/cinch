#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t start_ns;

static int64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

int64_t lookup_start(void) {
    const char *input = getenv("LOOKUP_COUNT");
    if (!input || start_ns) abort();
    int64_t count = strtoll(input, NULL, 10);
    start_ns = now_ns();
    return count;
}

int64_t lookup_end(int64_t checksum) {
    if (!start_ns) abort();
    printf("%" PRId64 " %" PRIu64 "\n", now_ns() - start_ns, (uint64_t)checksum);
    return 0;
}
