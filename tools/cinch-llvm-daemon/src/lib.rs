pub mod daemon;
pub mod ir_to_llvm;
pub mod protocol;

#[cfg(test)]
mod tests {
    use super::daemon::*;
    use super::protocol::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    fn sample_fib_wire_module(opt_level: u8) -> WireModule {
        // fn fib(n): if n <= 1 then n else fib(n-1) + fib(n-2)
        // fn main(): fib(10) -> 55
        let fib_insts = vec![
            WireInst { op: OP_PARAM, rep: 0, dst: 0, src_a: 0, src_b: 0 },
            WireInst { op: OP_CONST_I64, rep: 0, dst: 1, src_a: 1, src_b: 0 },
            WireInst { op: OP_CMP_LE, rep: 0, dst: 2, src_a: 0, src_b: 1 },
            WireInst { op: OP_BR_IF_ZERO, rep: 0, dst: 0, src_a: 2, src_b: 0 },
            WireInst { op: OP_RET, rep: 0, dst: 0, src_a: 0, src_b: 0 },
            WireInst { op: OP_LABEL, rep: 0, dst: 0, src_a: 0, src_b: 0 },
            WireInst { op: OP_SUB, rep: 0, dst: 3, src_a: 0, src_b: 1 },
            WireInst { op: OP_CALL_DIRECT, rep: 0, dst: 4, src_a: 0, src_b: 3 },
            WireInst { op: OP_CONST_I64, rep: 0, dst: 5, src_a: 2, src_b: 0 },
            WireInst { op: OP_SUB, rep: 0, dst: 6, src_a: 0, src_b: 5 },
            WireInst { op: OP_CALL_DIRECT, rep: 0, dst: 7, src_a: 0, src_b: 6 },
            WireInst { op: OP_ADD, rep: 0, dst: 8, src_a: 4, src_b: 7 },
            WireInst { op: OP_RET, rep: 0, dst: 0, src_a: 8, src_b: 0 },
        ];
        let main_start = fib_insts.len() as u32;
        let main_insts = vec![
            WireInst { op: OP_CONST_I64, rep: 0, dst: 0, src_a: 10, src_b: 0 },
            WireInst { op: OP_CALL_DIRECT, rep: 0, dst: 1, src_a: 0, src_b: 0 },
            WireInst { op: OP_RET, rep: 0, dst: 0, src_a: 1, src_b: 0 },
        ];
        let mut insts = fib_insts;
        let main_len = main_insts.len() as u32;
        insts.extend(main_insts);
        WireModule {
            opt_level,
            emit_kind: EMIT_EXECUTABLE,
            entry_fn_idx: 1,
            fns: vec![
                WireFn {
                    def_id: 0,
                    mod_id: 0,
                    name_hash: 1,
                    inst_start: 0,
                    inst_len: main_start,
                    arity: 1,
                    vreg_count: 9,
                },
                WireFn {
                    def_id: 1,
                    mod_id: 0,
                    name_hash: 2,
                    inst_start: main_start,
                    inst_len: main_len,
                    arity: 0,
                    vreg_count: 2,
                },
            ],
            insts,
            rodata: Vec::new(),
        }
    }

    #[test]
    fn irslab1_wire_roundtrip_and_live_unix_socket_daemon_o2_exec() {
        let m = sample_fib_wire_module(2);
        let enc = m.encode();
        let dec = WireModule::decode(&enc).expect("decode IRSLAB1");
        assert_eq!(dec.fns.len(), 2);
        assert_eq!(dec.insts.len(), m.insts.len());

        let tmp = std::env::temp_dir().join(format!("cinch-llvm-daemon-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&tmp);
        let sock = tmp.join("daemon.sock");
        let sock_bg = sock.clone();
        let handle = std::thread::spawn(move || {
            let _ = run_daemon(&sock_bg);
        });

        // Wait briefly for socket bind
        for _ in 0..50 {
            if sock.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let pong = ping_daemon(&sock).expect("ping live daemon");
        assert!(pong.starts_with("ok "), "unexpected ping reply: {pong}");

        // 1st compile: live daemon lowers IRSLAB1 -> LLVM -O2 executable (cache miss)
        let (exe_bytes, used_daemon) =
            compile_via_daemon_or_fallback(&m, Some(&sock)).expect("compile via live daemon");
        assert!(used_daemon, "expected live daemon hit");
        // 2nd compile: instant in-RAM content-addressed cache hit!
        let (exe_bytes2, used_daemon2) =
            compile_via_daemon_or_fallback(&m, Some(&sock)).expect("compile cache hit");
        assert!(used_daemon2);
        assert_eq!(exe_bytes, exe_bytes2);

        let exe_path = tmp.join("fib_o2");
        std::fs::write(&exe_path, &exe_bytes).unwrap();
        let mut perms = std::fs::metadata(&exe_path).unwrap().permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&exe_path, perms).unwrap();
        let run = Command::new(&exe_path).output().expect("exec fib_o2");
        assert_eq!(run.status.code(), Some(55), "LLVM -O2 fib(10) should exit 55");

        shutdown_daemon(&sock).expect("shutdown daemon");
        let _ = handle.join();

        // Verify clean fallback when daemon is NOT running!
        let (fb_bytes, used_fb) =
            compile_via_daemon_or_fallback(&m, Some(&sock)).expect("fallback compile");
        assert!(!used_fb, "expected local fallback after daemon shutdown");
        assert!(!fb_bytes.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
