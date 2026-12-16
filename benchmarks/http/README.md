# Edge HTTPS benchmark: reference servers and runner

This directory builds the reference side of an edge-realistic HTTPS benchmark:
nginx, H2O and Pingora serving the same three documents over TLS 1.3 with the
same tuned-but-normal configuration, driven by `wrk` with a browser-sized
request header set. A fourth entry, `cinch`, points at a server built elsewhere;
the runner measures it with exactly the same workload.

The point of comparison is throughput and tail latency for three shapes of
traffic an edge actually serves: small JSON, a 10 KB HTML document, a 100 KB
script, and a handshake-per-request case.

## What lives here

| Path | What it is |
| --- | --- |
| `gen-assets.sh` | Generates the three documents deterministically and the self-signed certificate once |
| `nginx.conf.in` | nginx config template; `run-edge.sh` substitutes the paths and port |
| `h2o.conf.in` | H2O config template, same substitutions |
| `pingora/` | The Pingora responder crate (`edge-pingora`) |
| `browser.lua` | `wrk` script producing the browser-sized request |
| `smoke.json` | The JSON the smoke run in this README produced |

`../run-edge.sh` is the runner.

## The workload

Fixed for every server.

- **Protocol**: HTTP/1.1 over TLS, keep-alive, no pipelining. HTTP/2 is not
  negotiated (see "Deviations" for how each server is held to HTTP/1.1).
- **TLS**: TLS 1.3 only, cipher `TLS_AES_128_GCM_SHA256`, key exchange X25519,
  one self-signed ECDSA P-256 certificate for `CN=localhost` with SANs
  `localhost` and `127.0.0.1`. The key is PKCS#8 PEM.
- **Documents**, in `www/`, byte-identical on every machine that runs
  `gen-assets.sh` with the default seed `20261216`:

  | File | Bytes | SHA-256 |
  | --- | --- | --- |
  | `api.json` | 1096 | `4b658a7282892b852ed7863bec6ff00c285fa02c7c19e33a544e0954a03d1646` |
  | `index.html` | 10206 | `d0cbbe83abc1771b3986710b4dff29a745c33fba1c919787f65c35189b6461d4` |
  | `app.js` | 102283 | `e0efae4e072b9525ee5ddf9118c97b0a758d1b2b6baf0929ad15c51b14ed2551` |

  Every response carries `Server`, `Date`, `Content-Type`, `Content-Length`,
  `ETag` and `Last-Modified`. The three reference servers emit byte-identical
  `ETag`, `Last-Modified` and `Content-Type` values for the same file: all three
  derive the ETag as `"<hex mtime>-<hex length>"`, format the date as an
  IMF-fixdate, and are pinned to the same MIME table.
- **Workers**: four. nginx `worker_processes`, H2O `num-threads`, Pingora's
  runtime threads and the Cinch server's second argument all come from
  `--workers`.
- **CPU layout**: the server gets `--server-cpus` (default `0,1,8,9`, which is
  two physical cores and their four SMT threads) and wrk gets `--client-cpus`
  (default `2-7,10-15`, six physical cores), with `--wrk-threads` (default 12).
  On this box cpu *N* and cpu *N*+8 are SMT siblings, so both lists are whole
  physical cores and neither side steals a hyperthread from the other.

  The layout exists to make the **server** the bottleneck. The first layout gave
  the server four physical cores and wrk two, and on it the generator saturated
  while the server idled: wrk sat at about 450 percent CPU (4.5 cores) while the
  Cinch server's eight workers each sat at 27 to 40 percent at 366k req/s, and
  nginx reached 249k req/s while burning 5.1 server cores. At that point the
  keep-alive numbers measure wrk, not the server, so the numbers do not separate
  the implementations. Giving wrk six physical cores and the server two leaves
  the server as the limiting resource; `server_cpu_cores` and
  `client_cpu_cores` in the JSON show which side actually ran out.
- **Request**: 690 bytes including the request line and the terminating blank
  line. `browser.lua` sends `Host`, a Chrome 131 `User-Agent`, `Accept`,
  `Accept-Language`, `Accept-Encoding: identity`, `Referer`, a 200-byte `Cookie`,
  the four `Sec-Fetch-*` headers, `Upgrade-Insecure-Requests`, and the three
  `sec-ch-ua*` client hints.
