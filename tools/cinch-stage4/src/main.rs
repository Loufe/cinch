use cinch_stage4::cpu_lex::lex_and_split_cpu;
use cinch_stage4::metal_gpu::MetalFrontendEngine;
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
    let end_to_end_cpu_ms = disc_ms + ingest_ms + cpu_total_ms;

    // 3. Metal GPU zero-copy batch lex + decl-split
    let engine = MetalFrontendEngine::new().expect("init Metal GPU frontend");
    let gpu1 = engine.lex_and_split_batch(&slab).expect("GPU lex cold");
    let gpu2 = engine.lex_and_split_batch(&slab).expect("GPU lex warm");
    let _total_wall = t_total.elapsed().as_secs_f64() * 1000.0;

    println!("=== Stage 4 Phase 1: Metal GPU vs 18-Core CPU Frontend Benchmark ===");
    println!("GPU Device:          {} (MTLBinaryArchive hit={})", engine.device_name, engine.archive_hit);
    let max_slice_bytes = slab.slices.iter().map(|s| s.end_off - s.start_off).max().unwrap_or(0);
    let max_decl_toks = cpu.decls.iter().map(|d| d.tok_len).max().unwrap_or(0);
    println!(
        "Stdlib corpus:       {} modules, {:.2} MB, {} slices (max {} B) -> CPU {} tok / {} decl | GPU {} tok / {} decl (max {} toks)",
        slab.files.len(),
        slab.used_bytes as f64 / (1024.0 * 1024.0),
        slab.slices.len(),
        max_slice_bytes,
        cpu.kind.len(),
        cpu.decls.len(),
        gpu1.token_count,
        gpu1.decl_count,
        max_decl_toks
    );
    println!("Discover manifest:   {:6.2} ms", disc_ms);
    println!("18-core mmap ingest: {:6.2} ms", ingest_ms);
    println!(
        "18-core CPU lex+decl:{:6.2} ms  (lex={:.2} ms, decl+hash={:.2} ms)  -> End-to-End CPU = {:.2} ms",
        cpu_total_ms, cpu.lex_ms, cpu.decl_ms, end_to_end_cpu_ms
    );
    println!("Metal GPU init:      {:6.2} ms", engine.init_ms);
    println!(
        "Metal GPU cold:      {:6.2} ms  (buf={:.2}, enc={:.2}, exec={:.2})",
        gpu1.buffer_setup_ms + gpu1.gpu_encode_ms + gpu1.gpu_exec_ms,
        gpu1.buffer_setup_ms, gpu1.gpu_encode_ms, gpu1.gpu_exec_ms
    );
    println!(
        "Metal GPU warm:      {:6.2} ms  (buf={:.2}, enc={:.2}, exec={:.2})",
        gpu2.buffer_setup_ms + gpu2.gpu_encode_ms + gpu2.gpu_exec_ms,
        gpu2.buffer_setup_ms, gpu2.gpu_encode_ms, gpu2.gpu_exec_ms
    );

    // 4. Bit-for-bit parity verification across ALL 2.2M tokens & 82k decls!
    assert_eq!(cpu.kind.len(), gpu1.token_count, "token_count mismatch");
    assert_eq!(cpu.decls.len(), gpu1.decl_count, "decl_count mismatch");
    assert_eq!(&cpu.kind[..], &gpu1.kind[..], "kind mismatch");
    assert_eq!(&cpu.flags[..], &gpu1.flags[..], "flags mismatch");
    assert_eq!(&cpu.col[..], &gpu1.col[..], "col mismatch");
    assert_eq!(&cpu.len[..], &gpu1.len[..], "len mismatch");
    assert_eq!(&cpu.off[..], &gpu1.off[..], "off mismatch");
    assert_eq!(&cpu.hash[..], &gpu1.hash[..], "hash mismatch");
    assert_eq!(&cpu.decls[..], &gpu1.decls[..], "decl mismatch");
    println!("Parity check:        PASS (100% bit-for-bit match across all {} tokens & {} decls!)", cpu.kind.len(), cpu.decls.len());
}
