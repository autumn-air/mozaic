mod common;

use std::path::{Path, PathBuf};

use common::generate_wit as generate;
use mozaic_witgen::uses::OutOfRange;
use mozaic_witgen::{WitPackage, WitSource, declared, package_line, wit_sources};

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

fn extension(dir: &Path, folder: &str, wit: &str, manifest: &str) -> PathBuf {
    let file = dir.join(folder).join("wit").join(format!("{folder}.wit"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, wit).unwrap();
    std::fs::write(dir.join(folder).join("mozaic.toml"), manifest).unwrap();
    file
}

fn provider(dir: &Path, folder: &str, version: &str) {
    extension(
        dir,
        folder,
        &format!(
            "package t:agent@{version}; interface facts {{ record turned {{ at: u64 }} }} interface queries {{ now: func() -> string; }}"
        ),
        "",
    );
}

fn beside(dir: &Path, wit: &Path) -> anyhow::Result<WitPackage> {
    let dirs = mozaic_witgen::extension_wit_dirs(dir).unwrap();
    let dirs: Vec<&Path> = dirs.iter().map(PathBuf::as_path).collect();
    WitPackage::load_beside(wit, &dirs)
}

fn resolved(loaded: &WitPackage) -> Vec<String> {
    loaded
        .resolved
        .iter()
        .flat_map(|(package, versions)| {
            versions
                .iter()
                .map(move |version| format!("{package}@{version}"))
        })
        .collect()
}

const HEARS_AGENT: &str = "package t:queue@0.1.0;
    interface reacts { use t:agent/facts@0.13.0.{turned}; }
    world uses { import t:agent/queries@0.13.0; }";

const CAN_HEAR_AGENT: &str = "package t:queue@0.1.0;
    interface reacts { use t:agent/facts@0.13.0.{turned}; }
    world optional { import t:agent/queries@0.13.0; }";

const TWO_MINORS: &str = "[uses]\n\"t:agent\" = \">=0.13, <0.15\"\n";

#[test]
fn a_range_takes_the_newest_version_in_it_when_the_pinned_one_isnt_there() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "a", "0.13.4");
    provider(dir.path(), "b", "0.14.2");
    provider(dir.path(), "c", "0.14.1");
    provider(dir.path(), "d", "0.15.0");
    let wit = extension(dir.path(), "queue", HEARS_AGENT, TWO_MINORS);
    let loaded = beside(dir.path(), &wit).unwrap();
    assert_eq!(resolved(&loaded), ["t:agent@0.14.2"]);
    assert!(
        loaded
            .resolve
            .packages
            .iter()
            .any(|(_, package)| package.name.to_string() == "t:agent@0.14.2")
    );
}

#[test]
fn a_build_uses_the_pinned_version_from_history_while_its_in_range() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "agent", "0.14.0");
    let history = dir.path().join("agent/wit/history");
    std::fs::create_dir_all(&history).unwrap();
    std::fs::write(
        history.join("agent@0.13.0.wit"),
        "package t:agent@0.13.0; interface facts { record turned { at: u64 } } interface queries { now: func() -> string; }",
    )
    .unwrap();
    let wit = extension(dir.path(), "queue", HEARS_AGENT, TWO_MINORS);
    assert_eq!(
        resolved(&beside(dir.path(), &wit).unwrap()),
        ["t:agent@0.13.0"]
    );
    let wit = extension(
        dir.path(),
        "queue",
        HEARS_AGENT,
        "[uses]\n\"t:agent\" = \">=0.14\"\n",
    );
    assert_eq!(
        resolved(&beside(dir.path(), &wit).unwrap()),
        ["t:agent@0.14.0"]
    );
}

#[test]
fn a_package_out_of_range_stops_the_load_and_says_what_is_installed() {
    let dir = tempfile::tempdir().unwrap();
    let wit = extension(dir.path(), "queue", HEARS_AGENT, TWO_MINORS);
    let stopped = || {
        let error = beside(dir.path(), &wit).err().unwrap();
        error
            .chain()
            .find_map(|cause| cause.downcast_ref::<OutOfRange>())
            .unwrap()
            .clone()
    };
    assert_eq!(
        stopped().to_string(),
        "it works with t:agent >=0.13, <0.15, which isn't installed"
    );
    provider(dir.path(), "a", "0.12.0");
    provider(dir.path(), "b", "0.15.0");
    assert_eq!(
        stopped().to_string(),
        "it works with t:agent >=0.13, <0.15, and 0.15.0 is installed"
    );
}