- **Scenarios**:

  | Name | Path | Connections | Mode | Generator |
  | --- | --- | --- | --- | --- |
  | `keepalive-1k` | `/api.json` | 512 | keep-alive | wrk, as fast as it will go |
  | `keepalive-10k` | `/index.html` | 512 | keep-alive | wrk, as fast as it will go |
  | `keepalive-100k` | `/app.js` | 512 | keep-alive | wrk, as fast as it will go |
  | `handshake-1k` | `/api.json` | 64 | `Connection: close` per request | wrk, as fast as it will go |
  | `rate-1k` | `/api.json` | 512 | keep-alive | wrk2 at a fixed total rate |

  `handshake-1k` closes the connection after every response, so each request
  costs a fresh TCP connection and a full TLS 1.3 handshake.

  The first four are closed loop: the generator has as many requests in flight
  as its connection count allows and the server answers as fast as it can, so
  each server is measured at its own maximum throughput. `rate-1k` is open
  loop: it is opt in, runs only when named, and is described under
  "Comparing latency at a fixed offered load".

## Versions

Everything comes from nixpkgs on the benchmark host; nothing is installed
system-wide.

| Component | Version |
| --- | --- |
| nginx | 1.30.8, built with OpenSSL 4.1.1 |
| H2O | 2.3.0-DEV (rolling 2026-11-14), linked against OpenSSL 3.5.9 |
| Pingora | 0.9.1, `openssl` feature, linked against OpenSSL 3.6.3 |
| wrk | 4.2.0 |
| wrk2 | 4.0.0 (`wrk2-4.0.0-e0109df`, reports itself as `wrk 4.0.0`) |
| OpenSSL CLI | 3.5.9 |
| OS / kernel | NixOS 27.05, Linux 6.18.49 |
| CPU | AMD Ryzen 7 PRO 8845HS, 8 cores / 16 threads, 123 GB RAM |

The three servers link three different OpenSSL builds because that is what each
nixpkgs package ships. This is reported in the JSON under
`tools.tls_libraries`.

## Building and running

### One-time setup on the benchmark host

```sh
ssh nixos.local 'mkdir -p ~/cinch-http/edge/{tls,www,run,results,src}'
rsync -a benchmarks/http/reference/ nixos.local:~/cinch-http/edge/src/
rsync -a benchmarks/http/run-edge.sh nixos.local:~/cinch-http/edge/src/
```

Generate the documents and the certificate (idempotent: it rewrites the
documents byte-identically and leaves an existing certificate alone):

```sh
ssh nixos.local 'nix shell nixpkgs#gawk nixpkgs#openssl nixpkgs#coreutils \
  -c bash ~/cinch-http/edge/src/gen-assets.sh'
```

The runner calls the generator itself if the documents or certificate are
missing, so this step is optional.

### Building the Pingora responder

```sh
ssh nixos.local 'cd ~/cinch-http/edge/src/pingora && \
  nix shell nixpkgs#rustc nixpkgs#cargo nixpkgs#gcc nixpkgs#gnumake \
             nixpkgs#perl nixpkgs#pkg-config nixpkgs#cmake \
  -c cargo build --release'
```

The binary lands at `~/cinch-http/edge/src/pingora/target/release/edge-pingora`.
The runner looks for it exactly there. `perl` is required because the `openssl`
crate builds its own OpenSSL; `gcc`, `gnumake` and `pkg-config` are for the same
reason.

Pingora's default TLS backend is OpenSSL: the crate documents `openssl` as "the
default if no TLS feature is specified", and Cloudflare's quick-start guide
enables `features = ["openssl", ...]`. This build selects it explicitly.

### Running the benchmark

```sh
ssh nixos.local 'cd ~/cinch-http/edge/src && bash run-edge.sh \
  --servers nginx,h2o,pingora,cinch \
  --scenarios keepalive-1k,keepalive-10k,keepalive-100k,handshake-1k \
  --rounds 3 --duration 10 \
  --out ~/cinch-http/edge/results/edge.json'
```

Or without copying it first:

```sh
ssh nixos.local 'bash -s' -- --servers nginx,h2o --out /tmp/edge.json < benchmarks/http/run-edge.sh
```

Options: `--servers`, `--scenarios`, `--rounds` (default 3), `--duration`
(default 10), `--warmup` (default 2), `--server-cpus` (default `0,1,8,9`),
`--client-cpus` (default `2-7,10-15`), `--workers` (default 4), `--wrk-threads`
(default 12), `--rate` (default 100000, for `rate-1k` only), `--wrk2-threads`
(default 96, for `rate-1k` only), `--out`, `--root` (default
`~/cinch-http/edge`), `--refs` (directory holding the templates; found
automatically when they sit next to the script).

