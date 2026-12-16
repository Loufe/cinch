#!/usr/bin/env bash
# Edge HTTPS benchmark runner.
#
# Runs on the benchmark host (nixos.local). It starts one reference server at a
# time, pins it to the "server" CPUs, drives it with wrk pinned to the other
# CPUs, and writes one JSON file with every run plus per-server per-scenario
# medians.
#
# Usage, from a checkout on the box:
#   ./run-edge.sh --servers nginx,h2o,pingora --scenarios keepalive-1k --rounds 1 --duration 3
#
# Usage, without copying it first:
#   ssh nixos.local 'bash -s' -- --servers nginx,h2o < run-edge.sh
#
# Options:
#   --servers LIST     comma separated; any of nginx,h2o,pingora,cinch (default: all)
#   --scenarios LIST   comma separated; any of keepalive-1k,keepalive-10k,
#                      keepalive-100k,handshake-1k,resume-1k,rate-1k
#                      (default: all except rate-1k)
#   --rounds N         rounds of the whole matrix, interleaved (default: 4, so
#                      with four servers every server runs in every position)
#   --duration SECS    timed run length in seconds (default: 10)
#   --warmup SECS      discarded warm-up run length (default: 2)
#   --server-cpus LIST CPUs the server under test is pinned to (default: 0,1,8,9)
#   --client-cpus LIST CPUs wrk is pinned to (default: 2-7,10-15)
#   --workers N        worker processes or threads per server (default: 4)
#   --wrk-threads N    wrk threads (default: 12)
#   --rate N           target total requests/sec for rate-1k (default: 100000)
#   --wrk2-threads N   wrk2 threads for rate-1k (default: 96)
#   --out FILE         output JSON (default: ~/cinch-http/edge/results/edge.json)
#   --root DIR         benchmark root holding www/, tls/, run/, results/
#                      (default: ~/cinch-http/edge)
#   --refs DIR         directory holding the config templates and browser.lua
#                      (default: <script dir>/reference, else <root>/src)
#
# Everything the runner needs comes from nixpkgs; nothing is assumed installed.
#
# The CPU layout exists so that the server, not the generator, is the limit. The
# default gives the server two physical cores (four hardware threads, cpu N and
# its SMT sibling N+8) and gives wrk six physical cores. The previous layout,
# which gave the server four physical cores and wrk two, is reachable with
#   --server-cpus 0-3,8-11 --client-cpus 4-7,12-15 --workers 8 --wrk-threads 8
# and is what the "the generator was the limit" note in the README refers to.

set -uo pipefail

# ---------------------------------------------------------------------------
# Defaults and argument parsing
# ---------------------------------------------------------------------------

SERVERS_ARG=""
SCENARIOS_ARG=""
ROUNDS=4
DURATION=10
WARMUP=2
SERVER_CPUS="0,1,8,9"
CLIENT_CPUS="2-7,10-15"
WORKERS=4
WRK_THREADS=12
RATE=100000
WRK2_THREADS=96
ROOT="${HOME}/cinch-http/edge"
OUT=""
REFS=""

usage() {
    sed -n '2,30p' "$0" | sed 's/^# \{0,1\}//'
    exit "${1:-0}"
}

while [ $# -gt 0 ]; do
    case "$1" in
        --servers) SERVERS_ARG="${2:-}"; shift 2 ;;
        --scenarios) SCENARIOS_ARG="${2:-}"; shift 2 ;;
        --rounds) ROUNDS="${2:-}"; shift 2 ;;
        --duration) DURATION="${2:-}"; shift 2 ;;
        --warmup) WARMUP="${2:-}"; shift 2 ;;
        --server-cpus) SERVER_CPUS="${2:-}"; shift 2 ;;
        --client-cpus) CLIENT_CPUS="${2:-}"; shift 2 ;;
        --workers) WORKERS="${2:-}"; shift 2 ;;
        --wrk-threads) WRK_THREADS="${2:-}"; shift 2 ;;
        --rate) RATE="${2:-}"; shift 2 ;;
        --wrk2-threads) WRK2_THREADS="${2:-}"; shift 2 ;;
        --out) OUT="${2:-}"; shift 2 ;;
        --root) ROOT="${2:-}"; shift 2 ;;
        --refs) REFS="${2:-}"; shift 2 ;;
        -h|--help) usage 0 ;;
        *) echo "unknown option: $1" >&2; usage 2 ;;
    esac
done

for value_name in ROUNDS DURATION WARMUP WORKERS WRK_THREADS RATE WRK2_THREADS; do
    value="${!value_name}"
    case "${value}" in
        ''|*[!0-9]*) echo "--${value_name,,} must be a positive integer, got '${value}'" >&2; exit 2 ;;
    esac
done
if [ "${WORKERS}" -lt 1 ] || [ "${WRK_THREADS}" -lt 1 ] || [ "${WRK2_THREADS}" -lt 1 ]; then
    echo "--workers, --wrk-threads and --wrk2-threads must be at least 1" >&2
    exit 2
fi
if [ "${RATE}" -lt 1 ]; then
    echo "--rate must be at least 1" >&2
    exit 2
fi

ROOT="$(cd "${ROOT}" 2>/dev/null && pwd)" || {
    echo "root directory does not exist: ${ROOT}" >&2
    exit 2
}
WWW="${ROOT}/www"
TLS="${ROOT}/tls"
RUN="${ROOT}/run"
RESULTS="${ROOT}/results"
[ -n "${OUT}" ] || OUT="${RESULTS}/edge.json"

# Where the templates live. When the script is piped into `bash -s` there is no
# script file, so fall back to the copy that lives under the benchmark root.
SCRIPT_DIR=""
if [ -n "${BASH_SOURCE[0]:-}" ] && [ -f "${BASH_SOURCE[0]}" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
fi
if [ -z "${REFS}" ]; then
    for candidate in "${SCRIPT_DIR}/reference" "${ROOT}/src/reference" \
                     "${ROOT}/src" "${ROOT}"; do
        if [ -n "${candidate}" ] && [ -f "${candidate}/nginx.conf.in" ]; then
            REFS="${candidate}"
            break
        fi
    done
fi
if [ -z "${REFS}" ] || [ ! -f "${REFS}/nginx.conf.in" ]; then
    echo "cannot find nginx.conf.in; pass --refs DIR" >&2
    exit 2
fi

mkdir -p "${RUN}" "${RESULTS}" "${WWW}" "${TLS}"

# Both CPU lists and both counts reach the servers through the config templates
# and the environment, so a run records exactly the layout it measured.

# ---------------------------------------------------------------------------
# Toolchain: everything from nixpkgs, resolved once
# ---------------------------------------------------------------------------

# wrk2 is resolved in its own nix shell, because its package installs a binary
# named wrk2 that would otherwise be shadowed by wrk 4.2 on PATH. It reports
# itself as "wrk 4.0.0" (it is a fork), so the recorded version string is
# wrk2's own.
resolve_tools() {
    local listing
    listing="$(nix shell nixpkgs#nginx nixpkgs#h2o nixpkgs#wrk nixpkgs#curl \
                    nixpkgs#jq nixpkgs#openssl nixpkgs#gawk -c bash -c '
        for t in nginx h2o wrk curl jq openssl gawk; do
            printf "%s=%s\n" "$t" "$(command -v "$t")"
        done')" || return 1

    local wrk2_source
    wrk2_source="$(nix shell nixpkgs#wrk2 -c bash -c 'command -v wrk2')" || return 1
    if [ -z "${wrk2_source}" ]; then
        return 1
    fi
    TOOL_PATH[wrk2]="${wrk2_source}"

    local line name path
    while IFS='=' read -r name path; do
        [ -n "${name}" ] || continue
        TOOL_PATH["${name}"]="${path}"
        local dir
        dir="$(dirname "${path}")"
        case ":${PATH}:" in
            *":${dir}:"*) ;;
            *) PATH="${dir}:${PATH}" ;;
        esac
    done <<< "${listing}"
    export PATH
}

