pub mod aarch64;
pub mod ast_slab;
pub mod check;
pub mod core_slab;
pub mod cpu_lex;
pub mod elf_link;
pub mod ffi;
pub mod ir_slab;
pub mod macho_link;
pub mod metal_gpu;
pub mod parser;
pub mod slab;
pub mod type_slab;
pub mod vulkan_gpu;
pub mod x86_64;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn stage4_e2e_cinch_recursive_fib_and_let_jit_and_native_exec() {
        let src = "\
add3 : Int -> Int
add3 x = let y = x + 1 in y + 2

fact : Int -> Int
fact n = if n <= 1 then 1 else n * fact (n - 1)

fib : Int -> Int
fib n = if n < 2 then n else fib (n - 1) + fib (n - 2)

main : Int
main = add3 (fib 9) + fact 4
";
        // fib 9 = 34 -> add3 34 = 37; fact 4 = 24; 37 + 24 = 61
        let c_src = CString::new(src).unwrap();
        let c_entry = CString::new("main").unwrap();
        let mut out = 0i64;
        let rc = unsafe { ffi::cinch_stage4_jit_eval_i64(c_src.as_ptr(), c_entry.as_ptr(), &mut out) };
        assert_eq!(rc, 0);
        assert_eq!(out, 61);

        // On Linux, also emit a standalone ELF64 binary and execute it directly on the Linux kernel!
        #[cfg(target_os = "linux")]
        {
            let s = slab::ingest_memory_modules(&[("main", src)]).unwrap();
            let t = cpu_lex::lex_and_split_cpu(&s);
            let a = parser::parse_all_decls_parallel(&t);
            let (h, c) = check::check_and_lower_all(&s, &t, &a);
            let ir = ir_slab::lower_and_analyze_ir(&c);
            let mh = parser::fnv1a(b"main");
            let tmp_elf = std::env::temp_dir().join("cinch-stage4-test-linux-elf");
            #[cfg(target_arch = "x86_64")]
            {
                let code = x86_64::compile_x86_64_parallel(&ir, h.defs.len());
                let main_off = code.fns.iter().find(|f| f.name_hash == mh).unwrap().byte_offset;
                let (img, st) = elf_link::build_elf64_x86_64_image(&code.bytes, Some(main_off));
                let _ = elf_link::write_elf_executable(&img, st, &tmp_elf).unwrap();
            }
            #[cfg(target_arch = "aarch64")]
            {
                let code = aarch64::compile_aarch64_parallel(&ir, h.defs.len());
                let main_off = code.fns.iter().find(|f| f.name_hash == mh).unwrap().word_offset;
                let (img, st) = elf_link::build_elf64_aarch64_image(&code.words, Some(main_off));
                let _ = elf_link::write_elf_executable(&img, st, &tmp_elf).unwrap();
            }
            let status = std::process::Command::new(&tmp_elf).status().unwrap();
            let _ = std::fs::remove_file(&tmp_elf);
            assert_eq!(status.code(), Some(61), "Linux ELF64 kernel exit code mismatch");
        }
    }

    #[test]
    fn stage4_cross_target_elf64_x86_64_and_aarch64_emission_and_reflink_patch() {
        let src = "\
double : Int -> Int
double x = x + x

fib : Int -> Int
fib n = if n < 2 then n else fib (n - 1) + fib (n - 2)

main : Int
main = double (fib 8)
";
        let s = slab::ingest_memory_modules(&[("main", src)]).unwrap();
        let t = cpu_lex::lex_and_split_cpu(&s);
        let a = parser::parse_all_decls_parallel(&t);
        let (h, c) = check::check_and_lower_all(&s, &t, &a);
        let ir = ir_slab::lower_and_analyze_ir(&c);
        let mh = parser::fnv1a(b"main");

        // 1. Emit Linux x86_64 ELF64
        let x86 = x86_64::compile_x86_64_parallel(&ir, h.defs.len());
        assert!(x86.resolved_call_count >= 3, "expected resolved x86_64 call rel32s");
        let main_b = x86.fns.iter().find(|f| f.name_hash == mh).unwrap().byte_offset;
        let (elf_x86, st_x86) = elf_link::build_elf64_x86_64_image(&x86.bytes, Some(main_b));
        let bx = elf_x86.as_slice();
        assert_eq!(&bx[0..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([bx[16], bx[17]]), 2); // ET_EXEC
        assert_eq!(u16::from_le_bytes([bx[18], bx[19]]), elf_link::EM_X86_64);
        assert_eq!(u64::from_le_bytes(bx[24..32].try_into().unwrap()), elf_link::ELF_BASE_VADDR + 128);
        assert!(st_x86.total_bytes > 160);

        // 2. Emit Linux AArch64 ELF64
        let arm = aarch64::compile_aarch64_parallel(&ir, h.defs.len());
        assert!(arm.resolved_bl_count >= 3, "expected resolved aarch64 bl relocs");
        let main_w = arm.fns.iter().find(|f| f.name_hash == mh).unwrap().word_offset;
        let (elf_arm, _st_arm) = elf_link::build_elf64_aarch64_image(&arm.words, Some(main_w));
        let ba = elf_arm.as_slice();
        assert_eq!(&ba[0..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([ba[18], ba[19]]), elf_link::EM_AARCH64);

        // 3. Test Linux FICLONE / CoW incremental ELF patch!
        let mut simple_x86 = Vec::new();
        x86_64::emit_mov_ri64(&mut simple_x86, x86_64::RAX, 17);
        x86_64::emit_ret(&mut simple_x86);
        let (img1, st1) = elf_link::build_elf64_x86_64_image(&simple_x86, Some(0));
        let tmp_a = std::env::temp_dir().join("cinch-stage4-elf-clone-a");
        let tmp_b = std::env::temp_dir().join("cinch-stage4-elf-clone-b");
        let _ = elf_link::write_elf_executable(&img1, st1, &tmp_a).unwrap();

        let mut patched = Vec::new();
        x86_64::emit_mov_ri64(&mut patched, x86_64::RAX, 53);
        x86_64::emit_ret(&mut patched);
        let patch_ms = elf_link::reflink_patch_elf(&tmp_a, &tmp_b, elf_link::ELF64_TEXT_OFF + 32, &patched)
            .expect("ELF reflink patch");
        assert!(patch_ms < 50.0);

        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            assert_eq!(std::process::Command::new(&tmp_a).status().unwrap().code(), Some(17));
            assert_eq!(std::process::Command::new(&tmp_b).status().unwrap().code(), Some(53));
        }

        let _ = std::fs::remove_file(&tmp_a);
        let _ = std::fs::remove_file(&tmp_b);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn stage4_macho_and_apfs_clonefile_incremental_patch() {
        let mut words = vec![
            aarch64::enc_movz(0, 17, 0),
            aarch64::enc_ret(),
        ];
        let code = aarch64::CodeSlab {
            words: words.clone(),
            fns: Vec::new(),
            relocs: Vec::new(),
            resolved_bl_count: 0,
            codegen_ms: 0.0,
            merge_reloc_ms: 0.0,
        };
        let tmp_a = std::env::temp_dir().join("cinch-stage4-test-clone-a");
        let tmp_b = std::env::temp_dir().join("cinch-stage4-test-clone-b");
        let _ = macho_link::write_macho_executable(&code, Some(0), &tmp_a, "cinch.clone.test")
            .expect("write initial Mach-O");

        let st1 = std::process::Command::new(&tmp_a).status().expect("run initial Mach-O");
        assert_eq!(st1.code(), Some(17));

        words[0] = aarch64::enc_movz(0, 53, 0);
        let patch_bytes = words[0].to_le_bytes();
        let patch_ms = macho_link::clonefile_patch_macho(
            &tmp_a,
            &tmp_b,
            624,
            &patch_bytes,
            16400 + 20 + 88 + "cinch.clone.test".len() + 1,
            16400,
        )
        .expect("APFS clonefile patch");
        assert!(patch_ms < 50.0, "clonefile patch should be fast, got {patch_ms} ms");

        let st2 = std::process::Command::new(&tmp_b).status().expect("run patched Mach-O");
        assert_eq!(st2.code(), Some(53));

        let _ = std::fs::remove_file(&tmp_a);
        let _ = std::fs::remove_file(&tmp_b);
    }

    #[test]
    fn stage4_cold_stdlib_524_modules_under_70ms_and_gpu_parity() {
        let prelude = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../seed/prelude");
        if !prelude.join("package.toml").exists() {
            return;
        }
        slab::init_stage4_threads();
        let mods = slab::discover_stdlib_modules(&prelude).expect("discover");
        assert!(mods.len() >= 500, "expected >= 500 stdlib modules");

        #[cfg(target_os = "macos")]
        {
            let gpu_slab = slab::ingest_source_slab_with_slice_size(&mods, slab::TARGET_SLICE_BYTES).expect("ingest gpu");
            let cpu_tok = cpu_lex::lex_and_split_cpu(&gpu_slab);
            let engine = metal_gpu::MetalFrontendEngine::new().expect("Metal init");
            let gpu_tok = engine.lex_and_split_batch(&gpu_slab).expect("GPU lex");
            assert_eq!(cpu_tok.kind.len(), gpu_tok.token_count);
            assert_eq!(cpu_tok.decls.len(), gpu_tok.decl_count);
            assert_eq!(&cpu_tok.kind[..], &gpu_tok.kind[..]);
            assert_eq!(&cpu_tok.hash[..], &gpu_tok.hash[..]);
            assert_eq!(&cpu_tok.decls[..], &gpu_tok.decls[..]);
        }

        let mut best_ms = f64::MAX;
        let c_dir = CString::new(prelude.to_string_lossy().as_ref()).unwrap();
        for _ in 0..2 {
            let mut stats = ffi::Stage4BuildStats::default();
            let rc = unsafe { ffi::cinch_stage4_compile_dir(c_dir.as_ptr(), std::ptr::null(), &mut stats) };
            assert_eq!(rc, 0);
            assert_eq!(stats.parse_errors, 0);
            assert_eq!(stats.ownership_errors, 0);
            assert!(stats.fns > 25_000);
            let ms = stats.total_ms_x100 as f64 / 100.0;
            if ms < best_ms {
                best_ms = ms;
            }
        }
        assert!(
            best_ms < 70.0,
            "cold stdlib recompile exceeded 70 ms target: best={best_ms:.2} ms"
        );
    }
}
