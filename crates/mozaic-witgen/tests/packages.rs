mod common;

use common::generate_wit as generate;
use mozaic_witgen::WitPackage;

#[test]
fn a_package_generates_one_file_with_each_used_type_defined_once() {
    let file = generate(&["package t:blocks@0.1.0;
        interface types { type block-id = string; }
        interface facts {
          use types.{block-id};
          record block-exited { block: block-id }
        }"])
    .unwrap();
    assert_eq!(file.stem, "t_blocks");
    assert_eq!(file.rust.matches("pub type BlockId = String;").count(), 1);
    assert!(file.rust.contains("pub block: BlockId,"), "{}", file.rust);
    assert_eq!(file.typescript.matches("export const BlockId =").count(), 1);
}

#[test]
fn a_renamed_use_becomes_an_alias() {
    let file = generate(&["package t:blocks@0.1.0;
        interface types { type block-id = string; }
        interface facts { use types.{block-id as id}; record block-exited { block: id } }"])
    .unwrap();
    assert!(
        file.rust.contains("pub type Id = BlockId;"),
        "{}",
        file.rust
    );
}

#[test]
fn a_name_defined_in_two_interfaces_is_refused() {
    let error = generate(&["package t:blocks@0.1.0;
        interface types { record cursor { line: u32 } }
        interface facts { record cursor { column: u32 } }"])
    .err()
    .unwrap();
    assert_eq!(
        error.to_string(),
        "`cursor` is defined in both `types` and `facts`; type names must be unique within a package"
    );
}

#[test]
fn a_type_from_another_package_comes_from_that_packages_generated_code() {
    let file = generate(&[
        "package t:shared; interface types { type block-id = string; }",
        "package t:blocks@0.1.0;
        interface facts { use t:shared/types.{block-id}; record block-exited { block: block-id } }",
    ])
    .unwrap();
    assert!(
        file.rust.contains("pub use t_shared::{BlockId};"),
        "{}",
        file.rust
    );
    assert!(!file.rust.contains("pub type BlockId"), "{}", file.rust);
    assert!(file.rust.contains("pub block: BlockId,"), "{}", file.rust);
    assert!(
        file.typescript
            .contains("import { BlockId } from \"./t_shared.ts\""),
        "{}",
        file.typescript
    );
    assert!(
        file.typescript.contains("export { BlockId }"),
        "{}",
        file.typescript
    );
}

#[test]
fn a_query_can_reply_with_another_packages_type_from_an_interface_of_the_same_name() {
    let file = generate(&[
        "package t:ui; interface section { record row { label: string } }",
        "package t:tool@0.1.0;
        interface section { use t:ui/section.{row}; }
        interface facts { record seen { at: u64 } }
        interface folds { use facts.{seen}; }
        interface queries { use section.{row}; rows: func() -> list<row>; }",
    ])
    .unwrap();
    assert!(file.rust.contains("pub use t_ui::{Row};"), "{}", file.rust);
    assert!(
        file.rust.contains("pub type RowsReply = Vec<Row>;"),
        "{}",
        file.rust
    );
    assert!(!file.rust.contains("pub type Row = Row;"), "{}", file.rust);
}

#[test]
fn a_name_taken_by_another_packages_type_is_refused() {
    let error = generate(&[
        "package t:ui; interface section { record row { label: string } }",
        "package t:tool@0.1.0;
        interface types { record row { id: u32 } }
        interface facts { use types.{row}; record seen { row: row } }
        interface folds { use facts.{seen}; }
        interface queries { use t:ui/section.{row as theirs}; rows: func() -> list<theirs>; }",
    ])
    .err()
    .unwrap();
    assert!(
        error.to_string().contains("`row` is defined in both"),
        "{error}"
    );
}

#[test]
fn a_type_named_like_a_generated_item_is_refused() {
    for (wit_name, generated) in [
        ("bytes", "Bytes"),
        ("schema", "Schema"),
        ("fold", "Fold"),
        ("any-fact", "AnyFact"),
    ] {
        let wit =
            format!("package t:blocks@0.1.0; interface types {{ record {wit_name} {{ a: u32 }} }}");
        let error = generate(&[&wit]).err().unwrap();
        assert_eq!(
            error.to_string(),
            format!(
                "`{wit_name}` would be named `{generated}`, which the generated code already uses; rename it"
            )
        );
    }
}

#[test]
fn a_package_loads_beside_packages_it_doesnt_use_even_when_they_cant_resolve() {
    let dir = tempfile::tempdir().unwrap();
    for (file, wit) in [
        (
            "blocks.wit",
            "package t:blocks@0.1.0; interface facts { use t:shell/facts@0.2.0.{started}; }",
        ),
        (
            "shell.wit",
            "package t:shell@0.2.0; interface facts { record started { at: u64 } }",
        ),
        (
            "agent.wit",
            "package t:agent@0.1.0; interface reacts { use t:gone/facts@1.0.0.{left}; }",
        ),
    ] {
        std::fs::write(dir.path().join(file), wit).unwrap();
    }
    let loaded = WitPackage::load_beside(&dir.path().join("blocks.wit"), &[dir.path()]).unwrap();
    let names: Vec<String> = loaded
        .resolve
        .packages
        .iter()
        .map(|(_, package)| package.name.to_string())
        .collect();
    assert_eq!(names, ["t:shell@0.2.0", "t:blocks@0.1.0"]);
}

#[test]
fn a_neighbor_that_doesnt_parse_only_breaks_the_packages_that_use_it() {
    let dir = tempfile::tempdir().unwrap();
    let wit = dir.path().join("tool.wit");
    std::fs::write(
        &wit,
        "package t:tool@0.1.0; interface facts { record seen { at: u64 } }",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("broken.wit"),
        "package t:broken; interface {",
    )
    .unwrap();
    let loaded = WitPackage::load_beside(&wit, &[dir.path()]).unwrap();
    assert_eq!(
        loaded.resolve.packages[loaded.package].name.to_string(),
        "t:tool@0.1.0"
    );
}

#[test]
fn an_optional_package_that_isnt_installed_drops_out_and_a_newer_compatible_one_is_used() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("terminal.wit"),
        "package t:terminal@0.5.3; interface facts { record started { cwd: string } } interface queries { now: func() -> string; } world optional { import t:attention/requests@0.1.0; }",
    )
    .unwrap();
    let wit = dir.path().join("scratch.wit");
    std::fs::write(
        &wit,
        "package t:scratch@0.1.0;
        interface reacts {
          use t:terminal/facts@0.5.0.{started};
          use t:agent/facts@0.8.0.{turned};
        }
        world uses { import t:terminal/queries@0.5.0; }
        world optional { import t:agent/requests@0.8.0; }",
    )
    .unwrap();
    let loaded = WitPackage::load_beside(&wit, &[dir.path()]).unwrap();
    let uses: Vec<(&str, bool, bool)> = loaded
        .uses
        .iter()
        .map(|used| (used.package.as_str(), used.optional, used.installed))
        .collect();
    assert_eq!(
        uses,
        [("t:terminal", false, true), ("t:agent", true, false)]
    );
    std::fs::write(
        dir.path().join("terminal.wit"),
        "package t:terminal@0.6.0; interface facts { record started { cwd: string } } interface queries { now: func() -> string; }",
    )
    .unwrap();
    assert!(WitPackage::load_beside(&wit, &[dir.path()]).is_err());
}

#[test]
fn a_package_used_twice_is_read_once_so_a_stale_copy_beside_it_cant_break_the_load() {
    let shipped = tempfile::tempdir().unwrap();
    let yours = tempfile::tempdir().unwrap();
    for (file, wit) in [
        (
            "base.wit",
            "package t:base@0.1.0; interface types { type id = string; }",
        ),
        (
            "mid.wit",
            "package t:mid@0.1.0; interface types { use t:base/types@0.1.0.{id}; record named { id: id } }",
        ),
    ] {
        std::fs::write(shipped.path().join(file), wit).unwrap();
    }
    std::fs::write(
        yours.path().join("base.wit"),
        "package t:base@0.1.0; interface types { use t:shell/facts@0.5.0.{started}; type id = string; }",
    )
    .unwrap();
    let wit = shipped.path().join("top.wit");
    std::fs::write(
        &wit,
        "package t:top@0.1.0; interface types { use t:base/types@0.1.0.{id}; use t:mid/types@0.1.0.{named}; }",
    )
    .unwrap();
    let loaded = WitPackage::load_beside(&wit, &[shipped.path(), yours.path()]).unwrap();
    let mut names: Vec<String> = loaded
        .resolve
        .packages
        .iter()
        .map(|(_, package)| package.name.to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["t:base@0.1.0", "t:mid@0.1.0", "t:top@0.1.0"]);
}
