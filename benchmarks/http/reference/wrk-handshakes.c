// Count the handshakes wrk actually completes. A separate s_client probe
// cannot tell us whether wrk retained a ticket across SSL_clear.
#define _GNU_SOURCE
#include <dlfcn.h>
#include <openssl/ssl.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>

static int (*real_connect)(SSL *);
static atomic_ulong full, resumed, unexpected;

__attribute__((constructor)) static void init_counts(void) {
    real_connect = dlsym(RTLD_NEXT, "SSL_connect");
    if (!real_connect) abort();
}

int SSL_connect(SSL *ssl) {
    int result = real_connect(ssl);
    if (result == 1) {
        atomic_ulong *counter = SSL_session_reused(ssl) ? &resumed : &full;
        if (SSL_version(ssl) != TLS1_3_VERSION ||
            SSL_CIPHER_get_protocol_id(SSL_get_current_cipher(ssl)) != 0x1301 ||
            SSL_get_negotiated_group(ssl) != NID_X25519)
            counter = &unexpected;
        atomic_fetch_add_explicit(counter, 1, memory_order_relaxed);
    }
    return result;
}

__attribute__((destructor)) static void report_counts(void) {
    fprintf(stderr, "handshakes: %lu full %lu resumed %lu unexpected\n",
            atomic_load(&full), atomic_load(&resumed), atomic_load(&unexpected));
}