declare -A TOOL_PATH=()
if ! resolve_tools; then
    echo "failed to resolve tools from nixpkgs" >&2
    exit 1
fi

for required in nginx h2o wrk wrk2 curl jq openssl; do
    if [ -z "${TOOL_PATH[${required}]:-}" ]; then
        echo "missing tool from nixpkgs: ${required}" >&2
        exit 1
    fi
done

# ---------------------------------------------------------------------------
# Assets: the three documents, generated deterministically if absent
# ---------------------------------------------------------------------------

ensure_assets() {
    local missing=0 f
    for f in api.json index.html app.js; do
        [ -s "${WWW}/${f}" ] || missing=1
    done
    [ -s "${TLS}/cert.pem" ] && [ -s "${TLS}/key.pem" ] || missing=1
    [ "${missing}" -eq 0 ] && return 0

    local generator="${REFS}/gen-assets.sh"
    [ -f "${generator}" ] || generator="${ROOT}/gen-assets.sh"
    if [ ! -f "${generator}" ]; then
        echo "documents or certificate missing under ${ROOT} and no gen-assets.sh found" >&2
        exit 1
    fi
    echo "generating documents and certificate under ${ROOT}" >&2
    SEED="${SEED:-20261216}" bash "${generator}" "${ROOT}" >&2
}

ensure_assets

# ---------------------------------------------------------------------------
# Server table
# ---------------------------------------------------------------------------

ALL_SERVERS="nginx h2o pingora cinch"
# The closed-loop scenarios are the default. rate-1k is a constant-rate scenario
# that only runs when named, because it needs a target rate and a wrk2 thread
# count chosen for the host.
ALL_SCENARIOS="keepalive-1k keepalive-10k keepalive-100k handshake-1k resume-1k"
OPT_IN_SCENARIOS="rate-1k"

server_port() {
    case "$1" in
        nginx) echo 9200 ;;
        h2o) echo 9201 ;;
        pingora) echo 9202 ;;
        cinch) echo 9203 ;;
    esac
}

# Where the Pingora responder binary is. The crate is built wherever it was
# copied to, so accept the benchmark root's own copy or the one that ships next
# to the templates.
pingora_binary() {
    local candidate
    for candidate in "${ROOT}/src/pingora/target/release/edge-pingora" \
                     "${REFS}/pingora/target/release/edge-pingora"; do
        if [ -x "${candidate}" ]; then
            echo "${candidate}"
            return 0
        fi
    done
    return 1
}

server_version() {
    case "$1" in
        nginx) nginx -v 2>&1 | sed 's/^nginx version: //' ;;
        h2o) h2o --version 2>&1 | sed -n 's/^h2o version //p' | head -1 ;;
        pingora)
            if binary="$(pingora_binary)"; then
                "${binary}" --version 2>&1 | head -1
            else
                echo "edge-pingora (not built)"
            fi
            ;;
        cinch)
            if [ -x "${HOME}/cinch-http/server" ]; then
                echo "cinch server binary present"
            else
                echo "cinch server binary absent"
            fi
            ;;
    esac
}

server_tls_library() {
    case "$1" in
        nginx) nginx -V 2>&1 | sed -n 's/^built with \(OpenSSL[^ ]*\).*/\1/p' | head -1 ;;
        h2o) h2o --version 2>&1 | sed -n 's/^OpenSSL: //p' | head -1 ;;
        pingora)
            if binary="$(pingora_binary)"; then
                "${binary}" --version 2>&1 | sed -n 's/^tls: //p' | head -1
            else
                echo "unknown"
            fi
            ;;
        cinch) echo "unknown" ;;
    esac
}

# Text substituted for @RESUMPTION@ in the config templates. Empty means "leave
# the server's defaults alone", which is what resume-1k and every keep-alive
# scenario want.
resumption_config() {
    local name="$1" scenario="$2"
    if ! scenario_requires_full_handshake "${scenario}"; then
        echo ""
        return 0
    fi
    case "${name}" in
        nginx) printf '%s\n' "        ssl_session_tickets off;" "        ssl_session_cache off;" ;;
        h2o) printf '%s\n' "ssl-session-resumption:" "  mode: off" ;;
        *) echo "" ;;
    esac
}

# Replace the @RESUMPTION@ marker line with the scenario's resumption directives,
# or delete it when the server should keep its defaults. This is a second pass
# because sed cannot put a multi-line replacement through a single expression.
expand_resumption() {
    local in_file="$1" block="$2" out_file="$3"
    if [ -z "${block}" ]; then
        grep -v '@RESUMPTION@' "${in_file}" > "${out_file}"
        return $?
    fi
    awk -v block="${block}" '
        /@RESUMPTION@/ { print block; next }
        { print }
    ' "${in_file}" > "${out_file}"
}

# Render the config template for a server into the run directory and print the
# config path. Prints nothing for servers that take no config file.
server_config() {
    local name="$1" port scenario="${2:-}"
    port="$(server_port "${name}")"
    local mime resumption
    mime="$(dirname "$(dirname "${TOOL_PATH[nginx]}")")/conf/mime.types"
    resumption="$(resumption_config "${name}" "${scenario}")"
    local out
    case "${name}" in
        nginx)
            out="${RUN}/nginx-${port}.conf"
            sed -e "s|@PORT@|${port}|g" \
                -e "s|@WWW@|${WWW}|g" \
                -e "s|@TLS@|${TLS}|g" \
                -e "s|@RUN@|${RUN}|g" \
                -e "s|@MIME@|${mime}|g" \
                -e "s|@WORKERS@|${WORKERS}|g" \
                "${REFS}/nginx.conf.in" > "${out}.tmp" || return 1
            expand_resumption "${out}.tmp" "${resumption}" "${out}" || return 1
            echo "${out}"
            ;;
        h2o)
            out="${RUN}/h2o-${port}.conf"
            sed -e "s|@PORT@|${port}|g" \
                -e "s|@WWW@|${WWW}|g" \
                -e "s|@TLS@|${TLS}|g" \
                -e "s|@RUN@|${RUN}|g" \
                -e "s|@WORKERS@|${WORKERS}|g" \
                "${REFS}/h2o.conf.in" > "${out}.tmp" || return 1
            expand_resumption "${out}.tmp" "${resumption}" "${out}" || return 1
            echo "${out}"
            ;;
        *) echo "" ;;
    esac
}

