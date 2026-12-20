//! Export forms for data and record types: `export T` names the type,
//! and `export T (..)` names the type together with every constructor it
//! declares (modules specification, export forms).
//!
//! What is pinned here:
//!
//!   the surface      `T (..)` exports `T` and its constructors, so an
//!                    importer constructs, updates, matches, and reads
//!                    fields of both a record and a positional type with
//!                    differently named constructors;
//!   the interface    each exported type records the form the source
//!                    wrote, `full` for `(..)` and `abstract` for a plain
//!                    item;
//!   the abstract     a plain `export T` names the type only: its
//!                    importer names it in signatures and passes values
//!                    around, and construction, update, constructor
//!                    patterns and field reads are each refused with the
//!                    remedy, while the defining module keeps its own
//!                    access;
//!   the refusal      `(..)` on a name that is not a type, and a sub-list
//!                    that names constructors, both fail with the remedy.
//!
//! Every probe runs through the same frontend the rest of the suite uses,
//! so the self-hosted compiler is held to the same answers.

mod common;

use common::source_frontend::check_sources;

/// A record and a positional type, exported with `(..)`: the importer
/// constructs both, updates the record, matches both, and reads fields.
fn shapes_src() -> &'static str { common::cinch_corpus::source("export_forms", "shapes") }

/// The same two declarations, exported plain: the abstract form.
fn abstract_shapes_src() -> &'static str { common::cinch_corpus::source("export_forms", "abstract_shapes") }

