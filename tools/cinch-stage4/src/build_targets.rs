use cinch_stage4::cpu_lex::CpuTokenSlab;
use cinch_stage4::ir_slab::{IrSlab, IR_CALL_DIRECT, IR_CALL_DIRECT_N, IR_GLOBAL_ADDR};
use cinch_stage4::slab::SourceSlab;

/// Follow direct calls and function values before any backend can emit an
/// unpatchable relocation. Imported libraries can contain unused definitions
/// outside the standalone runtime's supported subset; don't emit those either.
pub fn select(
    ir: &mut IrSlab,
    definitions: usize,
    main: u64,
    explicit_modules: usize,
    sources: &SourceSlab,
    tokens: &CpuTokenSlab,
) -> Result<u32, String> {
    let entry = ir
        .fns
        .iter()
        .rposition(|f| f.name_hash == main && (f.mod_id as usize) < explicit_modules)
        .ok_or("missing `main` entrypoint")?;
    let mut index = vec![usize::MAX; definitions];
    for (i, f) in ir.fns.iter().enumerate() {
        index[f.def_id as usize] = i;
    }
    let mut live = vec![false; ir.fns.len()];
    live[entry] = true;
    let mut work = vec![entry];
    while let Some(i) = work.pop() {
        let f = &ir.fns[i];
        for j in f.inst_start as usize..(f.inst_start + f.inst_len) as usize {
            if !matches!(ir.op[j], IR_CALL_DIRECT | IR_CALL_DIRECT_N | IR_GLOBAL_ADDR) {
                continue;
            }
            let target = ir.src_a[j] as usize;
            let Some(&callee) = index.get(target).filter(|&&id| id != usize::MAX) else {
                let file = &sources.files[f.mod_id as usize];
                let token = f.name_tok as usize;
                let name = tokens
                    .off
                    .get(token)
                    .map(|&off| {
                        let start = off as usize;
                        String::from_utf8_lossy(
                            &sources.bytes.as_slice()[start..start + tokens.len[token] as usize],
                        )
                    })
                    .unwrap_or_default();
                return Err(format!(
                    "{}: unresolved function target in `{name}`",
                    file.path.display()
                ));
            };
            if !live[callee] {
                live[callee] = true;
                work.push(callee);
            }
        }
    }
    let entry_id = ir.fns[entry].def_id;
    let mut keep = live.into_iter();
    ir.fns.retain(|_| keep.next().unwrap());
    Ok(entry_id)
}
