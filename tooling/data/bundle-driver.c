#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

/* Every accepted read must be visited before another read. A consumer
   decision and a source EOF are different terminal states. */
enum phase { IDLE, READ, VISIT, HALTED, DRAINED, FINISHED };
static enum phase phase;
static bool filtered, selected, require_selection;
static int64_t cursor, stop, reads, visits, started;

static int64_t now_ns(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts)) abort();
    return ts.tv_sec * INT64_C(1000000000) + ts.tv_nsec;
}

static int64_t number(const char *name) {
    const char *s = getenv(name);
    if (!s || !*s) abort();
    char *end;
    errno = 0;
    int64_t n = strtoll(s, &end, 10);
    if (errno || *end || n < 0 || n > (INT64_C(1) << 61)) abort();
    return n;
}

static int64_t begin(bool filter) {
    if (phase != IDLE) abort();
    filtered = filter;
    require_selection = getenv("BUNDLE_REQUIRE_SELECTION") && number("BUNDLE_REQUIRE_SELECTION");
    cursor = number("BUNDLE_COUNT");
    stop = number("BUNDLE_STOP");
    if (cursor && number("BUNDLE_HALT_RUN")) {
        /* Timing counts accepted visits. Keep unread items beyond Halt
           even if the source drops every fourth value. */
        stop = cursor;
        cursor = 2 * cursor + 8;
    }
    phase = READ;
    started = now_ns();
    return cursor;
}

int64_t bundle_start(void) { return begin(false); }
int64_t bundle_start_filter(void) { return begin(true); }

int64_t bundle_grouped(void) {
    if (selected || phase != READ || reads) abort();
    selected = true;
    return number("BUNDLE_GROUPED");
}

int64_t bundle_read(int64_t n) {
    if (phase != READ || n != cursor) abort();
    ++reads;
    if (!n) phase = DRAINED;
    else if (filtered && n % 4 == 0) --cursor;
    else phase = VISIT;
    return n;
}

int64_t bundle_visit(int64_t n) {
    if (phase != VISIT || n != cursor) abort();
    --cursor;
    phase = ++visits == stop ? HALTED : READ;
    return phase == HALTED;
}

int64_t bundle_end(int64_t checksum) {
    if (phase != HALTED && phase != DRAINED) abort();
    if (require_selection && !selected) abort();
    phase = FINISHED;
    printf("%" PRId64 " %" PRIu64 " %" PRId64 " %" PRId64 "\n",
           now_ns() - started, (uint64_t)checksum, reads, visits);
    return 0;
}