#[test]
fn a_full_export_lets_an_importer_construct_update_match_and_read() {
    let main = common::cinch_corpus::source("export_forms", "a_full_export_lets_an_importer_construct_update_match_and_read");
    let dir = common::project("export_full", &[("Shapes.cinch", shapes_src()), ("Main.cinch", main)]);
    let code = common::run_executable(&dir, "Main.cinch")
        .unwrap_or_else(|error| panic!("the (..) export does not grant construction, update, matching, and field access: {error}"));
    assert_eq!(code, 0, "the program's checks report {code}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plain `export T` names the type only. Construction, update, a
/// constructor pattern and a field read are each refused from an
/// importer, and each refusal names the `(..)` remedy.
#[test]
fn a_plain_export_refuses_construction_update_matching_and_field_reads() {
    let cases: [(&str, &str, &str, &str); 4] = [
        (
            "construct",
            common::cinch_corpus::source("export_forms", "a_plain_export_refuses_construction_update_matching_and_field_reads"),
            "constructor Pet is not exported by Shapes",
            "write `export Pet (..)` in Shapes",
        ),
        (
            "update",
            common::cinch_corpus::source("export_forms", "a_plain_export_refuses_construction_update_matching_and_field_reads_2"),
            "constructor Pet is not exported by Shapes",
            "write `export Pet (..)` in Shapes",
        ),
        (
            "match",
            common::cinch_corpus::source("export_forms", "a_plain_export_refuses_construction_update_matching_and_field_reads_3"),
            "constructor Pet is not exported by Shapes",
            "write `export Pet (..)` in Shapes",
        ),
        (
            "read",
            common::cinch_corpus::source("export_forms", "a_plain_export_refuses_construction_update_matching_and_field_reads_4"),
            "field name of Pet is not readable here",
            "write `export Pet (..)` in Shapes",
        ),
    ];
    for (tag, main, first, second) in cases {
        let dir = common::project(
            &format!("export_abstract_{tag}"),
            &[("Shapes.cinch", abstract_shapes_src()), ("Main.cinch", main)],
        );
        let error = common::check(&dir, "Main.cinch")
            .expect_err(&format!("a plain export refuses {tag} from an importer"));
        assert!(error.contains(first), "the refusal names the name and module: {error}");
        assert!(error.contains(second), "the refusal names the remedy: {error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The defining module keeps its own access under the abstract form: it
/// constructs, updates, matches and reads its own record, and its
/// importer reaches the value through the function it exports.
#[test]
fn the_defining_module_uses_its_own_abstract_type_freely() {
    let shapes = common::cinch_corpus::source("export_forms", "the_defining_module_uses_its_own_abstract_type_freely");
    let main = common::cinch_corpus::source("export_forms", "the_defining_module_uses_its_own_abstract_type_freely_2");
    let dir = common::project(
        "export_abstract_home",
        &[("Shapes.cinch", shapes), ("Main.cinch", main)],
    );
    let code = common::run_executable(&dir, "Main.cinch").unwrap_or_else(|error| {
        panic!("the defining module keeps its own construction, update, matching and field access: {error}")
    });
    assert_eq!(code, 0, "the program's checks report {code}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plain export does not name a positional type's differently named
/// constructors: they stay out of the surface, which is what `(..)` adds.
#[test]
fn a_plain_export_does_not_name_a_positional_constructor() {
    let main = common::cinch_corpus::source("export_forms", "a_plain_export_does_not_name_a_positional_constructor");
    let dir = common::project(
        "export_abstract_ctor",
        &[("Shapes.cinch", abstract_shapes_src()), ("Main.cinch", main)],
    );
    let error = common::check(&dir, "Main.cinch")
        .expect_err("a plain export does not name a positional constructor");
    assert!(error.contains("has no member `Circle` to import"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A constructor named on its own in the export list is exported as that
/// constructor, beside a plain export of its type: the importer builds
/// with it, and a sibling constructor the list leaves out stays home.
#[test]
fn a_constructor_named_on_its_own_is_exported() {
    let shapes = common::cinch_corpus::source("export_forms", "a_constructor_named_on_its_own_is_exported");
    let main = common::cinch_corpus::source("export_forms", "a_constructor_named_on_its_own_is_exported_2");
    let dir = common::project("export_lone_ctor", &[("Shapes.cinch", shapes), ("Main.cinch", main)]);
    let code = common::run_executable(&dir, "Main.cinch")
        .unwrap_or_else(|error| panic!("a constructor exported by name is not usable by its importer: {error}"));
    assert_eq!(code, 0, "the program's checks report {code}");
    let _ = std::fs::remove_dir_all(&dir);

    let unlisted = common::cinch_corpus::source("export_forms", "a_constructor_named_on_its_own_is_exported_3");
    let dir = common::project("export_lone_ctor_unlisted", &[("Shapes.cinch", shapes), ("Main.cinch", unlisted)]);
    let error = common::check(&dir, "Main.cinch").expect_err("a constructor the export list leaves out stays home");
    assert!(error.contains("Rect"), "the refusal names the constructor: {error}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each exported type records the form the source wrote, and the type
/// name is exported in both forms: an importer of the abstract one still
/// names it in a signature.
#[test]
fn the_interface_records_which_export_form_the_source_wrote() {
    let full = common::project("export_form_full", &[("Shapes.cinch", shapes_src())]);
    common::check(&full, "Shapes.cinch").expect("the (..) export checks");
    let shapes = common::project_interface(&full, "Shapes.cinch", "Shapes");
    let exposure = |name: &str| {
        shapes
            .exports
            .types
            .iter()
            .find(|row| row.name == name)
            .unwrap_or_else(|| panic!("no exported type {name}"))
            .exposure
            .clone()
    };
    assert_eq!(exposure("Pet"), "full", "`Pet (..)` is a full export");
    assert_eq!(exposure("Shape"), "full", "`Shape (..)` is a full export");
    let _ = std::fs::remove_dir_all(&full);

    let plain = common::project("export_form_plain", &[("Shapes.cinch", abstract_shapes_src())]);
    common::check(&plain, "Shapes.cinch").expect("a plain export checks");
    let shapes = common::project_interface(&plain, "Shapes.cinch", "Shapes");
    for row in &shapes.exports.types {
        if row.name == "Pet" || row.name == "Shape" {
            assert_eq!(
                row.exposure, "abstract",
                "`export {}` records the abstract form",
                row.name
            );
        }
    }
    // The abstract row keeps the layout facts a consumer needs, and the
    // field labels stay recorded so the module's own access still
    // resolves. Only the surface access is narrowed.
    let pet = shapes
        .exports
        .types
        .iter()
        .find(|row| row.name == "Pet")
        .expect("the record row");
    assert_eq!(pet.fields, vec!["name".to_string(), "legs".to_string()]);
    let _ = std::fs::remove_dir_all(&plain);

    // The type name itself is exported in both forms.
    let main = common::cinch_corpus::source("export_forms", "the_interface_records_which_export_form_the_source_wrote");
    let dir = common::project(
        "export_abstract_name",
        &[("Shapes.cinch", abstract_shapes_src()), ("Main.cinch", main)],
    );
    common::check(&dir, "Main.cinch").expect("an abstract export still names the type");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `(..)` names a type and nothing else: a value, an unknown name, and a
/// constructor sub-list are each refused with the remedy.
#[test]
fn a_full_export_names_a_type_and_only_a_type() {
    let value = common::cinch_corpus::source("export_forms", "a_full_export_names_a_type_and_only_a_type");
    let error = check_sources(value, "Main.cinch").expect_err("a value is not a type to export with `(..)`");
    assert!(
        error.contains("`answer (..)` names a value, not a type") && error.contains("write `export answer`"),
        "{error}"
    );

    let unknown = common::cinch_corpus::source("export_forms", "a_full_export_names_a_type_and_only_a_type_2");
    let error = check_sources(unknown, "Main.cinch").expect_err("an unknown name is not a type");
    assert!(error.contains("`Missing` is not a name in scope to export with `(..)`"), "{error}");

    let ctors = common::cinch_corpus::source("export_forms", "a_full_export_names_a_type_and_only_a_type_3");
    let error = check_sources(ctors, "Main.cinch").expect_err("a sub-list is `(..)`");
    assert!(error.contains("`(..)`"), "{error}");
}

#[test]
fn imported_constructor_cannot_export_with_dots() {
    let reexport = common::cinch_corpus::source("export_forms", "imported_constructor_cannot_export_with_dots");
    let dir = common::project(
        "export_imported_ctor_dots",
        &[("Shapes.cinch", shapes_src()), ("Main.cinch", reexport)],
    );
    let error = common::check(&dir, "Main.cinch")
        .expect_err("an imported constructor must be refused with `(..)`");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(error.contains("names a value, not a type"), "{error}");
}

#[test]
fn lambda_field_projection_in_non_variable_list_literal() {
    let main = common::cinch_corpus::source("export_forms", "lambda_field_projection_in_non_variable_list_literal");
    check_sources(main, "Main.cinch")
        .expect("map (\\q -> q.name) [Q ...] must infer q's record type from the list literal");
}