# True when nothing is listening on the port, so a stale process from an earlier
# run cannot make a failed start look like a successful one.
port_free() {
    local port="$1"
    curl -sk --http1.1 --max-time 1 -o /dev/null \
        "https://127.0.0.1:${port}/api.json" 2>/dev/null
    [ "$?" -ne 0 ] && return 0
    return 1
}

# Start a server in the background. Sets SERVER_PID on success; returns non-zero
# when the start command itself fails or the port was already taken.
start_server() {
    local name="$1" scenario="${2:-}" port log pidfile
    port="$(server_port "${name}")"
    log="${RUN}/${name}-${port}.log"
    pidfile="${RUN}/${name}-${port}.pid"
    rm -f "${pidfile}"
    : > "${log}"

    if ! port_free "${port}"; then
        echo "port ${port} already answers before ${name} started" >> "${log}"
        return 1
    fi

    case "${name}" in
        nginx)
            local conf
            conf="$(server_config nginx "${scenario}")" || return 1
            # setsid forks, so $! is the short lived parent. The child writes its
            # own pid, which is the session and process group id every worker
            # inherits; that is the group the CPU sampler sums over.
            setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
                taskset -c "${SERVER_CPUS}" nginx -c "${conf}" \
                -e "${RUN}/nginx-error.log" -g "daemon off;" \
                >> "${log}" 2>&1 &
            ;;
        h2o)
            local conf
            conf="$(server_config h2o "${scenario}")" || return 1
            setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
                taskset -c "${SERVER_CPUS}" h2o -m worker -c "${conf}" \
                >> "${log}" 2>&1 &
            ;;
        pingora)
            local bin
            bin="$(pingora_binary)" || return 1
            # The responder takes its worker count from EDGE_WORKERS, so the
            # binary needs no rebuild when the layout changes.
            local no_resumption=0
            if scenario_requires_full_handshake "${scenario}"; then
                no_resumption=1
            fi
            EDGE_RUN_DIR="${RUN}" EDGE_WORKERS="${WORKERS}" \
                EDGE_NO_RESUMPTION="${no_resumption}" \
                setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
                taskset -c "${SERVER_CPUS}" \
                "${bin}" "${port}" "${WWW}" "${TLS}/cert.pem" "${TLS}/key.pem" \
                >> "${log}" 2>&1 &
            ;;
        cinch)
            local bin="${HOME}/cinch-http/server"
            [ -x "${bin}" ] || return 1
            local -a options=()
            if scenario_requires_full_handshake "${scenario}"; then
                options+=(no-tickets)
            fi
            setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
                taskset -c "${SERVER_CPUS}" \
                "${bin}" "${port}" "${WORKERS}" "${WWW}" \
                "${TLS}/cert.pem" "${TLS}/key.pem" "${options[@]}" \
                >> "${log}" 2>&1 &
            ;;
        *) return 1 ;;
    esac

    # Wait for the child to publish its pid, then check that it is still alive:
    # a start command that dies immediately (missing binary, bad config) shows up
    # here rather than in the TLS probe.
    local waited=0
    while [ "${waited}" -lt 50 ] && [ ! -s "${pidfile}" ]; do
        sleep 0.1
        waited=$((waited + 1))
    done
    SERVER_PID="$(cat "${pidfile}" 2>/dev/null)"
    if [ -z "${SERVER_PID}" ] || ! kill -0 "${SERVER_PID}" 2>/dev/null; then
        return 1
    fi
    return 0
}

# Poll the port with a TLS request until it answers or the deadline passes.
wait_for_tls() {
    local port="$1" deadline="$2" code
    local start="${SECONDS}"
    while [ $((SECONDS - start)) -lt "${deadline}" ]; do
        code="$(curl -sk --http1.1 --max-time 1 -o /dev/null -w '%{http_code}' \
            "https://127.0.0.1:${port}/api.json" 2>/dev/null)"
        if [ -n "${code}" ] && [ "${code}" != "000" ]; then
            return 0
        fi
        sleep 0.2
    done
    return 1
}

stop_server() {
    local pid="$1"
    [ -n "${pid}" ] || return 0
    kill -TERM "${pid}" 2>/dev/null
    # Kill the whole process group if the leader is a session leader.
    kill -TERM -- "-${pid}" 2>/dev/null
    local waited=0
    while [ "${waited}" -lt 100 ]; do
        kill -0 "${pid}" 2>/dev/null || break
        sleep 0.1
        waited=$((waited + 1))
    done
    kill -KILL "${pid}" 2>/dev/null
    kill -KILL -- "-${pid}" 2>/dev/null
    return 0
}

# Wait for a pid that is not this shell's child. `wait` cannot see those, since
# setsid forked, so poll /proc. Echoes the last CPU reading taken while the
# process was still alive, because /proc/<pid>/stat disappears with the process
# and a post-exit read would report zero.
wait_and_sample_cpu() {
    local pid="$1" current
    [ -n "${pid}" ] || { echo 0; return 0; }
    # Sample once before the loop as well: a generator that exits between launch
    # and the first poll would otherwise leave the reading at zero, and the
    # caller's delta would come out negative.
    local last
    last="$(group_cpu_ticks "${pid}")"
    [ -n "${last}" ] || last=0
    while kill -0 "${pid}" 2>/dev/null; do
        current="$(group_cpu_ticks "${pid}")"
        if (( current > last )); then last="${current}"; fi
        sleep 0.25
    done
    echo "${last}"
}

# ---------------------------------------------------------------------------
# Scenario table
# ---------------------------------------------------------------------------

scenario_path() {
    case "$1" in
        keepalive-1k) echo "/api.json" ;;
        keepalive-10k) echo "/index.html" ;;
        keepalive-100k) echo "/app.js" ;;
        handshake-1k) echo "/api.json" ;;
        resume-1k) echo "/api.json" ;;
        rate-1k) echo "/api.json" ;;
    esac
}

scenario_connections() {
    case "$1" in
        handshake-1k) echo 64 ;;
        resume-1k) echo 64 ;;
        *) echo 512 ;;
    esac
}

scenario_mode() {
    case "$1" in
        handshake-1k) echo "close" ;;
        resume-1k) echo "close" ;;
        *) echo "keepalive" ;;
    esac
}

scenario_document() {
    case "$1" in
        keepalive-1k) echo "api.json" ;;
        keepalive-10k) echo "index.html" ;;
        keepalive-100k) echo "app.js" ;;
        handshake-1k) echo "api.json" ;;
        resume-1k) echo "api.json" ;;
        rate-1k) echo "api.json" ;;
    esac
}

# True when the scenario is driven at a fixed rate by wrk2 instead of as fast as
# the server will go by wrk.
scenario_is_rate() {
    [ "$1" = "rate-1k" ]
}

