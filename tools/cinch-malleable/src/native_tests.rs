use crate::{
    drive::{drive, files},
    engine::Engine,
};
use std::{collections::BTreeSet, fs, path::Path};
pub fn run_tests(here: &Path) -> Result<usize, String> {
    for path in files(&here.join("examples"), "cinch").map_err(|e| e.to_string())? {
        let (code, _, err) = drive(here, "run", &path).map_err(|e| e.to_string())?;
        if code != 0 {
            return Err(format!(
                "positive native {} exited {code}: {err}",
                path.display()
            ));
        }
    }
    println!("ok native::positive_examples_execute_as_native_cinch");
    let reasons = [
        ("html", "integer literal cannot have type"),
        ("once", "multiplicity %1"),
        ("query", "unknown record field salary"),
        ("tasks", "must be joined exactly once"),
        ("proof", "obligation disproved"),
        ("format", "predicate"),
        ("protocol", "type mismatch"),
        ("differentiate", "type mismatch"),
        ("reactive", "type mismatch"),
        ("audio", "index mismatch"),
        ("circuit", "index mismatch"),
        ("choreography-state", "type mismatch"),
        ("choreography-branch", "type mismatch"),
        ("choreography-wire", "type mismatch"),
        ("choreography-replay", "multiplicity %aff"),
        (
            "choreography-forge",
            "unknown constructor Checkout.MkCheckoutBuyerP1",
        ),
        ("tensor-ad-shape", "index mismatch"),
        ("tensor-private", "not exported"),
        ("tactics-missing", "could not prove"),
        ("tactics-shadow", "could not prove"),
        ("tactics-stale", "stale evidence"),
    ];
    let actual = files(&here.join("examples/negative"), "cinch")
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect::<BTreeSet<_>>();
    if actual != reasons.iter().map(|(n, _)| n.to_string()).collect() {
        return Err("Every rejection fixture must be checked for its intended reason".into());
    }
    for (name, reason) in reasons {
        let path = here.join(format!("examples/negative/{name}.cinch"));
        if name == "choreography-forge" {
            let p = here.join("libraries/checkout.cinch");
            let e = Engine::new(fs::read_to_string(&p).map_err(|e| e.to_string())?, &p)
                .and_then(|mut e| e.expand())
                .map_err(|e| e.to_string())?;
            if !e.fragment.text.contains("MkCheckoutBuyerP1 ::") {
                return Err("forgery fixture must reference a real private constructor".into());
            }
        }
        let (code, _, err) = drive(here, "check", &path).map_err(|e| e.to_string())?;
        if code == 0
            || !err.contains(reason)
            || !err.contains(path.to_string_lossy().as_ref())
            || err.contains(".generated")
        {
            return Err(format!(
                "native rejection {name}: expected {reason:?} at original path, code={code}: {err}"
            ));
        }
    }
    println!("ok native::negative_examples_are_rejected_by_cinch");
    Ok(2)
}
