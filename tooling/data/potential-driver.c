#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t started;

static int64_t clock_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

int64_t potential_count(void) {
    const char *value = getenv("POTENTIAL_COUNT");
    if (!value) abort();
    char *tail;
    errno = 0;
    int64_t n = strtoll(value, &tail, 10);
    if (errno || value == tail || *tail || n < 0) abort();
    return n;
}

int64_t potential_begin(void) {
    if (started) abort();
    started = clock_ns();
    return 0;
}

int64_t potential_end(int64_t checksum) {
    if (!started) abort();
    printf("%" PRId64 " %" PRIu64 "\n", clock_ns() - started, (uint64_t)checksum);
    return 0;
}
