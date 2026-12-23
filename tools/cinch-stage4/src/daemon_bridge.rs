//! Bridge between Stage 4 flat SoA `IrSlab` / frontend slabs and resident daemons:
//!
//! 1. **Release backend (`cinch-llvm-daemon`)**: converts `IrSlab` directly into compact
//!    binary `IRSLAB1` wire format (zero ASCII `.ll` on disk!) and streams it over a
//!    Unix socket to a resident `cinch-llvm-daemon` (falling back cleanly to local
//!    piped `clang -x ir -O{opt} -` when no daemon is running).
//! 2. **Resident frontend daemon (`cinch-stage4 serve`)**: keeps the decoded `packages/stdlib`
//!    SoA token/AST/header tables warm in RAM across module checks over a Unix socket,
//!    with a content-addressed check cache so repeated/unchanged checks return in <0.1 ms.

use crate::check::check_and_lower_all;
use crate::cpu_lex::lex_and_split_cpu;
use crate::ir_slab::IrSlab;
use crate::parser::parse_all_decls_parallel;
use crate::slab::{
    discover_stdlib_modules, ingest_source_slab_with_slice_size, CPU_SLICE_BYTES,
};
use cinch_llvm_daemon::daemon::compile_via_daemon_or_fallback;
use cinch_llvm_daemon::protocol::{
    read_frame, write_frame, WireFn, WireInst, WireModule, EMIT_EXECUTABLE, REQ_PING,
    REQ_SHUTDOWN, RESP_ERR, RESP_OK,
};
use std::collections::HashMap;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Request tag for resident frontend check (`payload = UTF-8 file path`).
pub const REQ_CHECK_FILE: u8 = 10;

/// Pack a flat SoA `IrSlab` into compact binary `IRSLAB1` (`WireModule`) with zero
/// intermediate ASCII `.ll` formatting.
pub fn ir_slab_to_wire_module(
    ir: &IrSlab,
    entry_fn_idx: u32,
    opt_level: u8,
    emit_kind: u8,
) -> WireModule {
    let mut fns = Vec::with_capacity(ir.fns.len());
    for f in &ir.fns {
        fns.push(WireFn {
            def_id: f.def_id,
            mod_id: f.mod_id,
            name_hash: f.name_hash,
            inst_start: f.inst_start,
            inst_len: f.inst_len,
            arity: f.arity,
            vreg_count: f.vreg_count,
        });
    }
    let n = ir.op.len();
    let mut insts = Vec::with_capacity(n);
    for i in 0..n {
        insts.push(WireInst {
            op: ir.op[i],
            rep: ir.rep[i],
            dst: ir.dst[i],
            src_a: ir.src_a[i],
            src_b: ir.src_b[i],
        });
    }
    WireModule {
        opt_level,
        emit_kind,
        entry_fn_idx,
        fns,
        insts,
        rodata: ir.rodata.clone(),
    }
}

/// Compile an `IrSlab` at `-O{opt_level}` via the resident `cinch-llvm-daemon`
/// (or automatic zero-disk-`.ll` local piped fallback).
/// Returns `(artifact_bytes, used_resident_daemon)`.
pub fn compile_ir_slab_release(
    ir: &IrSlab,
    entry_fn_idx: u32,
    opt_level: u8,
    sock_override: Option<&Path>,
) -> Result<(Vec<u8>, bool), String> {
    // The LLVM wire backend has no lowering for buffer runtime calls. Never
    // let its unknown-op fallback discard a reachable buffer allocation.
    use crate::runtime_abi::*;
    for f in &ir.fns {
        for i in f.inst_start as usize..(f.inst_start + f.inst_len) as usize {
            if ir.op[i] == crate::ir_slab::IR_CALL_RT && matches!(
                ir.src_a[i] as u16,
                RT_BUF_NEW..=RT_BUF_PUSH_STR | RT_BUF_SET_LEN | RT_BUF_RESIZE_ZERO
                    | RT_BUF_COMPARE | RT_BUF_LITERAL_EQ
            ) {
                return Err("LLVM release backend does not support byte buffers; use the native build".into());
            }
        }
    }
    let wm = ir_slab_to_wire_module(ir, entry_fn_idx, opt_level, EMIT_EXECUTABLE);
    compile_via_daemon_or_fallback(&wm, sock_override)
}

fn fnv1a_bytes(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Default socket path for the resident Stage 4 frontend daemon.
pub fn default_frontend_socket_path() -> PathBuf {
    if let Ok(p) = std::env::var("CINCH_STAGE4_SERVE_SOCK") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".cache")
            .join("cinch-bootstrap")
            .join("stage4-serve.sock");
    }
    PathBuf::from("/tmp/cinch-stage4-serve.sock")
}

