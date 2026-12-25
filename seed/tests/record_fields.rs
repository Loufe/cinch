//! Record fields are overloaded across records (surface syntax v2
//! section 4.6): `.field` reads the record its operand's type names, and
//! when that type is not yet known the access is a compiler-solved
//! `HasField "field" r a` obligation, solved once the binding fixes `r`.
//! No record is chosen by its field name, so any number of records in
//! scope (the program's, another module's, the prelude's) may share one.

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn cinch(cwd: &Path) -> std::process::Command {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../packages/stdlib");
    let mut cmd = std::process::Command::new(env!("CARGO_BIN_EXE_cinch"));
    cmd.current_dir(cwd).env("CINCH_BASE", &base).env("CINCH_STDLIB", &base);
    cmd
}

fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("cinch_record_fields_{}_{tag}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("project dir");
    for (name, source) in files {
        std::fs::write(dir.join(name), source).expect("write source");
    }
    dir
}

fn pets_src() -> &'static str { common::cinch_corpus::source("record_fields", "pets") }

/// `Person` (this module), `Pet` and `Owner` (another module) all have
/// `name`, and `Person`'s `span` shares a name with the prelude's
/// `RuleSite.span`. Each access below finds its record by its operand's
/// type: a concrete value, a lambda parameter `map` fixes from its list,
/// a nested `.pet.name` through a parameter, a record update, a
/// `HasField`-constrained helper at three record types, and a
/// let-bound `\x -> x.name` used at two record types.
#[test]
fn fields_shared_by_many_records_resolve_by_the_operand_type() {
    let main = common::cinch_corpus::source("record_fields", "fields_shared_by_many_records_resolve_by_the_operand_type");
    let dir = project("shared", &[("Pets.cinch", pets_src()), ("Main.cinch", main)]);
    let run = cinch(&dir).args(["run", "Main.cinch"]).output().unwrap();
    assert_eq!(run.status.code(), Some(0), "run: {}", String::from_utf8_lossy(&run.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A lambda passed to a combinator projects a field its parameter's type
/// only gets from a later argument: a function parameter, a let-bound
/// local or a case-bound variable. `name` is shared by two records, so
/// the field alone cannot choose one. Routed through the configured
/// frontend so the self-hosted compiler is held to the same answer.
#[test]
fn a_lambda_parameter_takes_its_record_from_a_later_argument() {
    let main = common::cinch_corpus::source("record_fields", "a_lambda_parameter_takes_its_record_from_a_later_argument");
    assert_eq!(common::source_frontend::run_source(main), Ok(0));
}

/// The seed solves HasField directly. Stage 3 does not yet support that
/// built-in constraint, so exercise its generic helper with explicit Named
/// instances. Both paths must specialize away dictionary and closure dispatch.
#[test]
fn a_has_field_helper_projects_directly_at_concrete_calls() {
    if common::external_frontend::configured().unwrap().is_some() {
        check_named_projection_ir();
    } else {
        check_has_field_core();
    }
}

fn check_has_field_core() {
    use cinch::core::TargetProfile;
    use cinch::coretext::{dump, Stage};

    let main = common::cinch_corpus::source("record_fields", "a_has_field_helper_projects_directly_at_concrete_calls");
    assert_eq!(common::source_frontend::run_source(main), Ok(0));
    // The bootstrap executable has no `core emit` command. Use the same
    // specialization and Core printer as the seed's golden-output tests.
    let profile = TargetProfile::native();
    let (checked, interfaces) = cinch::driver::check_sources_ifaces(main, "Main.cinch").unwrap();
    let (program, _) = cinch::specialize::optimize(&checked, &profile).unwrap();
    let core = dump(
        &program, Stage::Lowered, &profile, &interfaces,
        &["Main".to_string()].into_iter().collect(), &Default::default(), 2,
    );
    for (name, projections) in [("Main.main ::", 1), ("Main.pick ::", 2)] {
        let caller = core.split("\nunit ").find(|unit| unit.starts_with(name))
            .unwrap_or_else(|| panic!("missing {name} in {core}"));
        assert_eq!(caller.matches("(proj").count(), projections, "{caller}");
        for dispatch in ["(instdict", "(dictproj", "(lam", "(closure", "(mkclos"] {
            assert!(!caller.contains(dispatch), "`{dispatch}` at a concrete call:\n{caller}");
        }
    }
}

fn check_named_projection_ir() {
    let source = common::cinch_corpus::source("record_fields", "named_projection");
    let (exit, _, ir) = common::source_frontend::run_project_with_ir(source).unwrap();
    assert_eq!(exit, 0);
    let pick = ir.split("\ndefine ").skip(1)
        .find(|body| body.lines().next().unwrap().contains("@\"cinch.typed.m.Main.pick"))
        .and_then(|body| body.split_once("\n}"))
        .expect("missing concrete caller").0;
    // The field lives at slot zero in Person, slot one in Pet. Only
    // retaining the selected String may require a call in the caller.
    assert_eq!(pick.matches("load i64").count(), 2, "{pick}");
    assert!(pick.lines().any(|line| line.contains("getelementptr") && line.ends_with(", i64 1")), "{pick}");
    for line in pick.lines().filter(|line| line.contains("call ")) {
        assert!(line.contains("@cinch.typed.rc."), "unexpected dispatch in {pick}");
    }
}

/// An access whose operand's type nothing fixes names the field and the
/// two remedies, and a type parameter's field needs the constraint.
#[test]
fn an_undetermined_field_access_is_reported_by_its_field() {
    let unfixed = common::cinch_corpus::source("record_fields", "an_undetermined_field_access_is_reported_by_its_field");
    let dir = project("unfixed", &[("Main.cinch", unfixed)]);
    let check = cinch(&dir).args(["check", "Main.cinch"]).output().unwrap();
    let text = String::from_utf8_lossy(&check.stderr);
    assert!(
        !check.status.success()
            && text.contains("cannot tell which record `.name` reads: annotate the operand's type, or give the definition a signature with a `HasField \"name\" r a` constraint"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let unconstrained = common::cinch_corpus::source("record_fields", "an_undetermined_field_access_is_reported_by_its_field_2");
    let dir = project("unconstrained", &[("Main.cinch", unconstrained)]);
    let check = cinch(&dir).args(["check", "Main.cinch"]).output().unwrap();
    let text = String::from_utf8_lossy(&check.stderr);
    assert!(
        !check.status.success() && text.contains("r has no field name here") && text.contains("`HasField \"name\" r a` constraint"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn construction_suggests_up_to_three_unwritten_fields_one_edit_away() {
    let source = |case| common::cinch_corpus::source("record_fields", case);
    for (case, expected) in [
        ("field_typo_transpose", Some("did you mean `first-name`?")),
        ("field_typo_insert", Some("did you mean `first-name`?")),
        ("field_typo_delete", Some("did you mean `first-name`?")),
        ("field_typo_substitute", Some("did you mean `first-name`?")),
        ("field_typo_suffix", Some("did you mean `first-name`?")),
        ("field_typo_ambiguous", Some("did you mean one of `code`, `cone`?")),
        ("field_typo_many_matches", Some("did you mean one of `core`, `code`, `cone`?")),
        ("field_typo_already_written", Some("did you mean `cone`?")),
        ("field_typo_no_match", None),
        ("field_typo_short", None),
    ] {
        let diagnostic =
            common::source_frontend::check_sources(source(case), "Main.cinch").unwrap_err();
        assert!(diagnostic.contains("unknown record field"), "{case}: {diagnostic}");
        match expected {
            Some(hint) => assert!(diagnostic.contains(hint), "{case}: {diagnostic}"),
            None => assert!(!diagnostic.contains("did you mean"), "{case}: {diagnostic}"),
        }
    }
    assert_eq!(common::source_frontend::run_source(source("field_typo_corrected")), Ok(0));
}

#[test]
fn duplicate_initializers_point_to_both_field_labels() {
    for (case, field, first, repeated) in [
        ("duplicate_multiline", "count", "2 lines above, column 5", "10:5"),
        ("duplicate_pun", "count", "at column 19", "7:26"),
        ("duplicate_nested", "value", "1 line above, column 25", "10:25"),
    ] {
        let source = common::cinch_corpus::source("record_fields", case);
        let diagnostic = common::source_frontend::check_sources(source, "Main.cinch").unwrap_err();
        let message = format!("duplicate record field {field} (first initialized {first})");
        assert!(
            diagnostic.lines().any(|line| line.contains(repeated) && line.contains(&message)),
            "{case}: expected {repeated} primary and {first} original:\n{diagnostic}"
        );
    }
}
