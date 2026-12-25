/* Linked only into untimed, single-threaded replays of the client. */
#include <inttypes.h>
#include <stdio.h>

static uint64_t fields, reused, copied;

void contract_field_read(void) { ++fields; }
void contract_reuse(int available) {
    if (available) ++reused;
    else ++copied;
}

__attribute__((destructor))
static void report_traffic(void) {
    fprintf(stderr, "contract-traffic: %" PRIu64 " %" PRIu64 " %" PRIu64 "\n",
            fields, reused, copied);
}
