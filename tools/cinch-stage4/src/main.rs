use cinch_stage4::ast_slab::*;
use cinch_stage4::check::check_and_lower_all;
use cinch_stage4::cpu_lex::lex_and_split_cpu;
use cinch_stage4::ir_slab::lower_and_analyze_ir;
use cinch_stage4::metal_gpu::MetalFrontendEngine;
use cinch_stage4::parser::parse_all_decls_parallel;
use cinch_stage4::slab::{discover_stdlib_modules, ingest_source_slab};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let prelude_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("seed/prelude"));

    // 1. Discover + 18-core mmap/pread ingest
    let t_total = Instant::now();
    let t_disc = Instant::now();
    let modules = discover_stdlib_modules(&prelude_dir).expect("discover stdlib modules");
    let disc_ms = t_disc.elapsed().as_secs_f64() * 1000.0;

    let t_ingest = Instant::now();
    let slab = ingest_source_slab(&modules).expect("ingest source slab");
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
    let end_to_end_p14_ms = disc_ms + ingest_ms + cpu_total_ms + ast_total_ms + check_total_ms + ir_total_ms;

    // Optional `--gpu-bench` flag to run GPU parity check & benchmark
    let run_gpu = std::env::args().any(|a| a == "--gpu-bench");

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
    println!("Phase 1-4 subtotal:  {:6.2} ms  (budget: 70.00 ms)", end_to_end_p14_ms);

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
