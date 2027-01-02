use std::path::Path;

use mozaic_witgen::WitPackage;
use mozaic_witgen::lints::{
    Repeated, StalePin, breaking, changed, repeated_records, stale_pins, undocumented, unmet_ranges,
};

const PORTS: &str = "
/// Watches what each shell listens on.
package t:ports@0.1.0;

interface types {
  record port {
    number: u16,
    process: string,
  }
}

interface facts {
  use types.{port};

  /// A shell started listening.
  record port-opened {
    terminal: string,
    number: u16,
    process: string,
  }

  record port-closed {
    terminal: string,
    port: port,
  }
}

interface requests {
  /// Stops whatever listens on a port.
  stop: func(number: u16) -> result<_, string>;
  forget: func(number: u16) -> result<_, string>;
}

interface folds {
  use facts.{port-opened, port-closed};
}

interface queries {
  use types.{port};

  open-ports: func() -> list<port>;
}
";

fn ports() -> WitPackage {
    WitPackage::parse(&[PORTS]).unwrap()
}

#[test]
fn whatever_others_can_build_on_needs_a_doc_comment() {
    assert_eq!(
        undocumented(&ports()).unwrap(),
        [
            "t:ports/forget",
            "t:ports/open-ports",
            "t:ports/port-closed"
        ]
    );
    let bare = PORTS.replace("/// Watches what each shell listens on.\n", "");
    let bare = WitPackage::parse(&[&bare]).unwrap();
    assert_eq!(undocumented(&bare).unwrap()[0], "t:ports");
}

#[test]
fn a_fact_that_repeats_a_records_fields_is_found_and_one_holding_it_is_not() {
    assert_eq!(
        repeated_records(&ports()).unwrap(),
        [Repeated {
            fact: "t:ports/port-opened".into(),
            record: "port".into(),
        }]
    );
    let held = PORTS.replace(
        "    number: u16,\n    process: string,\n  }\n\n  record port-closed",
        "    port: port,\n  }\n\n  record port-closed",
    );
    assert_eq!(
        repeated_records(&WitPackage::parse(&[&held]).unwrap()).unwrap(),
        []
    );
}

#[test]
fn a_shape_change_or_removal_is_named_and_a_doc_change_or_addition_is_not() {
    let documented = PORTS.replace(
        "  record port-closed",
        "  /// A shell stopped listening.\n  record port-closed",
    );
    assert_eq!(
        changed(&ports(), &WitPackage::parse(&[&documented]).unwrap()).unwrap(),
        None
    );
    let added = PORTS.replace(
        "  forget: func",
        "  stop-all: func() -> result<_, string>;\n  forget: func",
    );
    assert_eq!(
        changed(&ports(), &WitPackage::parse(&[&added]).unwrap()).unwrap(),
        None
    );
    let removed = PORTS.replace("  forget: func(number: u16) -> result<_, string>;\n", "");
    assert_eq!(
        changed(&ports(), &WitPackage::parse(&[&removed]).unwrap()).unwrap(),
        Some("t:ports/forget".into())
    );
    let reshaped = PORTS.replace("    port: port,\n", "    port: port,\n    at: u64,\n");
    assert_eq!(
        changed(&ports(), &WitPackage::parse(&[&reshaped]).unwrap()).unwrap(),
        Some("t:ports/port-closed".into())
    );
}

const NOTES: &str = "
package t:notes@0.1.0;

interface types {
  record tag {
    name: string,
  }

  record pair {
    left: tag,
    right: option<tag>,
  }

  variant place {
    nowhere,
    page(tag),
    line(u32),
  }

  enum tone {
    calm,
    loud,
  }

  flags marks {
    bold,
  }

  type id = string;
  type spare = tuple<u8, tag>;
}

interface facts {
  use types.{id, tag, place, tone, marks};

  record noted {
    id: id,
    tags: list<tag>,
    place: place,
    tone: tone,
    marks: marks,
    by: option<string>,
  }
}

interface live {
  record typing {
    text: string,
  }
}

interface requests {
  use types.{tag};

  note: func(text: string) -> result<tag, string>;
  forget: func(text: string) -> result<_, string>;
}

