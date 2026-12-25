#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

static enum { INIT, READY, BUILT, RUNNING, FINISHED } phase;
static int64_t count, chunk, limit, selector, observed;
static int64_t take, done, chunks, visits, started, elapsed, last, original;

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

static int64_t next_chunk(int observe) {
    if (phase == INIT) {
        count = number("CONTRACT_COUNT", -1);
        chunk = number("CONTRACT_CHUNK", 4096);
        selector = number("CONTRACT_SELECT", 1);
        int64_t stop = number("CONTRACT_STOP", 0);
        if (count < 0 || count > INT64_MAX - 2 || chunk < 1 || selector > 1) abort();
        limit = stop && stop < count ? stop : count;
        observed = observe;
        phase = READY;
    }
    if (phase != READY || observed != observe) abort();
    if (done == limit) {
        phase = FINISHED;
        return 0;
    }
    /* Only the observed consumer discovers its limit during traversal. */
    int64_t remaining = (observed ? count : limit) - done;
    int64_t size = remaining < chunk ? remaining : chunk;
    take = limit - done < size ? limit - done : size;
    phase = BUILT;
    return size;
}

int64_t contract_next(void) { return next_chunk(0); }
int64_t contract_observed_next(void) { return next_chunk(1); }

int64_t contract_begin(void) {
    if (phase != BUILT) abort();
    phase = RUNNING;
    started = clock_ns();
    return selector;
}

int64_t contract_visit(int64_t value) {
    if (phase != RUNNING || !observed || visits >= done + take || value != visits + 2)
        abort();
    return ++visits == limit;
}

int64_t contract_commit(int64_t updated, int64_t held) {
    elapsed += clock_ns() - started;
    if (phase != RUNNING) abort();
    done += take;
    if (observed && visits != done) abort();
    ++chunks;
    last = updated;
    original = held;
    phase = READY;
    return 0;
}

int64_t contract_end(int64_t updated, int64_t held) {
    if (phase != FINISHED || last != updated || original != held) abort();
    printf("%" PRId64 " %" PRIu64 " %" PRIu64 " %" PRId64 " %" PRId64 " %" PRId64 "\n",
           elapsed, (uint64_t)updated, (uint64_t)held, done, chunks, visits);
    return 0;
}