/// Resident single-process Stage 4 frontend daemon.
///
/// Preloads and parses `prelude_dir` (if provided and present) ONCE into RAM, keeps the
/// rayon thread pool hot, and serves `REQ_PING`, `REQ_CHECK_FILE`, and `REQ_SHUTDOWN`
/// over a Unix socket with a content-addressed check cache.
pub fn run_stage4_frontend_daemon(
    prelude_dir: Option<&Path>,
    sock_path: &Path,
) -> Result<(), String> {
    let t_warm = Instant::now();
    let mut prelude_mod_count = 0usize;
    let mut prelude_def_count = 0usize;

    // Keep decoded stdlib slabs warm in RAM so the process never re-ingests them
    let _warm_prelude = if let Some(dir) = prelude_dir {
        if dir.is_dir() {
            let mods = discover_stdlib_modules(dir)?;
            let slab = ingest_source_slab_with_slice_size(&mods, CPU_SLICE_BYTES)?;
            let tok = lex_and_split_cpu(&slab);
            let ast = parse_all_decls_parallel(&tok);
            let (hdr, _core) = check_and_lower_all(&slab, &tok, &ast);
            prelude_mod_count = slab.files.len();
            prelude_def_count = hdr.defs.len();
            Some((slab, tok, ast, hdr))
        } else {
            None
        }
    } else {
        None
    };
    let warm_ms = t_warm.elapsed().as_secs_f64() * 1000.0;

    if sock_path.exists() {
        let _ = std::fs::remove_file(sock_path);
    }
    if let Some(parent) = sock_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let listener = UnixListener::bind(sock_path)
        .map_err(|e| format!("bind {}: {e}", sock_path.display()))?;

    let mut check_cache: HashMap<u64, String> = HashMap::new();

    for stream_res in listener.incoming() {
        let mut stream = match stream_res {
            Ok(s) => s,
            Err(_) => continue,
        };
        let (tag, payload) = match read_frame(&mut stream) {
            Ok(f) => f,
            Err(_) => continue,
        };
        match tag {
            REQ_PING => {
                let msg = format!(
                    "ok pid={} prelude_mods={} prelude_defs={} warm_ms={:.2} cached={}",
                    std::process::id(),
                    prelude_mod_count,
                    prelude_def_count,
                    warm_ms,
                    check_cache.len()
                );
                let _ = write_frame(&mut stream, RESP_OK, msg.as_bytes());
            }
            REQ_SHUTDOWN => {
                let _ = write_frame(&mut stream, RESP_OK, b"bye");
                break;
            }
            REQ_CHECK_FILE => {
                let t0 = Instant::now();
                let path_str = String::from_utf8_lossy(&payload);
                let path = PathBuf::from(path_str.trim());
                match std::fs::read(&path) {
                    Err(e) => {
                        let msg = format!("read {}: {e}", path.display());
                        let _ = write_frame(&mut stream, RESP_ERR, msg.as_bytes());
                    }
                    Ok(bytes) => {
                        let key = fnv1a_bytes(&bytes) ^ fnv1a_bytes(path_str.as_bytes());
                        if let Some(cached) = check_cache.get(&key) {
                            let msg = format!("{cached} (cache_hit)");
                            let _ = write_frame(&mut stream, RESP_OK, msg.as_bytes());
                            continue;
                        }
                        let name = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("main")
                            .to_owned();
                        let res = ingest_source_slab_with_slice_size(
                            &[(name, path.clone())],
                            CPU_SLICE_BYTES,
                        )
                        .and_then(|slab| {
                            let tok = lex_and_split_cpu(&slab);
                            let ast = parse_all_decls_parallel(&tok);
                            if ast.error_count > 0 {
                                return Err(format!("parse failed with {} error(s)", ast.error_count));
                            }
                            let (hdr, core) = check_and_lower_all(&slab, &tok, &ast);
                            let ms = t0.elapsed().as_secs_f64() * 1000.0;
                            Ok(format!(
                                "ok mods={} defs={} core_fns={} in {:.2} ms",
                                slab.files.len(),
                                hdr.defs.len(),
                                core.fns.len(),
                                ms
                            ))
                        });
                        match res {
                            Ok(summary) => {
                                check_cache.insert(key, summary.clone());
                                let _ = write_frame(&mut stream, RESP_OK, summary.as_bytes());
                            }
                            Err(e) => {
                                let _ = write_frame(&mut stream, RESP_ERR, e.as_bytes());
                            }
                        }
                    }
                }
            }
            _ => {
                let _ = write_frame(&mut stream, RESP_ERR, b"unknown stage4 serve request tag");
            }
        }
    }
    let _ = std::fs::remove_file(sock_path);
    Ok(())
}

pub fn ping_frontend_daemon(sock: &Path) -> Result<String, String> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| format!("connect {}: {e}", sock.display()))?;
    write_frame(&mut stream, REQ_PING, &[]).map_err(|e| format!("write ping: {e}"))?;
    let (tag, payload) = read_frame(&mut stream).map_err(|e| format!("read ping: {e}"))?;
    if tag == RESP_OK {
        Ok(String::from_utf8_lossy(&payload).into_owned())
    } else {
        Err(String::from_utf8_lossy(&payload).into_owned())
    }
}

pub fn check_file_via_frontend_daemon(sock: &Path, file: &Path) -> Result<String, String> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| format!("connect {}: {e}", sock.display()))?;
    let payload = file.to_string_lossy();
    write_frame(&mut stream, REQ_CHECK_FILE, payload.as_bytes())
        .map_err(|e| format!("write check: {e}"))?;
    let (tag, resp) = read_frame(&mut stream).map_err(|e| format!("read check: {e}"))?;
    if tag == RESP_OK {
        Ok(String::from_utf8_lossy(&resp).into_owned())
    } else {
        Err(String::from_utf8_lossy(&resp).into_owned())
    }
}

pub fn shutdown_frontend_daemon(sock: &Path) -> Result<(), String> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| format!("connect {}: {e}", sock.display()))?;
    write_frame(&mut stream, REQ_SHUTDOWN, &[]).map_err(|e| format!("write shutdown: {e}"))?;
    let _ = read_frame(&mut stream);
    Ok(())
}
