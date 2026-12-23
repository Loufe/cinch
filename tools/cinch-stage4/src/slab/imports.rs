//! Standalone builds load only the manifest modules reached by active imports.
use crate::cpu_lex::{lex_and_split_cpu, CpuTokenSlab};
use crate::parser::{fnv1a, import_hash, H_IMPORT};
use crate::slab::{
    discover_stdlib_modules, ingest_source_slab_with_slice_size, SourceSlab, CPU_SLICE_BYTES,
    TOK_COLON, TOK_OP, TOK_VAR, TOK_WORD,
};
use crate::target::TargetKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

// Both data/list and Data.List are accepted by the checker.
pub(crate) fn module_hashes(name: &str) -> [u64; 2] {
    let mut keys = [14695981039346656037u64; 2];
    for part in name.split('/') {
        let mut capital = 14695981039346656037u64;
        for (i, byte) in part.bytes().enumerate() {
            let b = if i == 0 {
                byte.to_ascii_uppercase()
            } else {
                byte
            };
            capital = (capital ^ b as u64).wrapping_mul(1099511628211);
        }
        keys[0] = (keys[0] ^ fnv1a(part.as_bytes())).wrapping_mul(1099511628211);
        keys[1] = (keys[1] ^ capital).wrapping_mul(1099511628211);
    }
    keys
}

fn stdlib() -> Option<PathBuf> {
    let has_manifest = |p: &PathBuf| p.join("package.toml").is_file();
    for var in ["CINCH_BASE", "CINCH_STDLIB"] {
        if let Some(dir) = std::env::var_os(var)
            .map(PathBuf::from)
            .filter(has_manifest)
        {
            return Some(dir);
        }
    }
    let exe = std::env::current_exe().ok();
    let bin = exe.as_deref().and_then(Path::parent);
    if let Some(dir) = bin {
        for rel in [
            "../share/cinch/base",
            "../share/cinch/stdlib",
            "base",
            "stdlib",
        ] {
            let p = dir.join(rel);
            if has_manifest(&p) {
                return Some(p);
            }
        }
    }
    let cwd = std::env::current_dir().ok();
    bin.into_iter()
        .chain(cwd.as_deref())
        .flat_map(Path::ancestors)
        .flat_map(|dir| [dir.join("packages/stdlib"), dir.join("src/packages/stdlib")])
        .find(has_manifest)
}

type Module = (String, PathBuf);

fn read_batch(paths: &[Module]) -> Result<(SourceSlab, CpuTokenSlab), String> {
    let slab = ingest_source_slab_with_slice_size(paths, CPU_SLICE_BYTES)?;
    if slab.files.len() != paths.len() {
        let missing = paths
            .iter()
            .zip(&slab.files)
            .position(|(p, f)| p.1 != f.path)
            .unwrap_or(slab.files.len());
        return Err(format!("missing source {}", paths[missing].1.display()));
    }
    let tokens = lex_and_split_cpu(&slab);
    Ok((slab, tokens))
}

/// Each wave is read and lexed once. Explicit modules take precedence, and
/// marking both spellings when queued cuts cycles and diamond imports.
pub fn load(paths: &[Module], target: TargetKind) -> Result<(SourceSlab, CpuTokenSlab), String> {
    let (mut sources, mut tokens) = read_batch(paths)?;
    if !tokens
        .decls
        .iter()
        .any(|d| tokens.hash[d.tok_start as usize] == H_IMPORT)
    {
        return Ok((sources, tokens));
    }
    let mut seen: HashSet<_> = paths
        .iter()
        .flat_map(|(name, _)| module_hashes(name))
        .collect();
    // This virtual prelude dependency has no source file (as in the seed).
    seen.extend(module_hashes("prelude/generated"));
    let mut catalog = None;
    let mut next = Vec::new();
    let mut discover =
        |src: &SourceSlab, batch: &CpuTokenSlab, next: &mut Vec<Module>| -> Result<(), String> {
            let (active, _) = target.select_declarations(batch);
            for (d, enabled) in batch.decls.iter().zip(active) {
                let start = d.tok_start as usize;
                if !enabled
                    || batch.hash[start] != H_IMPORT
                    || !(batch.kind[start] == TOK_WORD
                        || (batch.kind[start] == TOK_VAR
                            && !matches!(batch.kind.get(start + 1), Some(&TOK_COLON | &TOK_OP))))
                {
                    continue;
                }
                let key = import_hash(
                    &batch.kind,
                    &batch.hash,
                    start + 1,
                    start + d.tok_len as usize,
                );
                if seen.contains(&key) {
                    continue;
                }
                if catalog.is_none() {
                    let dir = stdlib().ok_or("cannot locate standard library; set CINCH_STDLIB")?;
                    let modules = discover_stdlib_modules(&dir)?;
                    let mut index = HashMap::with_capacity(modules.len() * 2);
                    for (i, (name, _)) in modules.iter().enumerate() {
                        for h in module_hashes(name) {
                            index.insert(h, i);
                        }
                    }
                    catalog = Some((index, modules));
                }
                let (index, modules) = catalog.as_ref().unwrap();
                let Some(&id) = index.get(&key) else {
                    let file = &src.files[d.mod_id as usize];
                    let offset = batch.off[start] as usize;
                    let text = &src.bytes.as_slice()[offset..(file.start_off + file.len) as usize];
                    let line = text.split(|&b| b == b'\n').next().unwrap_or_default();
                    return Err(format!(
                        "{}: unresolved module: {}",
                        file.path.display(),
                        String::from_utf8_lossy(line)
                    ));
                };
                seen.extend(module_hashes(&modules[id].0));
                next.push(modules[id].clone());
            }
            Ok(())
        };
    discover(&sources, &tokens, &mut next)?;
    while !next.is_empty() {
        let (batch, mut lexed) = read_batch(&next)?;
        next.clear();
        discover(&batch, &lexed, &mut next)?;
        let bytes = sources.used_bytes as u32;
        let modules = sources.files.len() as u32;
        sources.append(batch)?;
        let tok = tokens.kind.len() as u32;
        let decl = tokens.decls.len() as u32;
        tokens.kind.append(&mut lexed.kind);
        tokens.flags.append(&mut lexed.flags);
        tokens.col.append(&mut lexed.col);
        tokens.len.append(&mut lexed.len);
        tokens.hash.append(&mut lexed.hash);
        tokens
            .off
            .extend(lexed.off.into_iter().map(|off| off + bytes));
        tokens.decls.extend(lexed.decls.into_iter().map(|mut d| {
            d.mod_id += modules;
            d.tok_start += tok;
            d
        }));
        tokens.mod_tok_ranges.extend(
            lexed
                .mod_tok_ranges
                .into_iter()
                .map(|(a, b)| (a + tok, b + tok)),
        );
        tokens.mod_decl_ranges.extend(
            lexed
                .mod_decl_ranges
                .into_iter()
                .map(|(a, b)| (a + decl, b + decl)),
        );
        tokens.lex_ms += lexed.lex_ms;
        tokens.decl_ms += lexed.decl_ms;
    }
    Ok((sources, tokens))
}