# True when the scenario opens a fresh connection per request, so the TLS
# handshake is on the measured path.
scenario_is_handshake() {
    case "$1" in
        handshake-1k|resume-1k) return 0 ;;
        *) return 1 ;;
    esac
}

# True when the server must be started with session resumption disabled, so that
# every connection in the scenario costs a full handshake. resume-1k exists
# precisely to measure the opposite, so it never disables resumption.
scenario_requires_full_handshake() {
    [ "$1" = "handshake-1k" ]
}

# ---------------------------------------------------------------------------
# Resumption probe
# ---------------------------------------------------------------------------

# Ask the server directly whether a second connection resumes the session the
# first one established. One s_client run sends a request and writes the
# resulting session (including any TLS 1.3 ticket that arrived afterwards) to a
# file; a second run offers that session back and reports "Reused" when the
# server accepted it. This is the same question wrk asks implicitly, since wrk
# keeps its SSL object per connection slot and reconnects with SSL_clear.
#
# Echoes "true", "false", or "unknown". "unknown" means the probe could not
# complete a handshake, which is a harness problem; it is never a substitute for
# "false". A server that issues no ticket writes no session file, and that is a
# positive result rather than a failure: with nothing to resume, every
# connection is a full handshake by construction.
probe_resumption() {
    local port="$1" sess="$2"
    local request="GET /api.json HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"

    rm -f "${sess}"
    local first
    first="$(printf '%b' "${request}" \
        | timeout 10 openssl s_client -connect "127.0.0.1:${port}" -tls1_3 \
            -sess_out "${sess}" -quiet 2>/dev/null)"

    # A completed request proves the handshake happened and the server answered.
    if ! printf '%s\n' "${first}" | grep -q '^HTTP/1'; then
        echo "unknown"
        return 0
    fi

    # No session written means the server handed out no ticket and put nothing in
    # a cache, so a second connection has nothing to offer.
    if [ ! -s "${sess}" ]; then
        echo "false"
        return 0
    fi

    local second
    second="$(printf '%b' "${request}" \
        | timeout 10 openssl s_client -connect "127.0.0.1:${port}" -tls1_3 \
            -ign_eof -sess_in "${sess}" 2>&1)"
    rm -f "${sess}"
    case "${second}" in
        *Reused,*HTTP/1*) echo true ;;
        *New,*HTTP/1*) echo false ;;
        *) echo unknown ;;
    esac
}

# ---------------------------------------------------------------------------
# Unit conversion for wrk's human-readable output
# ---------------------------------------------------------------------------

# wrk prints units ("1.93ms"); wrk2's max arrives as a bare number of
# milliseconds with no unit at all, so a plain numeric value is passed through.
to_ms() {
    case "$1" in
        *us) awk -v v="${1%us}" 'BEGIN { printf "%.4f", v / 1000 }' ;;
        *ms) awk -v v="${1%ms}" 'BEGIN { printf "%.4f", v }' ;;
        *s) awk -v v="${1%s}" 'BEGIN { printf "%.4f", v * 1000 }' ;;
        ''|*[!0-9.]*) echo "0" ;;
        *) awk -v v="$1" 'BEGIN { printf "%.4f", v }' ;;
    esac
}

to_bytes() {
    case "$1" in
        *GB) awk -v v="${1%GB}" 'BEGIN { printf "%.0f", v * 1073741824 }' ;;
        *MB) awk -v v="${1%MB}" 'BEGIN { printf "%.0f", v * 1048576 }' ;;
        *KB) awk -v v="${1%KB}" 'BEGIN { printf "%.0f", v * 1024 }' ;;
        *B) printf '%s' "${1%B}" ;;
        *) echo 0 ;;
    esac
}

# ---------------------------------------------------------------------------
# Run bookkeeping
# ---------------------------------------------------------------------------

RUNS_JSONL="${RUN}/runs.jsonl"
: > "${RUNS_JSONL}"

host_cpu_model() {
    sed -n 's/^model name[[:space:]]*: //p' /proc/cpuinfo | head -1
}

host_facts() {
    jq -n \
        --arg cpu_model "$(host_cpu_model)" \
        --arg kernel "$(uname -r)" \
        --arg os "$(sed -n 's/^PRETTY_NAME="\(.*\)"/\1/p' /etc/os-release)" \
        --arg arch "$(uname -m)" \
        --argjson cpus "$(nproc)" \
        '{cpu_model: $cpu_model, kernel: $kernel, os: $os, arch: $arch, cpus: $cpus}'
}

tool_facts() {
    jq -n \
        --arg nginx "$(server_version nginx)" \
        --arg h2o "$(server_version h2o)" \
        --arg pingora "$(server_version pingora)" \
        --arg wrk "$(wrk --version 2>&1 | head -1)" \
        --arg wrk2 "$("${TOOL_PATH[wrk2]}" --version 2>&1 | head -1)" \
        --arg openssl "$(openssl version)" \
        --arg nginx_openssl "$(server_tls_library nginx)" \
        --arg h2o_openssl "$(server_tls_library h2o)" \
        --arg pingora_openssl "$(server_tls_library pingora)" \
        --arg nginx_store "$(dirname "$(dirname "${TOOL_PATH[nginx]}")")" \
        --arg h2o_store "$(dirname "$(dirname "${TOOL_PATH[h2o]}")")" \
        --arg wrk_store "$(dirname "$(dirname "${TOOL_PATH[wrk]}")")" \
        '{nginx: $nginx, h2o: $h2o, pingora: $pingora, wrk: $wrk, wrk2: $wrk2,
          openssl_cli: $openssl,
          tls_libraries: {nginx: $nginx_openssl, h2o: $h2o_openssl, pingora: $pingora_openssl},
          nix_store_paths: {nginx: $nginx_store, h2o: $h2o_store, wrk: $wrk_store}}'
}

asset_facts() {
    local name path
    local -a pairs=()
    for name in api.json index.html app.js; do
        path="${WWW}/${name}"
        pairs+=("$(jq -n --arg n "${name}" --argjson b "$(wc -c < "${path}")" \
            --arg h "$(sha256sum "${path}" | cut -d' ' -f1)" \
            '{key: $n, value: {bytes: $b, sha256: $h}}')")
    done
    printf '%s\n' "${pairs[@]}" | jq -s 'from_entries'
}