interface folds {
  use facts.{noted};
}

interface queries {
  use types.{pair};

  notes: func(tag: string) -> list<pair>;
}

interface settings {
  enum order {
    newest,
    oldest,
  }

  record settings {
    order: order,
  }
}

world uses {
}
";

fn breaks(edits: &[(&str, &str)]) -> Option<String> {
    let edited = edits.iter().fold(NOTES.to_owned(), |wit, (from, to)| {
        assert!(wit.contains(from), "{from}");
        wit.replacen(from, to, 1)
    });
    breaking(
        &WitPackage::parse(&[NOTES]).unwrap(),
        &WitPackage::parse(&[&edited]).unwrap(),
    )
    .unwrap()
}

#[test]
fn adding_a_name_or_an_optional_field_anywhere_breaks_nothing() {
    for (what, edits) in [
        ("nothing", vec![]),
        (
            "a doc comment",
            vec![("  record noted {", "  /// A note.\n  record noted {")],
        ),
        (
            "a fact",
            vec![(
                "  record noted {",
                "  record gone { id: id }\n  record noted {",
            )],
        ),
        (
            "a request and a query",
            vec![
                (
                    "  forget: func",
                    "  clear: func() -> result;\n  forget: func",
                ),
                ("  notes: func", "  count: func() -> u32;\n  notes: func"),
            ],
        ),
        (
            "a named type",
            vec![("  enum tone {", "  enum size { small }\n  enum tone {")],
        ),
        (
            "an optional field at the top of a fact",
            vec![(
                "    by: option<string>,",
                "    by: option<string>,\n    at: option<u64>,",
            )],
        ),
        (
            "one through an alias",
            vec![
                (
                    "  type id = string;",
                    "  type id = string;\n  type maybe = option<u64>;",
                ),
                (
                    "  use types.{id, tag, place",
                    "  use types.{maybe, id, tag, place",
                ),
                (
                    "    by: option<string>,",
                    "    by: option<string>,\n    at: maybe,",
                ),
            ],
        ),
        (
            "one nested in a list, an option, a tuple, a reply and a case",
            vec![(
                "    name: string,",
                "    name: string,\n    color: option<string>,",
            )],
        ),
        (
            "one in a live update",
            vec![(
                "    text: string,\n",
                "    text: string,\n    at: option<u64>,\n",
            )],
        ),
        (
            "an optional argument",
            vec![
                (
                    "note: func(text: string)",
                    "note: func(text: string, by: option<string>)",
                ),
                (
                    "notes: func(tag: string)",
                    "notes: func(tag: string, first: option<u32>)",
                ),
            ],
        ),
        (
            "a new setting",
            vec![("    order: order,", "    order: order,\n    loud: bool,")],
        ),
        (
            "the fields and cases in another order",
            vec![
                ("    calm,\n    loud,", "    loud,\n    calm,"),
                (
                    "    id: id,\n    tags: list<tag>,",
                    "    tags: list<tag>,\n    id: id,",
                ),
            ],
        ),
        (
            "a fact it stopped folding",
            vec![
                (
                    "  record noted {",
                    "  record gone { id: id }\n  record noted {",
                ),
                ("use facts.{noted}", "use facts.{gone}"),
            ],
        ),
    ] {
        assert_eq!(breaks(&edits), None, "{what}");
    }
}