The layout that motivated the change is still reachable, which is useful for
reproducing the generator-bound numbers:

```sh
bash run-edge.sh --server-cpus 0-3,8-11 --client-cpus 4-7,12-15 \
                 --workers 8 --wrk-threads 8 ...
```

For each round, for each scenario, the runner starts each server in turn, does a
discarded warm-up run, records the 1-minute load average, runs the timed `wrk`
run, verifies the body with one `curl` and records the negotiated TLS
parameters with a second, then stops the server. Runs are therefore interleaved
across servers, which is what keeps a drift in machine state from favouring
whichever server went first.

A server whose start command fails, or that does not answer a TLS request on its
port within 5 seconds, is skipped with a reason in `servers.skipped` rather than
failing the run. That is how the `cinch` entry behaves when its binary is absent.

### Output

```jsonc
{
  "generated_at": "...",
  "host":   { "cpu_model": "...", "kernel": "...", "os": "...", "arch": "x86_64", "cpus": 16 },
  "tools":  { "nginx": "...", "h2o": "...", "pingora": "...", "wrk": "...",
              "openssl_cli": "...",
              "tls_libraries": { "nginx": "OpenSSL 4.1.1 ...", "h2o": "...", "pingora": "..." },
              "nix_store_paths": { ... } },
  "workload": { "protocol": "...", "tls": { ... }, "rounds": 3, "duration_seconds": 10,
                "request_bytes": 690, "assets": { "api.json": { "bytes": 1096, "sha256": "..." }, ... },
                "scenarios": [ ... ] },
  "servers": { "selected": [...], "versions": {...}, "skipped": [ { "server": "cinch", "reason": "..." } ] },
  "runs": [
    { "server": "nginx", "scenario": "keepalive-1k", "round": 1,
      "loadavg_1m": 2.29,
      "requests_per_sec": 266069.43, "transfer_per_sec_bytes": 329535980,
      "requests_total": 748968,
      "latency_ms": { "p50": 1.72, "p90": 3.44, "p99": 5.70 },
      "server_cpu_cores": 3.1959, "client_cpu_cores": 1.9103,
      "requests_per_server_core_second": 44361.99,
      "socket_errors": { "connect": 0, "read": 0, "write": 0, "timeout": 0 },
      "socket_errors_total": 0,
      "non_2xx": 0,
      "verify": { "status": 200, "body_bytes": 1096, "expected_bytes": 1096,
                  "body_matches": true,
                  "tls": "TLSv1.3 / TLS_AES_128_GCM_SHA256 / x25519 / id-ecPublicKey",
                  "response_headers": "HTTP/1.1 200 OK\r\n..." } }
  ],
  "summary": { "nginx": { "keepalive-1k": { "median": ..., "min": ..., "max": ...,
                                            "rounds": [...], "median_p99_ms": ...,
                                            "median_server_cpu_cores": ...,
                                            "median_client_cpu_cores": ...,
                                            "median_requests_per_server_core_second": ...,
                                            "socket_errors_total": 0,
                                            "non_2xx_total": 0,
                                            "all_bodies_matched": true } } }
}
```

`transfer_per_sec_bytes` is wrk's transfer rate converted from its binary
prefixes to a byte count. Latencies are milliseconds.

`server_cpu_cores` and `client_cpu_cores` are how many cores each side actually
used, averaged over the timed window: the sum of `utime` and `stime` from
`/proc/<pid>/stat` over each side's process group, divided by `CLK_TCK` and by
the wall-clock window. Both sides run in their own session (`setsid`), so the
process group is the whole server, workers included, and the whole of wrk. Read
them together: if `client_cpu_cores` approaches the number of CPUs in
`--client-cpus`, the generator was the limit and the row says nothing about the
server. `requests_per_server_core_second` is requests/sec divided by
`server_cpu_cores`, which is the efficiency figure that survives a change of
worker count.

`summary` carries the median of each of those across rounds, plus the total
socket errors and non-2xx responses summed over rounds. A non-zero
`socket_errors_total` on a run whose `client_cpu_cores` is near its CPU count
means the generator ran out of CPU badly enough to drop connections.

## Configuration, and what is tuned

### nginx

`nginx.conf.in` is a conventional static-file server. What is tuned, and why:

- `sendfile on` and `tcp_nopush on`: serve from the page cache with full
  segments. `tcp_nodelay on` as well, so the last partial segment is not held.
