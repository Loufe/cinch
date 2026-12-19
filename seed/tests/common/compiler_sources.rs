//! Use the bootstrap's source graph, including generated ABI, target and epoch modules.
use cinch_bootstrap::bootstrap::BootstrapContext;
use std::collections::BTreeMap;
use std::path::Path;

pub fn compiler_sources(root: &Path) -> BTreeMap<String, String> {
    let mut context = BootstrapContext::from_env();
    context.root = root.to_path_buf();
    context.collect_compiler_sources(None)
        .expect("collect compiler sources")
        .into_iter()
        .map(|(name, bytes)| (name, String::from_utf8(bytes).expect("compiler source UTF-8")))
        .collect()
}