#[test]
fn whatever_changes_what_was_there_is_named() {
    for (what, edits, named) in [
        (
            "a setting with another type beside a new one",
            vec![("    order: order,", "    order: bool,\n    loud: bool,")],
            "settings",
        ),
        (
            "a setting that is gone",
            vec![("    order: order,", "    loud: bool,")],
            "settings",
        ),
        (
            "a needed field",
            vec![(
                "    by: option<string>,",
                "    by: option<string>,\n    at: u64,",
            )],
            "noted",
        ),
        (
            "a needed field in a record a fact holds",
            vec![("    name: string,", "    name: string,\n    color: string,")],
            "note",
        ),
        (
            "a field gone, though it was optional",
            vec![("    by: option<string>,\n", "")],
            "noted",
        ),
        (
            "a field with another name",
            vec![("    by: option<string>,", "    author: option<string>,")],
            "noted",
        ),
        (
            "a field of another type",
            vec![("    by: option<string>,", "    by: option<u32>,")],
            "noted",
        ),
        (
            "a field that became optional",
            vec![("    id: id,", "    id: option<id>,")],
            "noted",
        ),
        (
            "a field that stopped being optional",
            vec![("    by: option<string>,", "    by: string,")],
            "noted",
        ),
        (
            "a list that may be unset",
            vec![("    tags: list<tag>,", "    tags: option<list<tag>>,")],
            "noted",
        ),
        (
            "a list whose items may be unset",
            vec![("    tags: list<tag>,", "    tags: list<option<tag>>,")],
            "noted",
        ),
        (
            "a new enum case",
            vec![("    loud,", "    loud,\n    sharp,")],
            "noted",
        ),
        ("an enum case gone", vec![("    loud,\n", "")], "noted"),
        (
            "a new variant case",
            vec![("    line(u32),", "    line(u32),\n    book,")],
            "noted",
        ),
        (
            "a variant case gone",
            vec![("    line(u32),\n", "")],
            "noted",
        ),
        (
            "a case that holds another type",
            vec![("    line(u32),", "    line(u64),")],
            "noted",
        ),
        (
            "a bare case that now holds something optional",
            vec![("    nowhere,", "    nowhere(option<string>),")],
            "noted",
        ),
        (
            "a bare case that now holds a record of optional fields",
            vec![
                ("    nowhere,", "    nowhere(why),"),
                (
                    "  enum tone {",
                    "  record why { text: option<string> }\n  enum tone {",
                ),
            ],
            "noted",
        ),
        (
            "a new flag",
            vec![("    bold,", "    bold,\n    faint,")],
            "noted",
        ),
        (
            "an alias of another type",
            vec![("  type id = string;", "  type id = u64;")],
            "noted",
        ),
        (
            "a longer tuple in a type nothing else names",
            vec![("tuple<u8, tag>", "tuple<u8, tag, option<u8>>")],
            "spare",
        ),
        (
            "a live update gone",
            vec![("  record typing {\n    text: string,\n  }\n", "")],
            "typing",
        ),
        (
            "a needed argument",
            vec![(
                "note: func(text: string)",
                "note: func(text: string, by: string)",
            )],
            "note",
        ),
        (
            "a request gone",
            vec![("  forget: func(text: string) -> result<_, string>;\n", "")],
            "forget",
        ),
        (
            "a reply where there was none",
            vec![(
                "forget: func(text: string) -> result<_, string>",
                "forget: func(text: string) -> result<option<string>, string>",
            )],
            "forget",
        ),
        (
            "a request that became a query",
            vec![
                ("  forget: func(text: string) -> result<_, string>;\n", ""),
                (
                    "  notes: func",
                    "  forget: func(text: string) -> result<_, string>;\n  notes: func",
                ),
            ],
            "forget",
        ),
        (
            "a query's argument gone",
            vec![("notes: func(tag: string)", "notes: func()")],
            "notes",
        ),
        (
            "a query that answers something else",
            vec![("-> list<pair>", "-> option<pair>")],
            "notes",
        ),
        (
            "a fact that became a live update",
            vec![
                (
                    "interface live {",
                    "interface live {\n  use types.{id};\n  record gone { id: id }",
                ),
                ("  record typing {\n    text: string,\n  }\n", ""),
            ],
            "typing",
        ),
        (
            "a named type nothing else names, gone",
            vec![("  type spare = tuple<u8, tag>;\n", "")],
            "spare",
        ),
        (
            "a named type in another interface",
            vec![
                ("  type spare = tuple<u8, tag>;\n", ""),
                (
                    "interface facts {",
                    "interface more {\n  use types.{tag};\n  type spare = tuple<u8, tag>;\n}\n\ninterface facts {",
                ),
            ],
            "spare",
        ),
        (
            "a name others could use from where it was passed on",
            vec![(
                "  use types.{tag};\n\n  note: func(text: string) -> result<tag, string>;",
                "  use types.{tag as label};\n\n  note: func(text: string) -> result<label, string>;",
            )],
            "tag",
        ),
        (
            "a settings type that changed",
            vec![("    oldest,", "    oldest,\n    longest,")],
            "order",
        ),
        (
            "another package",
            vec![("package t:notes@", "package t:jottings@")],
            "forget",
        ),
    ] {
        assert_eq!(breaks(&edits), Some(format!("t:notes/{named}")), "{what}");
    }
}

