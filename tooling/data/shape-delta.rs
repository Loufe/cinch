// Feed a single separately compiled layer to --serve-object. Reuse the
// bootstrap's metadata merge semantics, including dictionary replacement.
use cinch_bootstrap::{module_build::delta_of, pack_interfaces::PackedInterfaces};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let base = std::fs::read(&args[1]).map_err(|e| e.to_string())?;
    let layer = std::fs::read(&args[2]).map_err(|e| e.to_string())?;
    let mut pkg = PackedInterfaces::parse(&layer)?;
    let docs = pkg.documents()?;
    let [(name, identity, _)] = docs.as_slice() else {
        return Err("expected exactly one provider module".into());
    };
    let manifest = PackedInterfaces::parse(&base)?.full_metadata()?;
    let delta = delta_of(name, identity, &pkg.metadata()?, &manifest)?;
    println!("{}", delta.to_canonical());
    Ok(())
}