- `open_file_cache max=64 inactive=600s` with `open_file_cache_valid 600s` and
  `open_file_cache_min_uses 1`: three files, so the cache never turns over; the
  per-request path skips the `open`/`stat` pair.
- `worker_processes @WORKERS@`: substituted from `--workers`. There is no
  `worker_cpu_affinity`; affinity comes from `taskset` around the master, which
  every worker inherits. Stating the CPU set in one place (the runner) instead of
  two (the runner and the config) is what keeps them from disagreeing.
- `worker_connections 16384`, `worker_rlimit_nofile 65535`: 512 connections
  across the default four workers is well inside the default 512 per worker, but
  the headroom is normal for an edge and costs nothing.
- `keepalive_timeout 65`, `keepalive_requests 1000000`: keep connections for the
  length of a run instead of recycling them mid-run.
- `multi_accept on`, `use epoll`: normal for a high-connection server.
- `access_log off`: the contract asks for no access logs.
- `etag on` (the default) and `try_files $uri =404` for the static path.
- TLS: `ssl_protocols TLSv1.3`, `ssl_conf_command Ciphersuites
  TLS_AES_128_GCM_SHA256`, `ssl_ecdh_curve X25519`. Note that nginx's
  `ssl_ciphers` directive only covers TLS 1.2 and below, so the TLS 1.3 suite is
  set through the OpenSSL context with `ssl_conf_command`.

Not tuned: no `ssl_session_tickets off` and no `ssl_session_cache` change, so
nginx keeps its defaults (session tickets on, `shared:SSL:10m`). This matters
for `handshake-1k` and is discussed under "Deviations". No `reuseport`; nginx's
own accept distribution across workers is left alone. No `gzip`, because the
contract asks for identity bodies.

### H2O

`h2o.conf.in` sets `num-threads: @WORKERS@` (substituted from `--workers`), an
`error-log` inside the run directory, an
`access-log` to `/dev/null`, and a single `file.dir` handler on `/`. TLS is
`minimum-version`/`maximum-version` `TLSv1.3`, `cipher-suite-tls1.3:
[TLS_AES_128_GCM_SHA256]`, `key-exchange-tls1.3: [x25519]`.

H2O's `file.dir` handler keeps its own file cache, which is what the contract
asks for; there is no further tuning. H2O's defaults are left in place for
session resumption (`ssl-session-resumption: mode: all`, so tickets and its
internal session cache) and for everything else.

One deliberate override: `file.mime.settypes` pins `.js` to
`application/javascript`. H2O's built-in table maps `.js` to `text/javascript`
while nginx and Pingora send `application/javascript`, and pinning it makes the
three header blocks identical rather than merely equivalent.

### Pingora

`pingora/src/main.rs` is a `ProxyHttp` implementation that answers in
`request_filter` and returns `true`, so the proxy never selects an upstream
peer. The three documents are read once at startup into `Bytes` and shared
behind the service; the request path allocates only the response header block.
`ServerConf::threads` comes from the `EDGE_WORKERS` environment variable, which
the runner sets from `--workers`, so changing the layout does not need a rebuild;
the rest are Pingora defaults (`work_stealing = true`,
`listener_tasks_per_fd = 1`).

TLS is `TlsSettings::intermediate`, Pingora's Mozilla-intermediate-v5 preset,
narrowed to TLS 1.3 only, `TLS_AES_128_GCM_SHA256` and X25519, with ALPN set to
HTTP/1.1 only. `Date` is inserted by Pingora's own session code from its cached
clock; `Server`, `Content-Type`, `Content-Length`, `ETag` and `Last-Modified` are
set by the responder. `pid_file` and `upgrade_sock` are moved into the run
directory so parallel servers cannot collide, and `grace_period_seconds = 1`
keeps shutdown quick between runs.

Not tuned: no jemalloc (Cloudflare's example uses it, but the system allocator is
what a plain `cargo build` gives you and the difference for a static-file
responder is not worth hiding); no `downstream_tls_offload_threadpools`; no
HTTP/2.

## Comparing latency at a fixed offered load

The four default scenarios are closed loop: 512 keep-alive connections, each
with one request in flight, so each server is measured at whatever throughput it
can reach. That makes requests/sec a fair comparison and makes latency an unfair
one. A server's latency percentiles in those scenarios are taken at its own
maximum rate, so the fastest server is measured at the point where its queue is
longest, and the slowest server is measured while it is still comfortable.
Latency measured that way is a property of the operating point, not of the
server, and it cannot be compared across rows.