#[test]
fn of_several_packages_out_of_range_the_first_by_name_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let wit = extension(
        dir.path(),
        "queue",
        "package t:queue@0.1.0; world uses { import t:web/queries@0.1.0; import t:agent/queries@0.13.0; }",
        "[uses]\n\"t:web\" = \"0.1\"\n\"t:agent\" = \"0.13\"\n",
    );
    assert_eq!(
        beside(dir.path(), &wit).err().unwrap().to_string(),
        "it works with t:agent 0.13, which isn't installed"
    );
}

#[test]
fn an_optional_package_out_of_range_drops_out_even_when_its_pin_would_accept_it() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "agent", "0.13.5");
    for (range, heard) in [(">=0.13, <0.15", true), (">=0.12, <0.13.3", false)] {
        let wit = extension(
            dir.path(),
            "queue",
            CAN_HEAR_AGENT,
            &format!("[uses]\n\"t:agent\" = \"{range}\"\n"),
        );
        let loaded = beside(dir.path(), &wit).unwrap();
        assert_eq!(loaded.resolved.contains_key("t:agent"), heard, "{range}");
        let uses: Vec<(&str, bool, bool)> = loaded
            .uses
            .iter()
            .map(|used| (used.package.as_str(), used.optional, used.installed))
            .collect();
        assert_eq!(uses, [("t:agent", true, heard)], "{range}");
    }
}

#[test]
fn a_package_with_no_range_still_follows_its_pin() {
    let dir = tempfile::tempdir().unwrap();
    let wit = extension(
        dir.path(),
        "queue",
        HEARS_AGENT,
        "[uses]\nmozaic = \">=9\"\n\"t:web\" = \">=9\"\n",
    );
    provider(dir.path(), "a", "0.13.1");
    provider(dir.path(), "b", "0.13.2");
    assert_eq!(
        resolved(&beside(dir.path(), &wit).unwrap()),
        ["t:agent@0.13.1"]
    );
    provider(dir.path(), "a", "0.14.0");
    provider(dir.path(), "b", "0.14.0");
    let error = beside(dir.path(), &wit).err().unwrap();
    assert!(
        format!("{error:#}").contains("package 't:agent@0.13.0' not found"),
        "{error:#}"
    );
}

#[test]
fn a_neighbor_whose_range_cant_be_met_or_read_still_loads_beside_its_user() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "a", "0.16.0");
    provider(dir.path(), "b", "0.15.0");
    let neighbor = |manifest: &str| {
        extension(
            dir.path(),
            "mid",
            "package t:mid@0.1.0; interface types { use t:agent/facts@0.13.0.{turned}; record held { turned: turned } }",
            manifest,
        );
    };
    let wit = extension(
        dir.path(),
        "top",
        "package t:top@0.1.0; interface types { use t:mid/types@0.1.0.{held}; }",
        "",
    );
    let agent = || {
        beside(dir.path(), &wit).map(|loaded| {
            loaded
                .resolve
                .packages
                .iter()
                .map(|(_, package)| package.name.to_string())
                .find(|name| name.starts_with("t:agent"))
                .unwrap()
        })
    };
    neighbor(TWO_MINORS);
    assert_eq!(agent().unwrap(), "t:agent@0.16.0");
    neighbor("[uses]\n\"t:agent\" = \">=0.15, <0.16\"\n");
    assert_eq!(agent().unwrap(), "t:agent@0.15.0");
    neighbor("[uses]\n\"t:agent\" = \"soon\"\n");
    assert!(format!("{:#}", agent().unwrap_err()).contains("'t:agent@0.13.0' not found"));
    provider(dir.path(), "b", "0.13.0");
    assert_eq!(agent().unwrap(), "t:agent@0.13.0");
}

#[test]
fn a_range_that_cant_be_read_stops_the_package_it_is_written_for() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "agent", "0.13.0");
    let wit = extension(
        dir.path(),
        "queue",
        HEARS_AGENT,
        "[uses]\n\"t:agent\" = \"0.13+\"\n",
    );
    assert_eq!(
        format!("{:#}", beside(dir.path(), &wit).err().unwrap()),
        "mozaic.toml's [uses]: \"t:agent\" = \"0.13+\" isn't a range of versions, such as \">=0.13, <0.15\""
    );
}

#[test]
fn what_a_package_resolved_to_is_told_with_and_without_ranges() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "agent", "0.13.2");
    extension(
        dir.path(),
        "web",
        "package t:web@0.4.0; interface queries { now: func() -> string; }",
        "",
    );
    let wit = extension(
        dir.path(),
        "queue",
        "package t:queue@0.1.0; world uses { import t:web/queries@0.2.0; import t:agent/queries@0.13.0; } world optional { import t:git/queries@0.1.0; }",
        "[uses]\n\"t:web\" = \">=0.2\"\n",
    );
    assert_eq!(
        resolved(&beside(dir.path(), &wit).unwrap()),
        ["t:agent@0.13.2", "t:web@0.4.0"]
    );
}

