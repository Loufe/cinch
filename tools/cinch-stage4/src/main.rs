use cinch_stage4::aarch64::compile_aarch64_parallel;
use cinch_stage4::ast_slab::*;
use cinch_stage4::check::check_and_lower_all;
use cinch_stage4::cpu_lex::lex_and_split_cpu;
use cinch_stage4::ir_slab::lower_and_analyze_ir;
use cinch_stage4::macho_link::{
    build_macho_arm64_image, verify_native_execution_smoke, write_macho_executable, JitSlab,
};
use cinch_stage4::metal_gpu::MetalFrontendEngine;
use cinch_stage4::parser::{fnv1a, parse_all_decls_parallel};
use cinch_stage4::slab::{
    discover_stdlib_modules, ingest_memory_modules, ingest_source_slab_with_slice_size,
    init_stage4_threads, CPU_SLICE_BYTES, TARGET_SLICE_BYTES,
};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let t_total = Instant::now();
    init_stage4_threads();

    let prelude_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("seed/prelude"));
    let run_gpu = std::env::args().any(|a| a == "--gpu-bench");

    // 1. Discover + 18-core mmap/pread ingest
    let t_disc = Instant::now();
    let modules = discover_stdlib_modules(&prelude_dir).expect("discover stdlib modules");
    let disc_ms = t_disc.elapsed().as_secs_f64() * 1000.0;

    let t_ingest = Instant::now();
    let slice_sz = if run_gpu { TARGET_SLICE_BYTES } else { CPU_SLICE_BYTES };
    let slab = ingest_source_slab_with_slice_size(&modules, slice_sz).expect("ingest source slab");
    let ingest_ms = t_ingest.elapsed().as_secs_f64() * 1000.0;

    // 2. 18-core CPU SoA lex + decl-split (ZERO GPU init!)
    let t_cpu = Instant::now();
    let cpu = lex_and_split_cpu(&slab);
    let cpu_total_ms = t_cpu.elapsed().as_secs_f64() * 1000.0;

    // 2B. Phase 2: 18-core parallel flat SoA AST parser across all 82,033 declarations!
    let t_parse = Instant::now();
    let ast = parse_all_decls_parallel(&cpu);
    let ast_total_ms = t_parse.elapsed().as_secs_f64() * 1000.0;

    // 3. Phase 3: 18-core header-first resolver, HM + ownership/effect checker & flat CoreSlab!
    let t_check = Instant::now();
    let (hdr, core) = check_and_lower_all(&slab, &cpu, &ast);
    let check_total_ms = t_check.elapsed().as_secs_f64() * 1000.0;

    // 4. Phase 4: Flat SoA IrSlab + 64-bit bitvector liveness / Perceus RC / DCE!
    let t_ir = Instant::now();
    let ir = lower_and_analyze_ir(&core);
    let ir_total_ms = t_ir.elapsed().as_secs_f64() * 1000.0;

    // 5A. Phase 5A: 18-core direct Apple Silicon AArch64 dev backend (ZERO LLVM/Clang!)
    let t_cg = Instant::now();
    let code = compile_aarch64_parallel(&ir, hdr.defs.len());
    let cg_total_ms = t_cg.elapsed().as_secs_f64() * 1000.0;

    // 5B. Phase 5B: In-process MAP_JIT executable slab + in-process ad-hoc SHA-256 signed arm64 Mach-O image!
    let jit = JitSlab::from_words(&code.words).expect("MAP_JIT load stdlib");
    let t_macho = Instant::now();
    let (macho_img, macho_stats) = build_macho_arm64_image(&code.words, None, "cinch.stdlib.stage4");
    let macho_mem_ms = t_macho.elapsed().as_secs_f64() * 1000.0;

    let end_to_end_jit_ms =
        disc_ms + ingest_ms + cpu_total_ms + ast_total_ms + check_total_ms + ir_total_ms + cg_total_ms + jit.load_ms;
    let end_to_end_macho_ms =
        disc_ms + ingest_ms + cpu_total_ms + ast_total_ms + check_total_ms + ir_total_ms + cg_total_ms + macho_mem_ms;

    // Optional `--emit-macho <path>` to write & run the full 524-module Mach-O binary on disk!
    let emit_path = std::env::args()
        .skip_while(|a| a != "--emit-macho")
        .nth(1)
        .map(PathBuf::from);
    let disk_write_ms = if let Some(ref p) = emit_path {
        let st = write_macho_executable(&code, None, p, "cinch.stdlib.stage4")
            .expect("write Mach-O executable");
        Some(st.write_ms)
    } else {
        None
    };

    let mut n_vals = 0usize;
    let mut n_sigs = 0usize;
    let mut n_data = 0usize;
    let mut n_imp = 0usize;
    let mut n_proof = 0usize;
    for m in &ast.decl_metas {
        match m.decl_tag {
            AST_DECL_VAL_DEF => n_vals += 1,
            AST_DECL_VAL_SIG => n_sigs += 1,
            AST_DECL_DATA | AST_DECL_RECORD | AST_DECL_CODATA => n_data += 1,
            AST_DECL_IMPORT => n_imp += 1,
            AST_DECL_PROOF | AST_DECL_SPEC | AST_DECL_LAW | AST_DECL_REWRITE | AST_DECL_MACHINE | AST_DECL_REFINES => n_proof += 1,
            _ => {}
        }
    }

    println!("=== Stage 4 Pipeline Benchmark (All 524 Cinch Stdlib Modules, 353k LOC) ===");
    println!(
        "Corpus:              {} modules, {:.2} MB -> {} tokens, {} decls -> {} AST nodes ({} extra)",
        slab.files.len(),
        slab.used_bytes as f64 / (1024.0 * 1024.0),
        cpu.kind.len(),
        cpu.decls.len(),
        ast.tag.len(),
        ast.extra.len()
    );
    println!(
        "Parsed breakdown:    val_def={n_vals} val_sig={n_sigs} data/rec={n_data} imports={n_imp} proof/spec/machine={n_proof} errors={}",
        ast.error_count
    );
    println!("Discover manifest:   {:6.2} ms", disc_ms);
    println!("18-core mmap ingest: {:6.2} ms", ingest_ms);
    println!(
        "18-core lex+decl:    {:6.2} ms  (lex={:.2}, decl+hash={:.2})",
        cpu_total_ms, cpu.lex_ms, cpu.decl_ms
    );
    println!(
        "18-core SoA parse:   {:6.2} ms  (parse={:.2}, rebase+merge={:.2})",
        ast_total_ms, ast.parse_ms, ast.merge_ms
    );
    println!(
        "18-core check+Core:  {:6.2} ms  (wave0_hdr={:.2}, wave1_check={:.2}, merge={:.2})",
        check_total_ms, core.header_ms, core.check_ms, core.merge_ms
    );
    println!(
        "CoreSlab output:     {} global defs, {} types, {} fns -> {} Core nodes (resolved={} unifs={} own_err={})",
        hdr.defs.len(),
        hdr.global_types.tag.len(),
        core.fns.len(),
        core.tag.len(),
        core.total_resolved_refs,
        core.total_unifications,
        core.ownership_violations
    );
    println!(
        "18-core IrSlab+DF:   {:6.2} ms  (lower={:.2}, bitvec_rc_dce={:.2}, merge={:.2})",
        ir_total_ms, ir.lower_ms, ir.dataflow_ms, ir.merge_ms
    );
    println!(
        "IrSlab output:       {} fns -> {} IR insts (rc_dups={} rc_drops={} dce_eliminated={})",
        ir.fns.len(),
        ir.op.len(),
        ir.total_rc_dups,
        ir.total_rc_drops,
        ir.total_dce_removed
    );
    println!(
        "18-core AArch64 CG:  {:6.2} ms  (encode={:.2}, merge+reloc={:.2}) -> {} fns, {:.2} MB ARM64 ({} bl resolved)",
        cg_total_ms,
        code.codegen_ms,
        code.merge_reloc_ms,
        code.fns.len(),
        (code.words.len() * 4) as f64 / (1024.0 * 1024.0),
        code.resolved_bl_count
    );
    println!(
        "In-proc MAP_JIT:     {:6.2} ms  ({:.2} MB RX executable slab)",
        jit.load_ms,
        jit.byte_len() as f64 / (1024.0 * 1024.0)
    );
    println!(
        "In-proc Mach-O+SHA:  {:6.2} ms  (layout={:.2}, hw_sha256_sign={:.2}, {} pages -> {:.2} MB signed arm64)",
        macho_mem_ms,
        macho_stats.layout_ms,
        macho_stats.sign_ms,
        macho_stats.num_cs_pages,
        macho_img.len() as f64 / (1024.0 * 1024.0)
    );
    if let Some(wms) = disk_write_ms {
        println!("Mach-O disk write:   {:6.2} ms", wms);
    }
    println!(
        "TOTAL COLD (MAP_JIT):{:6.2} ms  (budget: 70.00 ms)",
        end_to_end_jit_ms
    );
    println!(
        "TOTAL COLD (Mach-O): {:6.2} ms  (budget: 70.00 ms)",
        end_to_end_macho_ms
    );

    // Live native execution verification (BOTH MAP_JIT AND kernel-run signed Mach-O binary!)
    let (jit_res, macho_exit, jit_smoke_ms, macho_smoke_ms) =
        verify_native_execution_smoke().expect("native execution smoke");
    assert_eq!(jit_res, 42, "MAP_JIT smoke result mismatch");
    assert_eq!(macho_exit, 42, "Mach-O kernel exec exit code mismatch");

    // Real end-to-end Cinch source -> ALL 5 PHASES -> MAP_JIT + macOS kernel Mach-O execution!
    let e2e_src = "\
double : Int -> Int
double x = x + x

