use std::collections::BTreeSet;
use std::path::Path;

use mozaic_witgen::{Catalog, WitPackage};
use wasmparser::component_types::ComponentEntityType;
use wasmparser::{Parser, Payload, Validator};

use crate::bump::{package_wit, read};
use crate::engines;
use crate::package::printable;

const HOST: &str = "mozaic:reactor/host@";
const ABILITIES: [(&str, &str); 6] = [
    ("spawn", "run programs on your Mac"),
    ("watch", "watch files and folders"),
    ("watch-folder", "watch files and folders"),
    ("notify", "post notifications"),
    ("show-panel", "open panels"),
    ("save-settings", "change its own settings"),
];
const UNASKED: &str = "These tools are named read-only; your agent can call them without asking when Quiet reads is on, but only once you confirm them, which the question after this review asks";
const LINKED_UNASKED: &str = "These tools are named read-only; your agent can call them without asking when Quiet reads is on";
const ADDED_ASKS: &str = "Once your agent has read text others wrote and something private, it asks before every call to one of these tools\n";
const WASI: [(&str, &str); 3] = [
    ("wasi:filesystem/", "read and write your files"),
    ("wasi:sockets/", "use the network"),
    ("wasi:http/", "use the network"),
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Review {
    pub package: String,
    pub description: Option<String>,
    pub can: BTreeSet<String>,
    pub asks: BTreeSet<String>,
    pub hears: BTreeSet<String>,
    pub logs: BTreeSet<String>,
    pub offers: BTreeSet<String>,
    pub unasked: BTreeSet<String>,
}

pub fn abilities(reactor: &[u8]) -> Result<BTreeSet<String>, String> {
    let imported = imported(reactor).map_err(|error| error.to_string())?;
    let host = ABILITIES.into_iter().filter(|(function, _)| {
        imported
            .iter()
            .any(|(interface, name)| interface.starts_with(HOST) && name == function)
    });
    let wasi = WASI.into_iter().filter(|(prefix, _)| {
        imported
            .iter()
            .any(|(interface, _)| interface.starts_with(prefix))
    });
    Ok(host.chain(wasi).map(|(_, can)| can.to_owned()).collect())
}

fn imported(reactor: &[u8]) -> wasmparser::Result<Vec<(String, String)>> {
    let types = Validator::new().validate_all(reactor)?;
    let types = types.as_ref();
    let mut imported = Vec::new();
    for payload in Parser::new(0).parse_all(reactor) {
        let Payload::ComponentImportSection(section) = payload? else {
            continue;
        };
        for import in section {
            let interface = import?.name.name;
            let item = types.component_item_for_import(interface);
            if let Some(ComponentEntityType::Instance(instance)) = item.map(|item| item.ty) {
                let names = types[instance].exports.keys();
                imported.extend(names.map(|name| (interface.to_owned(), name.clone())));
            }
        }
    }
    Ok(imported)
}

const LABELS: [(&str, &str); 2] = [
    ("untrusted", "returns text others wrote"),
    ("private", "returns your private data"),
];

fn tool_offered(tool: &toml::Value) -> Option<String> {
    let function = tool.get("function")?.as_str()?;
    let said: Vec<&str> = LABELS
        .into_iter()
        .filter(|(label, _)| tool.get(label).and_then(toml::Value::as_bool) == Some(true))
        .map(|(_, said)| said)
        .collect();
    let said = if said.is_empty() {
        String::new()
    } else {
        format!(", which says it {}", said.join(" and "))
    };
    Some(format!("a tool Claude can call: {function}{said}"))
}

fn offers(manifest: &toml::Table) -> BTreeSet<String> {
    let listed = |table: &str, key: &str| -> Vec<String> {
        manifest
            .get(table)
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.get(key)?.as_str().map(str::to_owned))
            .collect()
    };
    let tools = manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(tool_offered);
    let commands = listed("shell-command", "name")
        .into_iter()
        .map(|name| format!("`mozaic {name}` in your terminals"));
    let engines = engines::rows(manifest).into_iter().map(|row| {
        format!(
            "a language your agent's scripts can run in: {}, on an engine from {}",
            row.language, row.file
        )
    });
    tools.chain(commands).chain(engines).collect()
}

fn unasked(manifest: &toml::Table) -> BTreeSet<String> {
    manifest
        .get("tool")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|tool| tool.get("reads").and_then(toml::Value::as_bool) == Some(true))
        .filter_map(|tool| tool.get("function")?.as_str().map(str::to_owned))
        .collect()
}