#[test]
fn a_new_setting_breaks_a_fact_that_holds_the_settings() {
    let held = NOTES
        .replacen(
            "  use types.{id, tag, place, tone, marks};",
            "  use types.{id, tag, place, tone, marks};\n  use settings.{settings};",
            1,
        )
        .replacen(
            "    by: option<string>,",
            "    by: option<string>,\n    under: settings,",
            1,
        );
    let more = held.replacen("    order: order,", "    order: order,\n    loud: bool,", 1);
    let [held, more] = [held, more].map(|wit| WitPackage::parse(&[&wit]).unwrap());
    assert_eq!(
        breaking(&held, &more).unwrap(),
        Some("t:notes/noted".to_owned())
    );
}

fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_pin_the_installed_version_no_longer_fits_is_stale() {
    let installed = tempfile::tempdir().unwrap();
    let mine = tempfile::tempdir().unwrap();
    write(
        installed.path(),
        "terminal.wit",
        "package t:terminal@0.6.2; interface facts { record cleared { at: u64 } }",
    );
    let pinned = |version: &str| {
        let path = write(
            mine.path(),
            "mine.wit",
            &format!(
                "package t:mine@0.1.0; interface reacts {{ use t:terminal/facts@{version}.{{cleared}}; }}"
            ),
        );
        stale_pins(&path, &[installed.path()]).unwrap()
    };
    assert_eq!(
        pinned("0.5.0"),
        [StalePin {
            wanted: "t:terminal@0.5.0".into(),
            installed: "0.6.2".into(),
        }]
    );
    assert_eq!(pinned("0.6.0"), []);
    assert_eq!(pinned("0.6.2"), []);
}

fn with_range(range: &str, wit: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let mine = tempfile::tempdir().unwrap();
    write(mine.path(), "mozaic.toml", &format!("[uses]\n{range}\n"));
    let path = write(mine.path(), "mine.wit", wit);
    (mine, path)
}

#[test]
fn a_pin_of_a_package_with_a_range_is_never_stale() {
    let installed = tempfile::tempdir().unwrap();
    for name in ["terminal", "web"] {
        write(
            installed.path(),
            &format!("{name}.wit"),
            &format!("package t:{name}@0.6.2; interface facts {{ record cleared {{ at: u64 }} }}"),
        );
    }
    let wit = "package t:mine@0.1.0; world uses { import t:terminal/facts@0.5.0; import t:web/facts@0.5.0; }";
    for range in [">=0.5, <0.7", ">=0.5, <0.6"] {
        let (_mine, path) = with_range(&format!("\"t:terminal\" = \"{range}\""), wit);
        assert_eq!(
            stale_pins(&path, &[installed.path()]).unwrap(),
            [StalePin {
                wanted: "t:web@0.5.0".into(),
                installed: "0.6.2".into(),
            }]
        );
    }
}

#[test]
fn a_range_is_met_by_any_installed_copy_and_otherwise_says_the_newest() {
    let installed = tempfile::tempdir().unwrap();
    for version in ["0.14.0", "0.16.0", "0.15.0"] {
        write(
            installed.path(),
            &format!("agent-{version}.wit"),
            &format!("package t:agent@{version};"),
        );
    }
    let found = |range: &str| {
        let wit = "package t:mine@0.1.0;";
        let (_mine, path) = with_range(&format!("\"t:agent\" = \"{range}\""), wit);
        unmet_ranges(&path, wit, &[installed.path()])
            .unwrap()
            .into_iter()
            .map(|unmet| (unmet.out.to_string(), unmet.optional))
            .collect::<Vec<_>>()
    };
    assert_eq!(found("0.14"), []);
    assert_eq!(
        found("0.13"),
        [(
            "it works with t:agent 0.13, and 0.16.0 is installed".to_owned(),
            false
        )]
    );
}
