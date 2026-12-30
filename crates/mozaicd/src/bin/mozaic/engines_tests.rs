use super::*;

fn manifest(text: &str) -> toml::Table {
    text.parse().unwrap()
}

fn table(language: &str, file: &str) -> String {
    format!(
        "[[script-engine]]\nlanguage = \"{language}\"\nfile = \"{file}\"\ndescription = \"One call a line.\"\n"
    )
}

fn row(language: &str, file: &str) -> Row {
    Row {
        language: language.to_owned(),
        file: file.to_owned(),
        description: "One call a line.".to_owned(),
    }
}

#[test]
fn a_manifest_offers_each_language_once_and_none_replaces_javascript() {
    let text = [
        table("lines", "a.wasm"),
        table("javascript", "b.wasm"),
        table("js", "b.wasm"),
        table("Not A Name", "c.wasm"),
        table("lines", "d.wasm"),
        table("py-3", "e.wasm"),
    ]
    .join("\n");
    assert_eq!(
        rows(&manifest(&text)),
        [row("lines", "a.wasm"), row("py-3", "e.wasm")]
    );
    assert!(named("python") && !named("") && !named("3d") && !named(&"a".repeat(33)));
    assert!(reserved("javascript") && reserved("js") && !reserved("lines"));
}

#[test]
fn an_engine_is_read_only_from_inside_its_extensions_folder() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("extension");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("in.wasm"), "in").unwrap();
    std::fs::write(dir.path().join("out.wasm"), "out").unwrap();
    std::os::unix::fs::symlink(dir.path().join("out.wasm"), folder.join("link.wasm")).unwrap();
    assert_eq!(read(&folder, "in.wasm").unwrap(), b"in");
    for file in ["../out.wasm", "link.wasm", "/etc/hosts"] {
        let why = read(&folder, file).unwrap_err();
        assert!(
            why.contains("inside its extension's folder"),
            "{file}: {why}"
        );
    }
    let missing = read(&folder, "gone.wasm").unwrap_err();
    assert!(missing.starts_with("reading gone.wasm: "), "{missing}");
}

#[test]
fn a_definition_changes_with_the_file_and_with_what_the_manifest_says() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.wasm"), "one").unwrap();
    let text = table("lines", "a.wasm");
    let before = definitions(dir.path(), &manifest(&text));
    assert_eq!(before.keys().collect::<Vec<_>>(), ["script-engine lines"]);
    assert_eq!(
        before[&key("lines")],
        defined(&row("lines", "a.wasm"), Ok(b"one"))
    );
    std::fs::write(dir.path().join("a.wasm"), "two").unwrap();
    assert_ne!(definitions(dir.path(), &manifest(&text)), before);
    std::fs::write(dir.path().join("a.wasm"), "one").unwrap();
    let said = text.replace("One call a line.", "Something else.");
    assert_ne!(definitions(dir.path(), &manifest(&said)), before);
    std::fs::remove_file(dir.path().join("a.wasm")).unwrap();
    assert_ne!(definitions(dir.path(), &manifest(&text)), before);
}