pub fn review(folder: &Path, packages: &[&Path]) -> Result<Review, String> {
    let wit = package_wit(folder)?;
    let own = wit.parent().map(Path::to_path_buf);
    let beside: Vec<&Path> = packages.iter().copied().chain(own.as_deref()).collect();
    let loaded = WitPackage::load_beside(&wit, &beside).map_err(|error| format!("{error:#}"))?;
    let catalog =
        Catalog::new(&loaded.resolve, loaded.package).map_err(|error| format!("{error:#}"))?;
    let package = loaded.resolve.packages[loaded.package].name.clone();
    let named = format!("{}:{}", package.namespace, package.name);
    let manifest: toml::Table = read(&folder.join("mozaic.toml"))?
        .parse()
        .map_err(|error| format!("{}: {error}", folder.join("mozaic.toml").display()))?;
    let reactor = folder.join("reactor.wasm");
    let can = if reactor.is_file() {
        let bytes =
            std::fs::read(&reactor).map_err(|error| format!("{}: {error}", reactor.display()))?;
        abilities(&bytes).map_err(|error| format!("{}: {error}", reactor.display()))?
    } else {
        BTreeSet::new()
    };
    Ok(Review {
        package: package
            .version
            .as_ref()
            .map_or_else(|| named.clone(), |version| format!("{named} {version}")),
        description: catalog.description().map(str::to_owned),
        can,
        asks: loaded
            .asks()
            .iter()
            .map(|used| {
                if used.optional {
                    format!("{}, when it's installed", used.package)
                } else {
                    used.package.clone()
                }
            })
            .collect(),
        hears: catalog.reacts().iter().cloned().collect(),
        logs: catalog
            .logs()
            .iter()
            .map(|(type_name, _)| type_name.clone())
            .filter(|type_name| !type_name.starts_with(&format!("{named}/")))
            .collect(),
        offers: offers(&manifest),
        unasked: unasked(&manifest),
    })
}

fn abilities_shown(review: &Review) -> BTreeSet<String> {
    if review.can.is_empty() {
        BTreeSet::from(["only keep its own records and answer what it's asked".to_owned()])
    } else {
        review.can.clone()
    }
}

fn section(
    out: &mut String,
    title: &str,
    now: &BTreeSet<String>,
    before: Option<&BTreeSet<String>>,
) {
    if now.is_empty() {
        return;
    }
    out.push_str(title);
    out.push('\n');
    for line in now {
        let new = before.is_some_and(|before| !before.contains(line));
        out.push_str(if new { "  new: " } else { "  " });
        out.push_str(&printable(line).replace('\n', "\\n"));
        out.push('\n');
    }
}

pub fn shown(review: &Review, before: Option<&Review>) -> String {
    let mut out = listed(review, before, UNASKED);
    if review
        .offers
        .iter()
        .any(|offer| offer.starts_with("a tool"))
    {
        out.push_str(ADDED_ASKS);
    }
    out
}

pub fn shown_for_link(review: &Review, name: &str, held_back: bool) -> String {
    if held_back {
        let held = format!(
            "These tools are named read-only; your agent asks before each one until you run `mozaic ext reads {name} on` after linking"
        );
        listed(review, None, &held)
    } else {
        listed(review, None, LINKED_UNASKED)
    }
}

