//! Resident Unix-Socket `cinch-llvm-daemon` Server + Client with Content-Addressed
//! Object Cache, Zero-Disk-`.ll` Piping, and Clean Local Fallback.

use crate::ir_to_llvm::lower_wire_module_to_llvm_ir;
use crate::protocol::*;
use std::collections::HashMap;
use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

fn fnv1a_bytes(data: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x00000100000001b3);
    }
    h
}

/// Discover the Nix-packaged native `libLLVM` `IRSLAB1 -> llvm::IRBuilder` backend binary.
pub fn find_native_llvm_backend() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CINCH_LLVM_DAEMON_NATIVE_BIN") {
        let pb = PathBuf::from(p.trim());
        if pb.is_file() {
            return Some(pb);
        }
    }
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join("cinch-llvm-daemon-native");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

/// Compile a binary `WireModule` (`IRSLAB1`) to object bytes (`.o`) or executable bytes.
///
/// Prefers the Nix-packaged native `libLLVM` backend (`cinch-llvm-daemon-native`,
/// streaming binary `IRSLAB1` directly into `llvm::IRBuilder` + `PassBuilder` + `TargetMachine`
/// with zero ASCII `.ll` formatting!) and falls back cleanly to piped `clang -x ir -O{opt} -`.
pub fn compile_wire_module_local(m: &WireModule) -> Result<Vec<u8>, String> {
    if let Some(native_bin) = find_native_llvm_backend() {
        let encoded = m.encode();
        let tmp_dir = std::env::temp_dir().join(format!(
            "cinch-llvm-native-{}-{}",
            std::process::id(),
            fnv1a_bytes(&encoded)
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let in_ir = tmp_dir.join("mod.irslab1");
        let out_o = tmp_dir.join("mod.o");
        std::fs::write(&in_ir, &encoded)
            .map_err(|e| format!("write temp IRSLAB1 {}: {e}", in_ir.display()))?;
        let out = Command::new(&native_bin)
            .arg(&in_ir)
            .arg(&out_o)
            .output()
            .map_err(|e| format!("spawn {}: {e}", native_bin.display()))?;
        if !out.status.success() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "cinch-llvm-daemon-native failed ({:?}): {}",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        if m.emit_kind == EMIT_OBJECT {
            let bytes = std::fs::read(&out_o)
                .map_err(|e| format!("read native .o {}: {e}", out_o.display()))?;
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Ok(bytes);
        }
        let out_exe = tmp_dir.join("mod.exe");
        let clang_bin = std::env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".into());
        let mut lcmd = Command::new(&clang_bin);
        if std::env::var("CINCH_USE_LLD").ok().as_deref() == Some("1") {
            lcmd.arg("-fuse-ld=lld");
        }
        let lout = lcmd
            .arg(&out_o)
            .arg("-o")
            .arg(&out_exe)
            .output()
            .map_err(|e| format!("link native .o via {clang_bin}: {e}"))?;
        if !lout.status.success() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!(
                "{clang_bin} link failed ({:?}): {}",
                lout.status,
                String::from_utf8_lossy(&lout.stderr)
            ));
        }
        let bytes = std::fs::read(&out_exe)
            .map_err(|e| format!("read linked exe {}: {e}", out_exe.display()))?;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Ok(bytes);
    }

    let ll = lower_wire_module_to_llvm_ir(m);
    let opt_flag = match m.opt_level {
        0 => "-O0",
        1 => "-O1",
        2 => "-O2",
        _ => "-O3",
    };

    let tmp_dir = std::env::temp_dir().join(format!(
        "cinch-llvm-daemon-{}-{}",
        std::process::id(),
        fnv1a_bytes(ll.as_bytes())
    ));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let out_file = if m.emit_kind == EMIT_OBJECT {
        tmp_dir.join("out.o")
    } else {
        tmp_dir.join("out.exe")
    };

    let clang_bin = std::env::var("CINCH_CLANG").unwrap_or_else(|_| "clang".into());
    let mut cmd = Command::new(&clang_bin);
    cmd.arg(opt_flag).arg("-x").arg("ir").arg("-");
    if m.emit_kind == EMIT_OBJECT {
        cmd.arg("-c");
    }
    cmd.arg("-o")
        .arg(&out_file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn {clang_bin} for IRSLAB1 lowering: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(ll.as_bytes())
            .map_err(|e| format!("pipe IR to {clang_bin} stdin failed: {e}"))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| format!("{clang_bin} wait failed: {e}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err(format!(
            "{clang_bin} {opt_flag} failed ({:?}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let bytes = std::fs::read(&out_file)
        .map_err(|e| format!("read compiled artifact {}: {e}", out_file.display()))?;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    Ok(bytes)
}

/// Run the resident Unix-socket `cinch-llvm-daemon` server loop (content-addressed in-RAM cache!).
pub fn run_daemon(sock_path: &Path) -> Result<(), String> {
    if sock_path.exists() {
        let _ = std::fs::remove_file(sock_path);
    }
    if let Some(parent) = sock_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let listener = UnixListener::bind(sock_path)
        .map_err(|e| format!("bind {}: {e}", sock_path.display()))?;
    let cache: Arc<Mutex<HashMap<u64, Vec<u8>>>> = Arc::new(Mutex::new(HashMap::new()));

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
                let n = cache.lock().map(|c| c.len()).unwrap_or(0);
                let msg = format!("ok pid={} cached={n}", std::process::id());
                let _ = write_frame(&mut stream, RESP_OK, msg.as_bytes());
            }
            REQ_SHUTDOWN => {
                let _ = write_frame(&mut stream, RESP_OK, b"bye");
                break;
            }
            REQ_COMPILE_IRSLAB => {
                let key = fnv1a_bytes(&payload);
                if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
                    let _ = write_frame(&mut stream, RESP_OK, &hit);
                    continue;
                }
                match WireModule::decode(&payload).and_then(|m| compile_wire_module_local(&m)) {
                    Ok(out) => {
                        if let Ok(mut c) = cache.lock() {
                            c.insert(key, out.clone());
                        }
                        let _ = write_frame(&mut stream, RESP_OK, &out);
                    }
                    Err(e) => {
                        let _ = write_frame(&mut stream, RESP_ERR, e.as_bytes());
                    }
                }
            }
            _ => {
                let _ = write_frame(&mut stream, RESP_ERR, b"unknown request tag");
            }
        }
    }
    let _ = std::fs::remove_file(sock_path);
    Ok(())
}

