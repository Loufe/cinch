#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t count, limit, visits, started;

static int64_t clock_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

int64_t discriminant_start(void) {
    const char *input = getenv("BOOLEAN_COUNT");
    const char *stop = getenv("DISCRIMINANT_STOP");
    if (!input || started) abort();
    count = strtoll(input, NULL, 10);
    limit = stop ? strtoll(stop, NULL, 10) : 0;
    if (count < 0 || limit < 0) abort();
    if (!limit || limit > count) limit = count;
    started = clock_ns();
    return count;
}

/* The client learns about termination only through this read. Eagerly
   visiting the rest of a chunk, or reordering reads, aborts immediately. */
int64_t discriminant_visit(int64_t n) {
    if (visits >= limit || n != count - visits) abort();
    return ++visits == limit ? 0 : n - 1;
}

int64_t discriminant_end(int64_t checksum) {
    if (visits != limit || !started) abort();
    printf("%" PRId64 " %" PRIu64 " %" PRId64 "\n",
           clock_ns() - started, (uint64_t)checksum, visits);
    return 0;
}
