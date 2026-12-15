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
//!                    item, and a plain item still grants full access in
//!                    this phase;
//!   the refusal      `(..)` on a name that is not a type, and a sub-list
//!                    that names constructors, both fail with the remedy.
//!
//! Every probe runs through the same frontend the rest of the suite uses,
//! so the self-hosted compiler is held to the same answers.

mod common;

use common::source_frontend::check_sources;

/// A record and a positional type, exported with `(..)`: the importer
/// constructs both, updates the record, matches both, and reads fields.
const SHAPES: &str = "\
export Pet (..), Shape (..)

data Pet = { name: String, legs: Int }

data Shape
  | Circle: Int -> Shape
  | Rect: Int -> Int -> Shape
";

#[test]
fn a_full_export_lets_an_importer_construct_update_match_and_read() {
    let main = "\
import Shapes (Pet, Shape, Circle, Rect)

area: Shape -> Int
area shape = case shape of
  Circle r -> r * r
  Rect w h -> w * h

rename: Pet -> Pet
rename pet = Pet { ..pet, name = \"max\" }

main: Int
main =
  let pet = Pet { name = \"rex\", legs = 4 } in
  let older = rename pet in
  let circle = Circle 3 in
  let rect = Rect 2 5 in
  if pet.name /= \"rex\" || pet.legs /= 4 then 1
  else if older.name /= \"max\" || older.legs /= 4 then 2
  else if area circle /= 9 then 3
  else if area rect /= 10 then 4
  else if pet.name /= \"rex\" then 5
  else 0
";
    let dir = common::project("export_full", &[("Shapes.cinch", SHAPES), ("Main.cinch", main)]);
    let code = common::run_executable(&dir, "Main.cinch")
        .unwrap_or_else(|error| panic!("the (..) export does not grant construction, update, matching, and field access: {error}"));
    assert_eq!(code, 0, "the program's checks report {code}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A plain `export T` records the abstract form in the interface while
/// still granting full access, and `export T (..)` records `full`.
#[test]
fn the_interface_records_which_export_form_the_source_wrote() {
    let full = common::project("export_form_full", &[("Shapes.cinch", SHAPES)]);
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

    let plain_shapes = SHAPES.replace("Pet (..), Shape (..)", "Pet, Shape");
    let plain = common::project("export_form_plain", &[("Shapes.cinch", &plain_shapes)]);
    common::check(&plain, "Shapes.cinch").expect("a plain export checks");
    let shapes = common::project_interface(&plain, "Shapes.cinch", "Shapes");
    for row in &shapes.exports.types {
        if row.name == "Pet" || row.name == "Shape" {
            assert_eq!(
                row.exposure, "abstract",
                "`export {}` records the abstract form it will become",
                row.name
            );
        }
    }
    // A plain export keeps today's meaning: a record's constructor is the
    // type's own name, so naming the type names its construction and its
    // fields still read. A positional type's differently named
    // constructors are not named by it, which is what `(..)` adds.
    let main = "\
import Shapes (Pet, Shape)

main: Int
main =
  let pet = Pet { name = \"rex\", legs = 4 } in
  let older = Pet { ..pet, legs = 5 } in
  if pet.name /= \"rex\" || pet.legs /= 4 || older.legs /= 5 then 1 else 0
";
    let dir = common::project("export_form_plain_use", &[("Shapes.cinch", &plain_shapes), ("Main.cinch", main)]);
    let code = common::run_executable(&dir, "Main.cinch")
        .unwrap_or_else(|error| panic!("a plain record export still grants construction, update, and fields: {error}"));
    assert_eq!(code, 0, "the program's checks report {code}");
    let _ = std::fs::remove_dir_all(&dir);

    let ctor = "\
import Shapes (Shape, Circle)

main: Int
main = 0
";
    let dir = common::project("export_form_plain_ctor", &[("Shapes.cinch", &plain_shapes), ("Main.cinch", ctor)]);
    let error = common::check(&dir, "Main.cinch").expect_err("a plain export does not name a positional constructor");
    assert!(error.contains("has no member `Circle` to import"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&plain);
}

/// `(..)` names a type and nothing else: a value, an unknown name, and a
/// constructor sub-list are each refused with the remedy.
#[test]
fn a_full_export_names_a_type_and_only_a_type() {
    let value = "\
export answer (..)

answer: Int
answer = 7

main: Int
main = answer
";
    let error = check_sources(value, "Main.cinch").expect_err("a value is not a type to export with `(..)`");
    assert!(
        error.contains("`answer (..)` names a value, not a type") && error.contains("write `export answer`"),
        "{error}"
    );

    let unknown = "export Missing (..)\n\nmain: Int\nmain = 0\n";
    let error = check_sources(unknown, "Main.cinch").expect_err("an unknown name is not a type");
    assert!(error.contains("`Missing` is not a name in scope to export with `(..)`"), "{error}");

    let ctors = "\
data Pet = { name: String }

export Pet (Pet)
";
    let error = check_sources(ctors, "Main.cinch").expect_err("a sub-list is `(..)`");
    assert!(error.contains("`(..)`"), "{error}");
}