/// Default socket path (`CINCH_LLVM_DAEMON_SOCK` or `~/.cache/cinch-bootstrap/llvm-daemon.sock`).
pub fn default_socket_path() -> PathBuf {
    if let Ok(p) = std::env::var("CINCH_LLVM_DAEMON_SOCK") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".cache")
            .join("cinch-bootstrap")
            .join("llvm-daemon.sock");
    }
    PathBuf::from("/tmp/cinch-llvm-daemon.sock")
}

/// Try sending `WireModule` (`IRSLAB1`) to a running `cinch-llvm-daemon`;
/// if no daemon is listening, automatically falls back to local zero-disk-`.ll` compilation!
pub fn compile_via_daemon_or_fallback(
    m: &WireModule,
    sock_override: Option<&Path>,
) -> Result<(Vec<u8>, bool), String> {
    let sock = sock_override
        .map(PathBuf::from)
        .unwrap_or_else(default_socket_path);
    if let Ok(mut stream) = UnixStream::connect(&sock) {
        let encoded = m.encode();
        if write_frame(&mut stream, REQ_COMPILE_IRSLAB, &encoded).is_ok() {
            if let Ok((resp_tag, payload)) = read_frame(&mut stream) {
                if resp_tag == RESP_OK {
                    return Ok((payload, true));
                }
                return Err(String::from_utf8_lossy(&payload).into_owned());
            }
        }
    }
    compile_wire_module_local(m).map(|b| (b, false))
}

pub fn ping_daemon(sock: &Path) -> Result<String, String> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| format!("connect {}: {e}", sock.display()))?;
    write_frame(&mut stream, REQ_PING, &[])
        .map_err(|e| format!("write ping: {e}"))?;
    let (tag, payload) = read_frame(&mut stream).map_err(|e| format!("read ping: {e}"))?;
    if tag == RESP_OK {
        Ok(String::from_utf8_lossy(&payload).into_owned())
    } else {
        Err(String::from_utf8_lossy(&payload).into_owned())
    }
}

pub fn shutdown_daemon(sock: &Path) -> Result<(), String> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| format!("connect {}: {e}", sock.display()))?;
    write_frame(&mut stream, REQ_SHUTDOWN, &[])
        .map_err(|e| format!("write shutdown: {e}"))?;
    let _ = read_frame(&mut stream);
    Ok(())
}