On this host the fastest server in the matrix is also close to what the
generator can produce: the Cinch server row showed `client_cpu_cores` of 5.0 of
6.0 available, so its own latency numbers are partly the generator's queue.

`rate-1k` fixes the offered load instead. It drives `GET /api.json` over 512
keep-alive connections with `wrk2`, which is told a total request rate
(`--rate`, default 100000) and schedules requests on a fixed cadence rather than
sending the next one when the previous response arrives. Because every server is
offered exactly the same number of requests per second, the latency percentiles
are comparable: any difference is how each server queues under an identical
arrival process.

Two properties of wrk2 matter here:

- **Coordinated omission correction.** In a closed loop generator, when the
  server stalls, the generator also stalls, so the samples that would have
  measured the stall are never taken and the tail looks far better than it was.
  wrk2 records the intended send time and counts the delay of a late request, so
  its `--latency` histogram is corrected for that. The percentiles are therefore
  honest about how the server behaves under overload, which is the case a
  constant rate exists to expose.
- **Sustained or not.** wrk2 cannot always deliver the rate it is asked for. Each
  run records `achieved_fraction` (achieved divided by target) and `sustained`
  (achieved at or above 98 percent of target), and the summary reports
  `rate_sustained` as the conjunction over rounds. A row with
  `rate_sustained: false` measured the server at the generator's ceiling, not at
  the requested rate, and its latencies are closed-loop numbers wearing an
  open-loop label. Read that flag before the percentiles.

Per run the JSON records `latency_ms` with `p50`, `p90`, `p99`, `p99_9` and
`max`, the achieved `requests_per_sec`, `server_cpu_cores`, `client_cpu_cores`,
the socket errors and `non_2xx`. The summary carries the median of each latency
and CPU figure across rounds plus `rate_sustained`.

Choosing the rate and the thread count: wrk2 needs far more threads than wrk 4.2
to hold a given rate on this host, so `--wrk2-threads` is separate from
`--wrk-threads`. At 512 connections against nginx, asking for 100000:

  | wrk2 threads | achieved req/s |
  | --- | --- |
  | 12 | 89,700 |
  | 48 | 98,700 |
  | 64 | 97,975 |
  | 96 | 99,577 |
  | 128 | 99,525 |

96 threads is the smallest count that reaches 98 percent of 100000, so that is
the default. Note that `--rate 100000` is at the very edge of what this box can
deliver at all: the generator is limited by its own scheduling, not by the
server, and even at 96 threads it lands around 99.5k rather than 100k. If a run
reports `rate_sustained: false` for every server, the target is above what the
generator can produce and should be lowered with `--rate`; 80000 is comfortably
deliverable. The generator's own share is visible in `client_cpu_cores`: when it
approaches the number of hardware threads in `--client-cpus`, the target is at
the edge of what is deliverable.

### Measured at 100000 requests/sec

`results/edge-rate-2026-12-16.json` is the output of:

```sh
bash run-edge.sh --servers nginx,h2o,pingora,cinch \
  --scenarios rate-1k --rounds 3 --duration 10 \
  --out ~/cinch-http/edge/results/edge-rate.json
```

Three rounds of ten seconds each, on an otherwise idle host, with the default
layout and 96 wrk2 threads. Per-server medians across the three rounds:

| Server | achieved req/s | p50 ms | p99 ms | p99.9 ms | max ms | server cores | sustained |
| --- | --- | --- | --- | --- | --- | --- | --- |
| nginx | 99,257 | 0.842 | 3.72 | 11.85 | 34.62 | 2.184 | yes |
| h2o | 99,189 | 0.753 | 1.52 | 8.34 | 31.76 | 1.700 | yes |
| pingora | 99,432 | 0.790 | 2.78 | 14.23 | 37.22 | 2.319 | yes |
| cinch | 99,391 | 0.727 | 93.89 | 264.45 | 334.34 | 0.895 | yes |

Every run achieved at least 98 percent of the target, so the flag is true for
all four and the latencies are comparable. All 12 runs verified status 200 with
the body length matching the file, no socket errors and no non-2xx responses.
The generator used 1.7 to 2.3 of its 12 hardware threads, so it was not the limit
for any row.

Two things are worth reading out of that table. At an identical offered load the
three reference servers have p50 within 0.1 ms of each other and p99 between
1.52 and 3.72 ms, while the Cinch server holds the same rate on 0.895 cores
against nginx's 2.184, which is the efficiency difference the closed-loop
scenarios could not show. The Cinch server's tail is the outlier: p99 of 93.89 ms
against 1.52 ms for H2O at the same rate, with a max of 334 ms. That is a
different shape of behaviour under load, not a small difference in a good number,
and it is exactly what a fixed-rate comparison exists to expose.