workload_facts() {
    jq -n \
        --argjson rounds "${ROUNDS}" \
        --argjson duration "${DURATION}" \
        --argjson warmup "${WARMUP}" \
        --argjson assets "$(asset_facts)" \
        --argjson request_bytes "${REQUEST_BYTES:-0}" \
        --arg server_cpus "${SERVER_CPUS}" \
        --arg client_cpus "${CLIENT_CPUS}" \
        --argjson workers "${WORKERS}" \
        --argjson wrk_threads "${WRK_THREADS}" \
        --argjson rate "${RATE}" \
        --argjson wrk2_threads "${WRK2_THREADS}" \
        --argjson selected "$(printf '%s\n' "${SCENARIOS[@]}" | jq -R . | jq -s .)" \
        '{
          protocol: "HTTP/1.1 over TLS 1.3, no pipelining",
          tls: {version: "TLS 1.3", ciphersuite: "TLS_AES_128_GCM_SHA256", group: "X25519"},
          rounds: $rounds,
          duration_seconds: $duration,
          warmup_seconds: $warmup,
          request_bytes: $request_bytes,
          workers: $workers,
          server_cpus: $server_cpus,
          client_cpus: $client_cpus,
          wrk: {threads: $wrk_threads, latency: true, handshake_groups: "X25519"},
          constant_rate: {target_requests_per_sec: $rate, wrk2_threads: $wrk2_threads},
          assets: $assets,
          scenarios: [
            {name: "keepalive-1k", path: "/api.json", connections: 512, mode: "keepalive"},
            {name: "keepalive-10k", path: "/index.html", connections: 512, mode: "keepalive"},
            {name: "keepalive-100k", path: "/app.js", connections: 512, mode: "keepalive"},
            {name: "handshake-1k", path: "/api.json", connections: 64, mode: "close",
             resumption: "disabled, so every request is a full TLS 1.3 handshake"},
            {name: "resume-1k", path: "/api.json", connections: 64, mode: "close",
             resumption: "tickets enabled, at least 98% of timed handshakes resumed"},
            {name: "rate-1k", path: "/api.json", connections: 512, mode: "keepalive"}
          ] | map(select(.name as $name | $selected | index($name))
              | (if .name == "rate-1k" then $wrk2_threads else $wrk_threads end) as $threads
              | . + {active_connections: ((.connections / $threads | floor) * $threads)})
        }'
}

# CPU accounting. Both sides of the benchmark are process groups: the server is
# started under setsid, and so is wrk, so each group's utime+stime is exactly the
# CPU that side consumed. Reading /proc/<pid>/stat fields 14 and 15 and summing
# them over the group covers worker processes as well as threads, because a
# process's utime/stime already include all of its threads.
CLK_TCK="$(getconf CLK_TCK 2>/dev/null || echo 100)"

# Total utime+stime, in clock ticks, for every process in a process group.
group_cpu_ticks() {
    local pgid="$1"
    # A process can exit after glob expansion. A missing, unrelated stat file
    # must not abort awk and turn an entire group sample into an empty string.
    awk -v pgid="${pgid}" '
        BEGIN {
            for (i = 1; i < ARGC; i++) {
                if ((getline < ARGV[i]) > 0) {
                    sub(/^.*\) */, "")
                    if ($3 == pgid) total += $12 + $13
                }
                close(ARGV[i])
            }
            print total + 0
            exit
        }
    ' /proc/[0-9]*/stat
}

# Ticks converted to "cores busy over the window".
# A delta can only be negative if a reading was missed, which is not a
# measurement of anything; report zero rather than a negative core count.
ticks_to_cores() {
    local ticks="$1" window="$2"
    awk -v t="${ticks}" -v hz="${CLK_TCK}" -v w="${window}" \
        'BEGIN { if (w <= 0 || t < 0) { print "0.0000" } else { printf "%.4f", t / hz / w } }'
}

# Launch the load generator in its own process group. Sets WRK_PID. The closed
# loop scenarios use wrk 4.2; rate-1k uses wrk2, which is told a total rate and
# corrects its histogram for coordinated omission.
launch_wrk() {
    local port="$1" scenario="$2" duration="$3" out_file="$4"
    local url="https://127.0.0.1:${port}$(scenario_path "${scenario}")"
    local pidfile="${RUN}/wrk.pid"
    rm -f "${pidfile}"

    local generator threads
    local -a instrumentation=()
    if scenario_is_handshake "${scenario}"; then
        instrumentation=(env "OPENSSL_CONF=${RUN}/wrk-tls.cnf" "LD_PRELOAD=${RUN}/wrk-handshakes.so")
    fi
    if scenario_is_rate "${scenario}"; then
        generator="${TOOL_PATH[wrk2]}"
        threads="${WRK2_THREADS}"
    else
        generator="$(command -v wrk)"
        threads="${WRK_THREADS}"
    fi

    # Same reason as the servers: setsid forks, so the pid that matters is the
    # session leader's, which is also the generator's process group.
    if scenario_is_rate "${scenario}"; then
        setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
            taskset -c "${CLIENT_CPUS}" "${generator}" -t"${threads}" \
            -c"$(scenario_connections "${scenario}")" \
            -d"${duration}" -R"${RATE}" --latency -s "${REFS}/browser.lua" \
            "${url}" "$(scenario_mode "${scenario}")" > "${out_file}" 2>&1 &
    else
        setsid bash -c 'echo $$ > "$0"; exec "$@"' "${pidfile}" \
            taskset -c "${CLIENT_CPUS}" "${instrumentation[@]}" "${generator}" -t"${threads}" \
            -c"$(scenario_connections "${scenario}")" \
            -d"${duration}" --latency -s "${REFS}/browser.lua" \
            "${url}" "$(scenario_mode "${scenario}")" > "${out_file}" 2>&1 &
    fi

    local waited=0
    while [ "${waited}" -lt 50 ] && [ ! -s "${pidfile}" ]; do
        sleep 0.05
        waited=$((waited + 1))
    done
    WRK_PID="$(cat "${pidfile}" 2>/dev/null)"
}

# Parse one wrk report into "key=value" lines.
parse_wrk() {
    local report="$1"
    # wrk pads its latency distribution lines with leading spaces, so match the
    # percentile token rather than a column position.
    awk '
        /^Requests\/sec:/       { print "rps=" $2 }
        /^Transfer\/sec:/       { print "transfer=" $2 }
        /^ +[0-9]+ requests in/ { print "requests=" $1 }
        /^ +50% /               { print "p50=" $2 }
        /^ +90% /               { print "p90=" $2 }
        /^ +99% /               { print "p99=" $2 }
        /^ +Socket errors:/     { gsub(/,/, ""); print "err_connect=" $4; print "err_read=" $6; print "err_write=" $8; print "err_timeout=" $10 }
        /^ +Non-2xx or 3xx responses:/ { print "non2xx=" $NF }
        /^ +Request bytes:/ { print "request_bytes=" $2 }
    ' "${report}"
}

# wrk2 prints an HdrHistogram distribution. Its percentile lines are
# "  99.000%    1.93ms" with no column padding, and the max arrives on the
# "#[Max = ...]" summary line. Percentiles are corrected for coordinated
# omission, which is the whole reason this scenario exists.
parse_wrk2() {
    local report="$1"
    awk '
        /^Requests\/sec:/       { print "rps=" $2 }
        /^Transfer\/sec:/       { print "transfer=" $2 }
        /^ +[0-9]+ requests in/ { print "requests=" $1 }
        /^ *50\.000%/           { print "p50=" $2 }
        /^ *90\.000%/           { print "p90=" $2 }
        /^ *99\.000%/           { print "p99=" $2 }
        /^ *99\.900%/           { print "p999=" $2 }
        # wrk2 pads this line as "#[Max     =       36.160, Total count ...]", so
        # the value is field 3 after the "=" token, not a fixed column.
        /^#\[Max *=/            { gsub(/,/, ""); print "max=" $3 }
        /^ +Socket errors:/     { gsub(/,/, ""); print "err_connect=" $4; print "err_read=" $6; print "err_write=" $8; print "err_timeout=" $10 }
        /^ +Non-2xx or 3xx responses:/ { print "non2xx=" $NF }
        /^ +Request bytes:/     { print "request_bytes=" $2 }
    ' "${report}"
}

