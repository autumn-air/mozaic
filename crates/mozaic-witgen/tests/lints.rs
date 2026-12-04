use std::path::Path;

use mozaic_witgen::WitPackage;
use mozaic_witgen::lints::{
    Repeated, StalePin, changed, repeated_records, stale_pins, undocumented,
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