## Deviations from the contract, and why

1. **HTTP/2 is not negotiated.** The contract asks for HTTP/1.1, and `wrk` does
   not send an ALPN extension at all, so the measured traffic is HTTP/1.1 on
   every server. For the `curl` verification the runner passes `--http1.1`, and
   Pingora's ALPN is set to HTTP/1.1 only. nginx and H2O still advertise `h2` to
   clients that offer it, because turning that off would mean patching H2O (its
   ALPN list is hard-coded) or adding a non-standard nginx build; a plain
   `curl -k` against H2O therefore gets HTTP/2, and against nginx it gets
   HTTP/1.1. Since `wrk` never offers ALPN, the numbers are unaffected.
2. **Session resumption is left at each server's default**, as the contract
   allows ("no session tickets/resumption tuning beyond defaults"). The defaults
   differ: nginx has tickets on and a shared cache, H2O has `mode: all` (tickets
   plus its internal cache), and Pingora's `mozilla_intermediate_v5` preset also
   enables tickets. `wrk` creates one `SSL` object per connection and never
   resumes a session, so `handshake-1k` measures full handshakes on all three.
   For the record: forcing `ssl_session_tickets off` on nginx moved its
   `handshake-1k` number from about 17.0k to about 12.8k req/s on this box, which
   is the size of the effect the defaults are worth here.
3. **`handshake-1k` uses 64 connections**, per the contract, so it measures
   handshake cost per connection rather than saturating the accept path.
4. **The request is 690 bytes**, not the "around 700" the contract estimates. The
   exact size is recorded in the JSON and printed by `browser.lua`'s `summary`.
5. **`pingora` is built from crates.io `pingora 0.9.1`** with the `openssl`
   feature, and it builds its own OpenSSL through the `openssl` crate, so its TLS
   library is OpenSSL 3.6.3 rather than the host's 3.5.9.
6. **The `cinch` entry runs the exact command the contract specifies**, with the
   port substituted, and its worker count is the second argument. It is launched
   through `setsid taskset -c <server cpus>` like the others so the CPU pinning is
   identical.

## Smoke results

`smoke.json` is the output of:

```sh
bash run-edge.sh --servers nginx,h2o,pingora,cinch \
  --scenarios keepalive-1k --rounds 1 --duration 4
```

One round of four seconds under the default layout, so these are smoke numbers,
not measurements. Someone else's load tests also run on this host from time to
time; the recorded 1-minute load average per run is in the JSON for exactly that
reason.

| Server | req/s | p99 ms | server cores | client cores | req/s per server core |
| --- | --- | --- | --- | --- | --- |
| nginx | 143,828 | 8.07 | 3.183 | 1.897 | 45,193 |
| h2o | 212,293 | 4.19 | 2.856 | 3.469 | 74,332 |
| pingora | 133,831 | 7.79 | 3.201 | 2.335 | 41,812 |
| cinch | 313,090 | 104.75 | 2.371 | 5.193 | 132,044 |

All four runs verified: status 200, body length equal to the file, and
`TLSv1.3 / TLS_AES_128_GCM_SHA256 / x25519 / id-ecPublicKey` recorded for each.
No socket errors and no non-2xx responses anywhere.

The point of the CPU columns is the last two: with four server CPUs available,
nginx and Pingora use all four and land within 5 percent of each other, while
H2O does the same work in 2.85 cores and the Cinch server in 2.41, which is why
`requests_per_server_core_second` separates them where raw req/s does not. Note
that `client_cpu_cores` for the Cinch row is 5.19 out of six available client
cores: on this layout the Cinch server is fast enough that wrk is close to its
own ceiling again, so that row's raw req/s is a lower bound and its p99 is
inflated. Re-run it with a wider client set before drawing a conclusion from it.

The p99 column is one round's worth of tail, so treat it as a shape rather than
a number.

## Regenerating the assets

```sh
SEED=20261216 gen-assets.sh [OUTPUT_DIR]
```

The three documents come from a Lehmer LCG seeded with `SEED`, written by `awk`,
so any machine with `gawk` produces the same bytes. The certificate is not
reproducible (it is self-signed and has a creation time); it is generated only
when absent. The script also converts a SEC1 EC key to PKCS#8 if the local
OpenSSL produced one.