# Run the generator to completion and echo "key=value" lines parsed from its
# report. The parser depends on which generator the scenario uses.
run_wrk() {
    local port="$1" scenario="$2" duration="$3"
    launch_wrk "${port}" "${scenario}" "${duration}" "${RUN}/wrk-last.txt"
    wait_and_sample_cpu "${WRK_PID}" > /dev/null
    if scenario_is_rate "${scenario}"; then
        parse_wrk2 "${RUN}/wrk-last.txt"
    else
        parse_wrk "${RUN}/wrk-last.txt"
    fi
}

record_run() {
    local server="$1" scenario="$2" round="$3" loadavg="$4" wrk_fields="$5" \
        verify_status="$6" verify_bytes="$7" expected_bytes="$8" headers_file="$9" \
        tls_line="${10}" server_cores="${11}" client_cores="${12}" resumed="${13}" \
        order="${14:-}"

    local rps=0 transfer=0 requests=0 p50=0 p90=0 p99=0 p999=0 max=0
    local err_connect=0 err_read=0 err_write=0 err_timeout=0 non2xx=0
    local key value
    while IFS='=' read -r key value; do
        case "${key}" in
            rps) rps="${value}" ;;
            transfer) transfer="$(to_bytes "${value}")" ;;
            requests) requests="${value}" ;;
            p50) p50="$(to_ms "${value}")" ;;
            p90) p90="$(to_ms "${value}")" ;;
            p99) p99="$(to_ms "${value}")" ;;
            p999) p999="$(to_ms "${value}")" ;;
            max) max="$(to_ms "${value}")" ;;
            err_connect) err_connect="${value}" ;;
            err_read) err_read="${value}" ;;
            err_write) err_write="${value}" ;;
            err_timeout) err_timeout="${value}" ;;
            non2xx) non2xx="${value}" ;;
            request_bytes) REQUEST_BYTES="${value}" ;;
        esac
    done <<< "${wrk_fields}"

    jq -nc \
        --arg server "${server}" \
        --arg scenario "${scenario}" \
        --argjson round "${round}" \
        --argjson loadavg "${loadavg}" \
        --argjson rps "${rps:-0}" \
        --argjson transfer "${transfer:-0}" \
        --argjson requests "${requests:-0}" \
        --argjson p50 "${p50:-0}" \
        --argjson p90 "${p90:-0}" \
        --argjson p99 "${p99:-0}" \
        --argjson p999 "${p999:-0}" \
        --argjson max "${max:-0}" \
        --argjson target_rate "${RATE}" \
        --argjson is_rate "$(scenario_is_rate "${scenario}" && echo true || echo false)" \
        --argjson err_connect "${err_connect:-0}" \
        --argjson err_read "${err_read:-0}" \
        --argjson err_write "${err_write:-0}" \
        --argjson err_timeout "${err_timeout:-0}" \
        --argjson non2xx "${non2xx:-0}" \
        --argjson verify_status "${verify_status:-0}" \
        --argjson verify_bytes "${verify_bytes:-0}" \
        --argjson expected_bytes "${expected_bytes:-0}" \
        --arg tls "${tls_line}" \
        --arg resumed "${resumed}" \
        --argjson handshakes "${handshakes}" \
        --arg order "${order}" \
        --argjson server_cores "${server_cores:-0}" \
        --argjson client_cores "${client_cores:-0}" \
        --rawfile headers "${headers_file}" \
        '{
          server: $server, scenario: $scenario, round: $round,
          order: $order,
          loadavg_1m: $loadavg,
          requests_per_sec: $rps,
          transfer_per_sec_bytes: $transfer,
          requests_total: $requests,
          latency_ms: {p50: $p50, p90: $p90, p99: $p99, p99_9: $p999, max: $max},
          server_cpu_cores: $server_cores,
          client_cpu_cores: $client_cores,
          requests_per_server_core_second:
            (if $server_cores > 0 then ($rps / $server_cores) else 0 end),
          socket_errors: {connect: $err_connect, read: $err_read, write: $err_write, timeout: $err_timeout},
          socket_errors_total: ($err_connect + $err_read + $err_write + $err_timeout),
          non_2xx: $non2xx,
          constant_rate: (
            if $is_rate then
              {target_requests_per_sec: $target_rate,
               achieved_fraction: (if $target_rate > 0 then ($rps / $target_rate) else 0 end),
               sustained: ($rps >= ($target_rate * 0.98))}
            else null end),
          verify: {
            status: $verify_status,
            body_bytes: $verify_bytes,
            expected_bytes: $expected_bytes,
            body_matches: ($verify_bytes == $expected_bytes and $expected_bytes > 0),
            tls: $tls,
            wrk_handshakes: $handshakes,
            resumed: (if $resumed == "true" then true
                      elif $resumed == "false" then false
                      else null end),
            response_headers: $headers
          }
        }' >> "${RUNS_JSONL}"
}

# ---------------------------------------------------------------------------
# Main loop
# ---------------------------------------------------------------------------

# The defaults are space separated and the command line form is comma separated,
# so normalise commas to spaces before splitting. Splitting on "," alone would
# treat the whole default list as one unknown name.
selected_servers() {
    local list="${SERVERS_ARG:-${ALL_SERVERS}}" item name
    list="${list//,/ }"
    for item in ${list}; do
        name="$(echo "${item}" | tr -d '[:space:]')"
        [ -n "${name}" ] || continue
        case " ${ALL_SERVERS} " in
            *" ${name} "*) echo "${name}" ;;
            *) echo "unknown server: ${name}" >&2; exit 2 ;;
        esac
    done
}

selected_scenarios() {
    local list="${SCENARIOS_ARG:-${ALL_SCENARIOS}}" item name
    list="${list//,/ }"
    for item in ${list}; do
        name="$(echo "${item}" | tr -d '[:space:]')"
        [ -n "${name}" ] || continue
        case " ${ALL_SCENARIOS} ${OPT_IN_SCENARIOS} " in
            *" ${name} "*) echo "${name}" ;;
            *) echo "unknown scenario: ${name}" >&2; exit 2 ;;
        esac
    done
}

mapfile -t SERVERS < <(selected_servers)
mapfile -t SCENARIOS < <(selected_scenarios)
[ "${#SERVERS[@]}" -gt 0 ] || { echo "no servers selected" >&2; exit 2; }
[ "${#SCENARIOS[@]}" -gt 0 ] || { echo "no scenarios selected" >&2; exit 2; }

