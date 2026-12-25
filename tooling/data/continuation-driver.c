#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static int64_t count, chunk, stop, started, end, done, visits;
static uint64_t left = 17, right = 91;

static int64_t clock_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

static int64_t number(const char *key, int64_t fallback) {
    const char *value = getenv(key);
    if (!value) return fallback;
    char *tail;
    errno = 0;
    int64_t n = strtoll(value, &tail, 10);
    if (errno || value == tail || *tail || n < 0) abort();
    return n;
}

/* Jump by repeated squaring so the observed control checks every
   checkpoint without repeating the simulation once per stream. */
struct jump { uint64_t scale, bias; };
static struct jump full;

static struct jump jump_by(int64_t ticks) {
    struct jump step = {1664525, 1013904223}, acc = {1, 0};
    for (; ticks; ticks >>= 1) {
        if (ticks & 1) {
            acc.bias = step.scale * acc.bias + step.bias;
            acc.scale *= step.scale;
        }
        step.bias += step.scale * step.bias;
        step.scale *= step.scale;
    }
    return acc;
}

int64_t continuation_count(void) { return count = number("CONTINUATION_COUNT", -1); }
int64_t continuation_chunk(void) { return chunk = number("CONTINUATION_CHUNK", 4096); }
int64_t continuation_stop(void) { return stop = number("CONTINUATION_STOP", 0); }

int64_t continuation_start(void) {
    if (started || count < 0 || chunk < 1) abort();
    end = stop && stop < count ? stop : count;
    full = jump_by(chunk);
    started = clock_ns();
    return 0;
}

int64_t continuation_visit(int64_t a, int64_t b, int64_t cursor) {
    if (!started || done >= end) abort();
    int64_t ticks = end - done < chunk ? end - done : chunk;
    struct jump step = ticks == chunk ? full : jump_by(ticks);
    left = step.scale * left + step.bias;
    right = step.scale * right + step.bias;
    done += ticks;
    if (cursor != done || (uint64_t)a != left || (uint64_t)b != right) abort();
    ++visits;
    return 0;
}

int64_t continuation_end(int64_t a, int64_t b, int64_t cursor, int64_t cancelled) {
    int64_t elapsed = clock_ns() - started;
    if (!started || cursor != end || cancelled != (end < count) || (visits && done != end))
        abort();
    printf("%" PRId64 " %" PRIu64 " %" PRIu64 " %" PRId64 " %" PRId64 " %" PRId64 "\n",
           elapsed, (uint64_t)a, (uint64_t)b, cursor, cancelled, visits);
    return 0;
}
