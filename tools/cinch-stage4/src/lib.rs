pub mod aarch64;
pub mod ast_slab;
pub mod check;
pub mod core_slab;
pub mod cpu_lex;
pub mod ffi;
pub mod ir_slab;
pub mod macho_link;
pub mod metal_gpu;
pub mod parser;
pub mod slab;
pub mod type_slab;

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn stage4_e2e_cinch_recursive_fib_and_let_jit_and_macho() {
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
    }

    #[test]
    fn stage4_macho_and_apfs_clonefile_incremental_patch() {
        // Emit Mach-O returning 17, execute on macOS kernel, then APFS clonefile-patch
        // ONLY the immediate word in-place to return 53 and re-execute on macOS kernel!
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

        // Verify exact layout offsets from the written file for APFS clonefile patch:
        // Header (32) + cmds (552) = 584 -> text_off = align16(584) = 592; trampoline = 32B -> word 0 at 624.
        // __LINKEDIT at 16384; strtab 8B -> codesig_off = 16400; SuperBlob(20) + CD hdr(88) + ident(17) = 125.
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

        // Run GPU parity check on 2 KiB slices
        let gpu_slab = slab::ingest_source_slab_with_slice_size(&mods, slab::TARGET_SLICE_BYTES).expect("ingest gpu");
        let cpu_tok = cpu_lex::lex_and_split_cpu(&gpu_slab);
        let engine = metal_gpu::MetalFrontendEngine::new().expect("Metal init");
        let gpu_tok = engine.lex_and_split_batch(&gpu_slab).expect("GPU lex");
        assert_eq!(cpu_tok.kind.len(), gpu_tok.token_count);
        assert_eq!(cpu_tok.decls.len(), gpu_tok.decl_count);
        assert_eq!(&cpu_tok.kind[..], &gpu_tok.kind[..]);
        assert_eq!(&cpu_tok.hash[..], &gpu_tok.hash[..]);
        assert_eq!(&cpu_tok.decls[..], &gpu_tok.decls[..]);

        // Measure full 5-phase cold stdlib recompile
        let mut stats = ffi::Stage4BuildStats::default();
        let c_dir = CString::new(prelude.to_string_lossy().as_ref()).unwrap();
        let rc = unsafe { ffi::cinch_stage4_compile_dir(c_dir.as_ptr(), std::ptr::null(), &mut stats) };
        assert_eq!(rc, 0);
        assert_eq!(stats.parse_errors, 0);
        assert_eq!(stats.ownership_errors, 0);
        assert!(stats.fns > 25_000);
        let total_ms = stats.total_ms_x100 as f64 / 100.0;
        assert!(
            total_ms < 70.0,
            "cold stdlib recompile exceeded 70 ms target: {total_ms:.2} ms"
        );
    }
}