# Request size, for the record. The first wrk run reports the exact byte count
# the Lua script produced; this is the fallback for a matrix where every server
# is skipped.
request_size_estimate() {
    {
        printf 'GET /api.json HTTP/1.1\r\n'
        printf 'Host: localhost\r\n'
        printf 'User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36\r\n'
        printf 'Accept: text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8\r\n'
        printf 'Accept-Language: en-US,en;q=0.9\r\n'
        printf 'Accept-Encoding: identity\r\n'
        printf 'Referer: https://localhost/index.html\r\n'
        printf 'Cookie: session=8f2b1c4e7a9d0f3b5e6c1a2d4f7b8e9c; theme=dark; consent=1; visitor=2f6d1a8c4b7e9f0a3c5d7e1b9f2a4c6e\r\n'
        printf 'Sec-Fetch-Dest: script\r\n'
        printf 'Sec-Fetch-Mode: no-cors\r\n'
        printf 'Sec-Fetch-Site: same-origin\r\n'
        printf 'Upgrade-Insecure-Requests: 1\r\n'
        printf 'sec-ch-ua: "Chromium";v="131", "Not_A Brand";v="24"\r\n'
        printf 'sec-ch-ua-mobile: ?0\r\n'
        printf 'sec-ch-ua-platform: "Linux"\r\n'
        printf '\r\n'
    } | wc -c | tr -d ' '
}
REQUEST_BYTES="$(request_size_estimate)"

SKIPPED_JSONL="${RUN}/skipped.jsonl"
: > "${SKIPPED_JSONL}"
ACTIVE_SERVERS=()

cleanup() {
    local pid
    for pid in "${ACTIVE_SERVERS[@]:-}"; do
        [ -n "${pid}" ] && stop_server "${pid}"
    done
}
trap cleanup EXIT INT TERM

for scenario in "${SCENARIOS[@]}"; do
    if scenario_is_handshake "${scenario}"; then
        # All servers negotiate X25519. Don't spend client CPU generating
        # a second, unused ML-KEM keypair on every connection.
        cat > "${RUN}/wrk-tls.cnf" <<'EOF'
openssl_conf = init
[init]
ssl_conf = ssl
[ssl]
system_default = client
[client]
Groups = X25519
EOF
        headers="$(nix build --no-link --print-out-paths nixpkgs#openssl.dev)"
        nix shell nixpkgs#gcc -c gcc -shared -fPIC -O2 -I"${headers}/include" \
            "${REFS}/wrk-handshakes.c" -ldl -o "${RUN}/wrk-handshakes.so" || exit 1
        break
    fi
done

echo "benchmark root: ${ROOT}" >&2
echo "templates:      ${REFS}" >&2
echo "servers:        ${SERVERS[*]}" >&2
echo "scenarios:      ${SCENARIOS[*]}" >&2
echo "rounds:         ${ROUNDS} (duration ${DURATION}s, warm-up ${WARMUP}s)" >&2
echo "layout:         server cpus ${SERVER_CPUS} x ${WORKERS} workers, client cpus ${CLIENT_CPUS} x ${WRK_THREADS} wrk threads / ${WRK2_THREADS} wrk2 threads" >&2
echo "rate-1k:        target ${RATE} req/s total when selected" >&2
echo "request bytes:  ${REQUEST_BYTES}" >&2

ROUND_ORDERS=()

# Server order is rotated by round so that over n rounds every server occupies
# every position. On a laptop-class CPU with a powersave governor, whichever
# server runs last in a round runs on the hottest machine, which is worth
# several percent, and a fixed order would hand that to one server every round.
for round in $(seq 1 "${ROUNDS}"); do
    n_servers="${#SERVERS[@]}"
    start_index=$(( (round - 1) % n_servers ))
    round_order=()
    for offset in $(seq 0 $((n_servers - 1))); do
        round_order+=("${SERVERS[$(( (start_index + offset) % n_servers ))]}")
    done
    order_string="${round_order[*]}"
    echo "round ${round}/${ROUNDS} order: ${order_string}" >&2
    ROUND_ORDERS+=("$(jq -nc --argjson round "${round}" --arg order "${order_string}" \
        '{round: $round, order: ($order | split(" "))}')")

    for scenario in "${SCENARIOS[@]}"; do
        for server in "${round_order[@]}"; do
            port="$(server_port "${server}")"
            document="$(scenario_document "${scenario}")"
            expected_bytes="$(wc -c < "${WWW}/${document}")"
            label="round ${round}/${ROUNDS} ${scenario} ${server}"

            # Start.
            if ! start_server "${server}" "${scenario}"; then
                reason="start command failed (see ${RUN}/${server}-${port}.log)"
                echo "${label}: SKIP, ${reason}" >&2
                jq -nc --arg server "${server}" --arg scenario "${scenario}" \
                    --arg reason "${reason}" \
                    '{server: $server, scenario: $scenario, reason: $reason}' \
                    >> "${SKIPPED_JSONL}"
                stop_server "${SERVER_PID:-}"
                continue
            fi
            pid="${SERVER_PID}"
            ACTIVE_SERVERS+=("${pid}")

            if ! wait_for_tls "${port}" 5; then
                reason="no TLS answer on port ${port} within 5s (see ${RUN}/${server}-${port}.log)"
                echo "${label}: SKIP, ${reason}" >&2
                jq -nc --arg server "${server}" --arg scenario "${scenario}" \
                    --arg reason "${reason}" \
                    '{server: $server, scenario: $scenario, reason: $reason}' \
                    >> "${SKIPPED_JSONL}"
                stop_server "${pid}"
                continue
            fi

            # Warm-up, discarded.
            run_wrk "${port}" "${scenario}" "${WARMUP}" > /dev/null

            loadavg="$(awk '{print $1}' /proc/loadavg)"

            # Timed run, with both sides' CPU measured over the same window. The
            # server's group is its pid (it is a session leader); wrk is launched
            # the same way, so both pgids are their own leader pids.
            server_ticks_before="$(group_cpu_ticks "${pid}")"
            timed_start="$(date +%s.%N)"
            launch_wrk "${port}" "${scenario}" "${DURATION}" "${RUN}/wrk-last.txt"
            wrk_ticks_before="$(group_cpu_ticks "${WRK_PID}")"
            wrk_ticks_after="$(wait_and_sample_cpu "${WRK_PID}")"
            timed_end="$(date +%s.%N)"
            server_ticks_after="$(group_cpu_ticks "${pid}")"

            window="$(awk -v a="${timed_start}" -v b="${timed_end}" 'BEGIN { printf "%.4f", b - a }')"
            server_cores="$(ticks_to_cores "$((server_ticks_after - server_ticks_before))" "${window}")"
            client_cores="$(ticks_to_cores "$((wrk_ticks_after - wrk_ticks_before))" "${window}")"
            if scenario_is_rate "${scenario}"; then
                wrk_fields="$(parse_wrk2 "${RUN}/wrk-last.txt")"
            else
                wrk_fields="$(parse_wrk "${RUN}/wrk-last.txt")"
            fi

            # Verification: one plain curl gives the status, the body length and
            # the header block; a second one records the negotiated TLS
            # parameters so the JSON proves the handshake, not just the body.
            headers_file="${RUN}/headers-${server}-${scenario}.txt"
            verify_out="$(curl -sk --http1.1 -D "${headers_file}" \
                -o "${RUN}/body-${server}-${scenario}.bin" \
                -w '%{http_code} %{size_download}' \
                "https://127.0.0.1:${port}$(scenario_path "${scenario}")")"
            verify_status="${verify_out%% *}"
            verify_bytes="${verify_out##* }"
            if [ "${verify_status}" != 200 ] || ! cmp -s "${RUN}/body-${server}-${scenario}.bin" "${WWW}/${document}"; then
                echo "${label}: FAIL, wrong status or response bytes" >&2
                exit 1
            fi
            tls_line="$(curl -skv --tlsv1.3 -o /dev/null \
                "https://127.0.0.1:${port}$(scenario_path "${scenario}")" 2>&1 \
                | sed -n 's/^\* SSL connection using //p' | head -1)"

            # Keep the independent session probe separate from the timed client's counts.
            resumed="unknown"
            handshakes=null
            if scenario_is_handshake "${scenario}"; then
                read -r full reused unexpected < <(awk '/^handshakes:/ {print $2, $4, $6}' "${RUN}/wrk-last.txt")
                echo "${label}: wrk ${full} full, ${reused} resumed, ${unexpected} unexpected" >&2
                if [[ ! "${full}:${reused}:${unexpected}" =~ ^[0-9]+:[0-9]+:0$ ]] ||
                    (( full + reused == 0 )) ||
                    { scenario_requires_full_handshake "${scenario}" && (( reused != 0 )); } ||
                    { [[ "${scenario}" == resume-1k ]] && (( 100 * reused < 98 * (full + reused) )); }; then
                    echo "${label}: invalid TLS handshake counts" >&2
                    exit 1
                fi
                handshakes="{\"full\":${full},\"resumed\":${reused}}"
                resumed="$(probe_resumption "${port}" "${RUN}/sess-${server}-${scenario}.pem")"
            fi

            record_run "${server}" "${scenario}" "${round}" "${loadavg}" \
                "${wrk_fields}" "${verify_status}" "${verify_bytes}" \
                "${expected_bytes}" "${headers_file}" "${tls_line}" \
                "${server_cores}" "${client_cores}" "${resumed}" "${order_string}"

            rps_line="$(printf '%s\n' "${wrk_fields}" | sed -n 's/^rps=//p')"
            echo "${label}: ${rps_line} req/s, server ${server_cores} cores, client ${client_cores} cores, resumed ${resumed}, load ${loadavg}" >&2

            # handshake-1k is only meaningful if no session was resumed. A server
            # that resumes anyway is measuring something else, so stop rather
            # than publish a mislabelled row.
            if scenario_is_handshake "${scenario}" && { [ "${resumed}" = unknown ] ||
                { scenario_requires_full_handshake "${scenario}" && [ "${resumed}" != false ]; } ||
                { [[ "${scenario}" == resume-1k ]] && [ "${resumed}" != true ]; }; }; then
                echo "${label}: FAIL, cannot verify handshake mode (resumed=${resumed})" >&2
                stop_server "${pid}"
                ACTIVE_SERVERS=()
                exit 1
            fi

            stop_server "${pid}"
            # Drop the pid from the active list.
            ACTIVE_SERVERS=()
            sleep 0.5
        done
    done
