mod common;

use common::generate_wit;
use mozaic_witgen::{Catalog, WitPackage};
use serde_json::{Value, json};

const AGENT: &str = "package t:agent@0.1.0;
    interface facts { record said { text: string } }
    interface settings {
      enum when-shell-moves { note, stay-put, new-session }
      record settings {
        when-shell-moves: when-shell-moves,
        keep-turns: u64,
        model: option<string>,
        folders: list<string>,
      }
    }";

fn converted(toml: Value) -> Result<Value, String> {
    let package = WitPackage::parse(&[AGENT]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    catalog
        .settings()
        .expect("the package declares settings")
        .read_toml(&toml)
        .map_err(|invalid| invalid.to_string())
}

fn written(key: &[&str], value: Value) -> Result<(Vec<String>, Value), String> {
    let package = WitPackage::parse(&[AGENT]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let key: Vec<String> = key.iter().map(|name| (*name).to_owned()).collect();
    catalog
        .settings()
        .expect("the package declares settings")
        .write_toml(&key, &value)
        .map_err(|invalid| invalid.to_string())
}

fn refusal(wit: &str) -> String {
    generate_wit(&[wit]).err().unwrap().to_string()
}

#[test]
fn settings_written_as_toml_become_the_wit_json_their_record_reads() {
    assert_eq!(
        converted(json!({
            "when-shell-moves": "stay-put",
            "keep-turns": 30,
            "folders": ["/repo"],
        })),
        Ok(json!({
            "whenShellMoves": "stayPut",
            "keepTurns": "30",
            "model": null,
            "folders": ["/repo"],
        }))
    );
}

#[test]
fn settings_describe_their_shape_for_a_settings_screen() {
    let package = WitPackage::parse(&[AGENT]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    assert_eq!(
        catalog.settings().unwrap().describe(),
        json!({"kind": "group", "fields": [
            {"key": "whenShellMoves", "name": "when-shell-moves", "shape": {"kind": "choice", "options": [
                {"value": "note", "name": "note"},
                {"value": "stayPut", "name": "stay-put"},
                {"value": "newSession", "name": "new-session"},
            ]}},
            {"key": "keepTurns", "name": "keep-turns", "shape": {"kind": "number", "whole": true, "wide": true, "min": 0}},
            {"key": "model", "name": "model", "shape": {"kind": "optional", "of": {"kind": "text"}}},
            {"key": "folders", "name": "folders", "shape": {"kind": "list", "of": {"kind": "text"}}},
        ]})
    );
}

#[test]
fn settings_carry_their_doc_comments_and_known_units() {
    let wit = "package t:shell@0.1.0;
        interface settings {
          type seconds = u32;
          type folder-path = string;
          /// How a group of settings reads.
          record look {
            /// Leave room between blocks.
            roomy: bool,
          }
          /// The shell's settings.
          record settings {
            /// Announce a command that ran longer than this.
            announce-after: seconds,
            home: option<folder-path>,
            look: look,
          }
        }";
    let package = WitPackage::parse(&[wit]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let described = catalog.settings().unwrap().describe();
    assert_eq!(described["doc"], "The shell's settings.");
    let fields = &described["fields"];
    assert_eq!(
        fields[0]["shape"],
        json!({"kind": "number", "whole": true, "wide": false, "min": 0, "max": 4_294_967_295_u32, "doc": "Announce a command that ran longer than this.", "unit": "seconds"})
    );
    assert_eq!(
        fields[1]["shape"],
        json!({"kind": "optional", "of": {"kind": "text"}, "unit": "folder-path"})
    );
    assert_eq!(fields[2]["shape"]["doc"], "How a group of settings reads.");
    assert_eq!(
        fields[2]["shape"]["fields"][0]["shape"]["doc"],
        "Leave room between blocks."
    );
}

#[test]
fn settings_say_what_they_hold_by_the_type_they_are_written_as() {
    let wit = "package t:look@0.1.0;
        interface settings {
          type minutes = u32;
          type days = u32;
          type count = u8;
          type font = string;
          type color = string;
          type shortcut = string;
          type name-value = string;
          type motto = string;
          record settings {
            idle: minutes,
            recent: days,
            kept: count,
            font: font,
            accent: option<color>,
            show: shortcut,
            servers: list<name-value>,
            motto: motto,
          }
        }";
    let package = WitPackage::parse(&[wit]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let described = catalog.settings().unwrap().describe();
    let unit = |index: usize| described["fields"][index]["shape"]["unit"].clone();
    assert_eq!(
        (0..8).map(unit).collect::<Vec<_>>(),
        [
            json!("minutes"),
            json!("days"),
            json!("count"),
            json!("font"),
            json!("color"),
            json!("shortcut"),
            json!("name-value"),
            Value::Null,
        ],
        "a type named for nothing Settings knows draws as its plain type"
    );
}

#[test]
fn a_whole_number_setting_says_the_least_and_most_its_type_holds() {
    let wit = "package t:sizes@0.1.0;
        interface settings {
          record settings { small: u8, wide: u16, tilt: s16, much: u32, many: u64, ratio: f64 }
        }";
    let package = WitPackage::parse(&[wit]).unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let described = catalog.settings().unwrap().describe();
    let bounds = |index: usize| {
        let shape = &described["fields"][index]["shape"];
        (shape["min"].clone(), shape["max"].clone())
    };
    assert_eq!(bounds(0), (json!(0), json!(255)));
    assert_eq!(bounds(1), (json!(0), json!(65_535)));
    assert_eq!(bounds(2), (json!(-32_768), json!(32_767)));
    assert_eq!(bounds(3), (json!(0), json!(4_294_967_295_u32)));
    assert_eq!(
        bounds(4),
        (json!(0), Value::Null),
        "a u64 is sent as text, so only its floor is said"
    );
    assert_eq!(bounds(5), (Value::Null, Value::Null));
}

#[test]
fn a_wrong_setting_is_named_the_way_you_wrote_it() {
    let base = json!({"when-shell-moves": "note", "keep-turns": 3, "folders": []});
    let with = |key: &str, value: Value| {
        let mut toml = base.clone();
        toml[key] = value;
        converted(toml).unwrap_err()
    };
    assert_eq!(
        with("when-shell-moves", json!("stayput")),
        ".when-shell-moves: unknown choice `stayput`, expected one of note, stay-put, new-session"
    );
    assert_eq!(
        with("keep-turns", json!("many")),
        ".keep-turns: expected a whole number, found a string"
    );
    assert_eq!(with("colour", json!("red")), ".: unknown setting `colour`");
    assert_eq!(
        converted(json!({"when-shell-moves": "note", "folders": []})).unwrap_err(),
        ".: `keep-turns` has no value"
    );
}

#[test]
fn a_setting_a_window_sends_is_written_the_way_toml_spells_it() {
    let at = |key: &str| vec![key.to_owned()];
    assert_eq!(
        written(&["whenShellMoves"], json!("stayPut")),
        Ok((at("when-shell-moves"), json!("stay-put")))
    );
    assert_eq!(
        written(&["keepTurns"], json!("30")),
        Ok((at("keep-turns"), json!(30)))
    );
    assert_eq!(
        written(&["keep-turns"], json!("30")),
        Ok((at("keep-turns"), json!(30))),
        "a key as settings.toml spells it names the same setting"
    );
    assert_eq!(
        written(&["model"], json!("opus")),
        Ok((at("model"), json!("opus")))
    );
    assert_eq!(
        written(&["model"], Value::Null),
        Ok((at("model"), Value::Null))
    );
    assert_eq!(
        written(&["folders"], json!(["/repo"])),
        Ok((at("folders"), json!(["/repo"])))
    );
    assert_eq!(
        written(&["keepTurns"], Value::Null),
        Ok((at("keep-turns"), Value::Null)),
        "no value takes a setting out, back to its default"
    );
}

#[test]
fn a_setting_written_back_reads_as_what_was_sent() {
    let sent =
        json!({"whenShellMoves": "newSession", "keepTurns": "7", "model": null, "folders": ["/a"]});
    let (key, toml) = written(&[], sent.clone()).unwrap();
    assert!(key.is_empty());
    assert_eq!(converted(toml), Ok(sent));
}

#[test]
fn a_wrong_setting_from_a_window_is_refused() {
    assert_eq!(
        written(&["colour"], json!("red")).unwrap_err(),
        ".: unknown setting `colour`"
    );
    assert_eq!(
        written(&["folders", "first"], json!("/a")).unwrap_err(),
        ".folders: unknown setting `first`"
    );
    assert_eq!(
        written(&["keepTurns"], json!(30)).unwrap_err(),
        ".keep-turns: invalid type: integer `30`, expected a string"
    );
}

#[test]
fn settings_are_generated_as_a_type_and_kept_out_of_the_logged_entries() {
    let generated = generate_wit(&[AGENT]).unwrap();
    assert!(
        generated.rust.contains("pub struct Settings {"),
        "{}",
        generated.rust
    );
    assert!(generated.typescript.contains("export const Settings ="));
}

#[test]
fn settings_must_be_one_record_that_toml_can_write() {
    assert_eq!(
        refusal(
            "package t:x@0.1.0; interface facts { record said { text: string } } interface settings { record options { a: bool } }"
        ),
        "`interface settings` needs a record named `settings`"
    );
    assert_eq!(
        refusal(
            "package t:x@0.1.0; interface facts { record said { text: string } } interface settings { record settings { a: bool } reset: func(); }"
        ),
        "`settings` declares types, so the function `reset` can't be declared there"
    );
    assert_eq!(
        refusal(
            "package t:x@0.1.0; interface facts { record said { text: string } } interface settings { variant size { small, px(u32) } record settings { size: size } }"
        ),
        "a setting can't hold a variant or result, which TOML has no plain way to write"
    );
}

#[test]
fn a_preset_names_only_some_settings_and_each_reads_as_the_window_names_it() {
    let package = WitPackage::parse(&["package t:term@0.1.0;
        interface facts { record said { text: string } }
        interface settings {
          enum density { detailed, raw }
          record chapters { show: bool, break-after: u64 }
          record settings { density: density, keep-open: u8, chapters: chapters }
        }"])
    .unwrap();
    let catalog = Catalog::new(&package.resolve, package.package).unwrap();
    let shape = catalog.settings().unwrap();
    let read = shape
        .read_toml_values(&json!({"density": "raw", "chapters": {"break-after": 60}}))
        .unwrap();
    assert_eq!(
        read,
        [
            (
                vec!["chapters".to_owned(), "breakAfter".to_owned()],
                json!("60")
            ),
            (vec!["density".to_owned()], json!("raw")),
        ]
    );
    let wrong = shape
        .read_toml_values(&json!({"chapters": {"show": "yes"}}))
        .unwrap_err()
        .to_string();
    assert!(wrong.contains("chapters.show"), "{wrong}");
    let unknown = shape
        .read_toml_values(&json!({"colour": "red"}))
        .unwrap_err()
        .to_string();
    assert!(unknown.contains("unknown setting `colour`"), "{unknown}");
}

#[test]
fn a_manifests_settings_become_the_defaults_its_code_reads() {
    let wit = WitPackage::parse(&[
        "package t:x@0.1.0; interface settings { enum notify { needs-you, off } record settings { bounce-dock: bool, notify: notify, after: u32 } }",
    ])
    .unwrap();
    let generated = mozaic_witgen::settings_defaults(
        &wit,
        "id = \"t.x\"\n\n[settings]\nbounce-dock = true\nnotify = \"needs-you\"\nafter = 30\n",
    )
    .unwrap();
    assert!(
        generated.contains(r#"pub const SETTINGS_DEFAULTS: &str = "{\"after\":30,\"bounceDock\":true,\"notify\":\"needsYou\"}";"#),
        "{generated}"
    );
    assert!(generated.contains("impl Settings {\n    pub fn defaults() -> Self {"));
    let wrong = mozaic_witgen::settings_defaults(&wit, "[settings]\nnotify = \"sometimes\"\n");
    assert!(
        wrong
            .unwrap_err()
            .to_string()
            .starts_with("mozaic.toml's [settings]")
    );
    let quiet =
        WitPackage::parse(&["package t:y@0.1.0; interface facts { record seen { at: u64 } }"])
            .unwrap();
    assert_eq!(mozaic_witgen::settings_defaults(&quiet, "").unwrap(), "");
}
