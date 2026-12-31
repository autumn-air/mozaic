use std::collections::BTreeSet;
use std::path::Path;

const DEVTOOLS_WIT: &str = include_str!("../../devtools/wit/devtools.wit");
const MANIFEST: &str = include_str!("../mozaic.toml");
const NAMED: &str = "mozaic:devtools/";

fn declared() -> BTreeSet<&'static str> {
    DEVTOOLS_WIT
        .lines()
        .skip_while(|line| *line != "interface requests {")
        .take_while(|line| *line != "}")
        .filter_map(|line| line.trim().split_once(": func"))
        .map(|(name, _)| name)
        .collect()
}

fn named_in(text: &str) -> impl Iterator<Item = String> {
    text.split(NAMED).skip(1).map(|after| {
        after
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
            .collect()
    })
}

fn sources(folder: &Path) -> Vec<String> {
    std::fs::read_dir(folder)
        .expect("catalog's source folder reads")
        .map(|entry| entry.expect("catalog's source folder lists").path())
        .flat_map(|path| {
            if path.is_dir() {
                sources(&path)
            } else {
                vec![std::fs::read_to_string(path).expect("catalog's source reads")]
            }
        })
        .collect()
}

#[test]
fn every_devtools_request_catalog_names_is_one_devtools_has() {
    let mut texts = sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    texts.push(MANIFEST.to_owned());
    let named: BTreeSet<String> = texts.iter().flat_map(|text| named_in(text)).collect();
    assert!(named.contains("customize"), "no request names were found");
    let declared = declared();
    let missing: Vec<&String> = named
        .iter()
        .filter(|name| !declared.contains(name.as_str()))
        .collect();
    assert!(missing.is_empty(), "devtools has no request {missing:?}");
}