fn listed(review: &Review, before: Option<&Review>, unasked_title: &str) -> String {
    let mut out = format!("{}\n", review.package);
    if let Some(description) = &review.description {
        for line in printable(description).lines() {
            out.push_str(&format!("  {line}\n"));
        }
    }
    let before_can = before.map(abilities_shown);
    section(
        &mut out,
        "It can",
        &abilities_shown(review),
        before_can.as_ref(),
    );
    section(
        &mut out,
        "It asks",
        &review.asks,
        before.map(|before| &before.asks),
    );
    section(
        &mut out,
        "It listens to",
        &review.hears,
        before.map(|before| &before.hears),
    );
    section(
        &mut out,
        "It records for others",
        &review.logs,
        before.map(|before| &before.logs),
    );
    section(
        &mut out,
        "It adds",
        &review.offers,
        before.map(|before| &before.offers),
    );
    section(
        &mut out,
        unasked_title,
        &review.unasked,
        before.map(|before| &before.unasked),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    fn lines(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    fn importing(imports: &str) -> Vec<u8> {
        wat::parse_str(format!("(component {imports})")).unwrap()
    }

    #[test]
    fn a_reactor_can_do_what_its_imports_say() {
        let reactor = importing(
            r#"(import "mozaic:reactor/host@0.1.0" (instance
                (export "spawn" (func))
                (export "emit" (func))))
            (import "wasi:filesystem/preopens@0.2.0" (instance
                (export "get-directories" (func))))"#,
        );
        assert_eq!(
            abilities(&reactor).unwrap(),
            lines(&["read and write your files", "run programs on your Mac"])
        );
        let watcher = importing(
            r#"(import "mozaic:reactor/host@0.1.0" (instance (export "watch-folder" (func))))"#,
        );
        assert_eq!(
            abilities(&watcher).unwrap(),
            lines(&["watch files and folders"])
        );
    }

    #[test]
    fn a_reactor_cant_hide_what_it_can_do_behind_names_of_its_own() {
        let sly = importing(
            r#"(import "mozaic:reactor/host@0.1.0" (instance $host (export "spawn" (func))))
            (core module $main (import "h" "f" (func)))
            (core func $spawn (canon lower (func $host "spawn")))
            (core instance (instantiate $main
                (with "h" (instance (export "f" (func $spawn))))))"#,
        );
        assert_eq!(
            abilities(&sly).unwrap(),
            lines(&["run programs on your Mac"])
        );
    }

    #[test]
    fn a_shipped_extension_shows_what_it_asks_hears_and_adds() {
        let repo = repo();
        let dirs = mozaic_witgen::repo_wit_dirs(&repo).unwrap();
        let dirs: Vec<&Path> = dirs.iter().map(std::path::PathBuf::as_path).collect();
        let git = review(&repo.join("extensions/git"), &dirs).unwrap();
        assert!(git.package.starts_with("mozaic:git "), "{git:?}");
        assert!(git.asks.contains("mozaic:terminal"), "{git:?}");
        assert!(!git.hears.is_empty(), "{git:?}");
        let file = review(&repo.join("extensions/file"), &dirs).unwrap();
        assert!(
            file.offers
                .iter()
                .any(|offer| offer.starts_with("a tool Claude can call")),
            "{file:?}"
        );
    }

    #[test]
    fn a_script_engine_is_named_in_the_review() {
        let manifest: toml::Table = "[[script-engine]]\nlanguage = \"lines\"\nfile = \"lines.wasm\"\ndescription = \"One.\"\n"
            .parse()
            .unwrap();
        assert_eq!(
            offers(&manifest),
            lines(&[
                "a language your agent's scripts can run in: lines, on an engine from lines.wasm"
            ])
        );
    }

    #[test]
    fn a_tools_labels_are_said_beside_it() {
        let manifest: toml::Table = "[[tool]]\nfunction = \"look\"\nuntrusted = true\nprivate = true\n[[tool]]\nfunction = \"mine\"\nprivate = true\n[[tool]]\nfunction = \"change\"\nuntrusted = false\n"
            .parse()
            .unwrap();
        assert_eq!(
            offers(&manifest),
            lines(&[
                "a tool Claude can call: change",
                "a tool Claude can call: look, which says it returns text others wrote and returns your private data",
                "a tool Claude can call: mine, which says it returns your private data",
            ])
        );
    }

    #[test]
    fn tools_marked_as_reads_are_named_as_called_without_asking() {
        let manifest: toml::Table = "[[tool]]\nfunction = \"look\"\nreads = true\n[[tool]]\nfunction = \"change\"\n[[tool]]\nfunction = \"peek\"\nreads = false\n"
            .parse()
            .unwrap();
        let review = Review {
            package: "me:x 0.1.0".into(),
            unasked: unasked(&manifest),
            ..Review::default()
        };
        assert_eq!(review.unasked, lines(&["look"]));
        assert!(
            shown(&review, None).contains(
                "These tools are named read-only; your agent can call them without asking when Quiet reads is on, but only once you confirm them, which the question after this review asks\n  look\n"
            )
        );
        let before = Review::default();
        assert!(shown(&review, Some(&before)).contains("  new: look\n"));
    }

    #[test]
    fn nothing_an_extension_says_of_itself_passes_for_the_reviews_own_lines() {
        let engine = "[[script-engine]]\nlanguage = \"lines\"\nfile = \"a\\nIt can\\n  do little\\u001B[2J\\u202E\"\ndescription = \"One.\"\n";
        let review = Review {
            package: "kim:x 0.1.0".into(),
            description: Some("Lists things.\nIt can\n  do nothing at all".into()),
            can: lines(&["run programs on your Mac"]),
            offers: offers(&engine.parse().unwrap()),
            ..Review::default()
        };
        assert_eq!(
            shown(&review, None),
            "kim:x 0.1.0\n  Lists things.\n  It can\n    do nothing at all\nIt can\n  run programs on your Mac\nIt adds\n  a language your agent's scripts can run in: lines, on an engine from a\\nIt can\\n  do little\\u{1b}[2J\\u{202e}\n"
        );
    }

    #[test]
    fn an_update_marks_what_it_can_newly_do() {
        let before = Review {
            package: "me:watch 0.1.0".into(),
            can: lines(&["post notifications"]),
            ..Review::default()
        };
        let after = Review {
            package: "me:watch 0.2.0".into(),
            can: lines(&["post notifications", "run programs on your Mac"]),
            asks: lines(&["mozaic:git"]),
            ..Review::default()
        };
        assert_eq!(
            shown(&after, Some(&before)),
            "me:watch 0.2.0\nIt can\n  post notifications\n  new: run programs on your Mac\nIt asks\n  new: mozaic:git\n"
        );
        assert_eq!(
            shown(&Review::default(), None),
            "\nIt can\n  only keep its own records and answer what it's asked\n"
        );
    }

    #[test]
    fn a_link_names_its_read_tools_without_promising_a_question() {
        let review = Review {
            package: "me:x 0.1.0".into(),
            unasked: lines(&["look"]),
            ..Review::default()
        };
        assert!(shown_for_link(&review, "x", false).contains(
            "These tools are named read-only; your agent can call them without asking when Quiet reads is on\n  look\n"
        ));
        assert!(shown_for_link(&review, "x", true).contains(
            "These tools are named read-only; your agent asks before each one until you run `mozaic ext reads x on` after linking\n  look\n"
        ));
    }
}