done

# ---------------------------------------------------------------------------
# Assemble the JSON
# ---------------------------------------------------------------------------

SKIPPED="$(jq -s '.' "${SKIPPED_JSONL}")"

SUMMARY="$(jq -sc '
    group_by(.server)
    | map({
        key: .[0].server,
        value: (group_by(.scenario) | map({
            key: .[0].scenario,
            value: {
              median: (map(.requests_per_sec) | sort | .[length / 2 | floor]),
              min: (map(.requests_per_sec) | min),
              max: (map(.requests_per_sec) | max),
              rounds: (map(.requests_per_sec)),
              median_p50_ms: (map(.latency_ms.p50) | sort | .[length / 2 | floor]),
              median_p90_ms: (map(.latency_ms.p90) | sort | .[length / 2 | floor]),
              median_p99_ms: (map(.latency_ms.p99) | sort | .[length / 2 | floor]),
              median_p99_9_ms: (map(.latency_ms.p99_9) | sort | .[length / 2 | floor]),
              median_max_ms: (map(.latency_ms.max) | sort | .[length / 2 | floor]),
              target_requests_per_sec: (map(.constant_rate.target_requests_per_sec) | first),
              rate_sustained: (map(.constant_rate.sustained) | all),
              # For the handshake scenarios: did any round resume a session? A
              # handshake-1k row with resumed true is not measuring full
              # handshakes, and the runner exits before writing that anyway.
              resumed: .[0].verify.resumed,
              full_handshakes: (map(.verify.wrk_handshakes.full) | add),
              resumed_handshakes: (map(.verify.wrk_handshakes.resumed) | add),
              socket_errors_total: (map(.socket_errors_total) | add),
              non_2xx_total: (map(.non_2xx) | add),
              median_server_cpu_cores:
                (map(.server_cpu_cores) | sort | .[length / 2 | floor]),
              median_client_cpu_cores:
                (map(.client_cpu_cores) | sort | .[length / 2 | floor]),
              median_requests_per_server_core_second:
                (map(.requests_per_server_core_second) | sort | .[length / 2 | floor]),
              all_bodies_matched: (map(.verify.body_matches) | all)
            }
        }) | from_entries)
    })
    | from_entries' "${RUNS_JSONL}")"

SERVER_FACTS="$(jq -nc \
    --arg nginx "$(server_version nginx)" \
    --arg h2o "$(server_version h2o)" \
    --arg pingora "$(server_version pingora)" \
    --argjson skipped "${SKIPPED}" \
    --argjson selected "$(printf '%s\n' "${SERVERS[@]}" | jq -R . | jq -s .)" \
    --argjson orders "$(printf '%s\n' "${ROUND_ORDERS[@]:-}" | jq -s 'map(select(. != null))')" \
    '{
      selected: $selected,
      versions: {nginx: $nginx, h2o: $h2o, pingora: $pingora, cinch: "see cinch entry"},
      round_orders: $orders,
      skipped: $skipped
    }')"

jq -n \
    --arg generated_at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --argjson host "$(host_facts)" \
    --argjson tools "$(tool_facts)" \
    --argjson workload "$(workload_facts)" \
    --argjson servers "${SERVER_FACTS}" \
    --slurpfile runs "${RUNS_JSONL}" \
    --argjson summary "${SUMMARY}" \
    '{
      generated_at: $generated_at,
      host: $host,
      tools: $tools,
      workload: $workload,
      servers: $servers,
      runs: $runs,
      summary: $summary
    }' > "${OUT}.tmp" && mv "${OUT}.tmp" "${OUT}"

echo "wrote ${OUT}" >&2
echo "  runs: $(jq '.runs | length' "${OUT}"), skipped: $(jq '.servers.skipped | length' "${OUT}")" >&2