compute : Int -> Int
compute n = if n < 10 then double (n + 5) else n * 3 + 1

fib : Int -> Int
fib n = if n < 2 then n else fib (n - 1) + fib (n - 2)

main : Int
main = fib 10 + compute 7
";
    let t_e2e = Instant::now();
    let e2e_slab = ingest_memory_modules(&[("main", e2e_src)]).expect("e2e ingest");
    let e2e_tok = lex_and_split_cpu(&e2e_slab);
    let e2e_ast = parse_all_decls_parallel(&e2e_tok);
    let (e2e_hdr, e2e_core) = check_and_lower_all(&e2e_slab, &e2e_tok, &e2e_ast);
    let e2e_ir = lower_and_analyze_ir(&e2e_core);
    let e2e_code = compile_aarch64_parallel(&e2e_ir, e2e_hdr.defs.len());
    let e2e_jit = JitSlab::from_words(&e2e_code.words).expect("e2e MAP_JIT");
    let find_fn = |name: &[u8]| -> u32 {
        let h = fnv1a(name);
        e2e_code.fns.iter().find(|f| f.name_hash == h).expect("fn emitted").word_offset
    };
    let w_double = find_fn(b"double");
    let w_compute = find_fn(b"compute");
    let w_fib = find_fn(b"fib");
    let w_main = find_fn(b"main");
    let (v_double, v_c7, v_c12, v_fib10, v_main) = unsafe {
        (
            e2e_jit.fn1_i64(w_double)(21),
            e2e_jit.fn1_i64(w_compute)(7),
            e2e_jit.fn1_i64(w_compute)(12),
            e2e_jit.fn1_i64(w_fib)(10),
            e2e_jit.fn0_i64(w_main)(),
        )
    };
    assert_eq!(v_double, 42, "Cinch double(21)");
    assert_eq!(v_c7, 24, "Cinch compute(7)");
    assert_eq!(v_c12, 37, "Cinch compute(12)");
    assert_eq!(v_fib10, 55, "Cinch fib(10)");
    assert_eq!(v_main, 79, "Cinch main() = fib 10 + compute 7");
    let e2e_bin = std::env::temp_dir().join("cinch-stage4-e2e-cinch");
    let _ = write_macho_executable(&e2e_code, Some(w_main), &e2e_bin, "cinch.stage4.e2e")
        .expect("write e2e Mach-O");
    let e2e_status = std::process::Command::new(&e2e_bin).status().expect("exec e2e Mach-O");
    let _ = std::fs::remove_file(&e2e_bin);
    assert_eq!(e2e_status.code(), Some(79), "Cinch Mach-O exit code");
    let e2e_ms = t_e2e.elapsed().as_secs_f64() * 1000.0;

    println!(
        "Native exec smoke:   PASS (MAP_JIT()={jit_res} in {:.2} ms, Mach-O exit={macho_exit} in {:.2} ms)",
        jit_smoke_ms, macho_smoke_ms
    );
    println!(
        "Cinch E2E compile+run: PASS (double(21)={v_double}, compute(7)={v_c7}, compute(12)={v_c12}, fib(10)={v_fib10}, Mach-O main()=79 in {:.2} ms!)",
        e2e_ms
    );

    if run_gpu {
        let engine = MetalFrontendEngine::new().expect("init Metal GPU frontend");
        let gpu1 = engine.lex_and_split_batch(&slab).expect("GPU lex cold");
        let gpu2 = engine.lex_and_split_batch(&slab).expect("GPU lex warm");
        assert_eq!(cpu.kind.len(), gpu1.token_count, "token_count mismatch");
        assert_eq!(cpu.decls.len(), gpu1.decl_count, "decl_count mismatch");
        assert_eq!(&cpu.kind[..], &gpu1.kind[..], "kind mismatch");
        assert_eq!(&cpu.flags[..], &gpu1.flags[..], "flags mismatch");
        assert_eq!(&cpu.col[..], &gpu1.col[..], "col mismatch");
        assert_eq!(&cpu.len[..], &gpu1.len[..], "len mismatch");
        assert_eq!(&cpu.off[..], &gpu1.off[..], "off mismatch");
        assert_eq!(&cpu.hash[..], &gpu1.hash[..], "hash mismatch");
        assert_eq!(&cpu.decls[..], &gpu1.decls[..], "decl mismatch");
        println!(
            "Metal GPU parity:    PASS ({} / archive_hit={}, init={:.2} ms, warm={:.2} ms)",
            engine.device_name,
            engine.archive_hit,
            engine.init_ms,
            gpu2.buffer_setup_ms + gpu2.gpu_encode_ms + gpu2.gpu_exec_ms
        );
    }
    let _ = t_total;
}