#[test]
fn a_package_pinned_at_two_versions_tells_both_and_beside_one_version_only_that_one() {
    let dir = tempfile::tempdir().unwrap();
    provider(dir.path(), "a", "0.13.0");
    provider(dir.path(), "b", "0.14.0");
    let wit = extension(
        dir.path(),
        "queue",
        "package t:queue@0.1.0;
        interface types { use t:agent/facts@0.13.0.{turned}; }
        world uses { import t:agent/queries@0.14.0; }",
        TWO_MINORS,
    );
    assert_eq!(
        resolved(&beside(dir.path(), &wit).unwrap()),
        ["t:agent@0.13.0", "t:agent@0.14.0"]
    );
    let source = WitSource::read(&wit).unwrap();
    let running = wit_sources(&[&dir.path().join("b/wit")]).unwrap();
    let loaded = WitPackage::load_among(&source, &[&running[0]], &[]).unwrap();
    assert_eq!(resolved(&loaded), ["t:agent@0.14.0"]);
}

#[test]
fn a_package_is_named_by_its_line_even_when_the_rest_cant_be_read() {
    for (wit, package) in [
        (
            "/// package t:doc@1.0.0;\npackage t:queue@0.1.0;\ninterface {",
            Some("t:queue"),
        ),
        ("package t:queue;", Some("t:queue")),
        ("package queue@0.1.0;", None),
        ("package t:queue@0.1.0", None),
        ("interface types {}", None),
    ] {
        assert_eq!(package_line(wit).as_deref(), package, "{wit}");
    }
}

fn named(dirs: &[PathBuf], dir: &Path) -> Vec<String> {
    dirs.iter()
        .map(|each| each.strip_prefix(dir).unwrap().display().to_string())
        .collect()
}

#[test]
fn a_download_is_left_out_beside_a_folder_of_yours_that_holds_its_package() {
    let dir = tempfile::tempdir().unwrap();
    let (yours, installed) = (dir.path().join("extensions"), dir.path().join("installed"));
    let dirs = || {
        let dirs = mozaic_witgen::extension_wit_dirs_beside(&yours, &installed).unwrap();
        named(&dirs, dir.path())
    };
    assert_eq!(dirs(), Vec::<String>::new());
    provider(&installed, "t-agent", "0.13.0");
    provider(&installed, "t-other", "0.1.0");
    std::fs::write(
        installed.join("t-other/wit/t-other.wit"),
        "package t:other@0.1.0;",
    )
    .unwrap();
    std::fs::create_dir_all(installed.join("t-agent/wit/history")).unwrap();
    let downloads = [
        "installed/t-agent/wit",
        "installed/t-agent/wit/history",
        "installed/t-other/wit",
    ];
    assert_eq!(dirs(), downloads);
    provider(&yours, "mine", "0.14.0");
    assert_eq!(dirs(), ["extensions/mine/wit", "installed/t-other/wit"]);
    std::fs::write(
        yours.join("mine/wit/mine.wit"),
        "package t:agent@0.14.0; interface {",
    )
    .unwrap();
    let all = [&["extensions/mine/wit"], downloads.as_slice()].concat();
    assert_eq!(dirs(), all);
}

#[test]
fn downloads_that_cant_be_read_are_left_out() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (yours, installed) = (dir.path().join("extensions"), dir.path().join("installed"));
    provider(&yours, "mine", "0.14.0");
    provider(&installed, "t-other", "0.1.0");
    for folder in [installed.clone(), installed.join("t-other/wit")] {
        let mode =
            |mode| std::fs::set_permissions(&folder, PermissionsExt::from_mode(mode)).unwrap();
        mode(0o000);
        let dirs = mozaic_witgen::extension_wit_dirs_beside(&yours, &installed);
        mode(0o755);
        assert_eq!(named(&dirs.unwrap(), dir.path()), ["extensions/mine/wit"]);
    }
}

#[test]
fn what_a_wit_file_declares_is_read_without_the_packages_it_uses() {
    let wit = "/*\npackage me:other@9.0.0;\n*/\npackage kim:queue@0.3.0-rc.1;
        interface reacts { use mozaic:git/facts@0.5.0.{seen}; }
        world optional { import mozaic:agent/requests@0.13.0; }";
    let declared = declared(Path::new("wit/queue.wit"), wit).unwrap();
    assert_eq!(declared.package, "kim:queue");
    assert_eq!(declared.version, "0.3.0-rc.1");
    assert_eq!(declared.optional, ["mozaic:agent"]);
}

#[test]
fn a_wit_file_with_no_version_declares_nothing() {
    let said = declared(Path::new("wit/queue.wit"), "package kim:queue;")
        .err()
        .unwrap()
        .to_string();
    assert_eq!(said, "wit/queue.wit's package line has no version");
}
