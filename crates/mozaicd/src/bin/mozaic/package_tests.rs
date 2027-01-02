use std::path::PathBuf;

use tar::{Builder, EntryType, Header};
use tempfile::TempDir;

use super::*;

const REPO: &str = "https://github.com/kim/github-prs";
const COMMIT: &str = "1a2b3c4d5e6f1a2b3c4d5e6f1a2b3c4d5e6f1a2b";
const MANIFEST: &str = "[uses]\nmozaic = \">=0.1\"\n\"mozaic:agent\" = \">=0.13\"\n\n[[script-engine]]\nlanguage = \"lines\"\nfile = \"engines/lines.wasm\"\ndescription = \"One call a line.\"\n";
const WIT: &str = "package kim:github-prs@0.3.0;\n\nworld uses {\n  import mozaic:git/queries@0.5.0;\n}\n\nworld optional {\n  import mozaic:agent/requests@0.13.0;\n}\n";

fn good() -> Held {
    [
        ("mozaic.toml", MANIFEST),
        ("wit/github-prs.wit", WIT),
        (
            "wit/history/github-prs@0.2.0.wit",
            "package kim:github-prs@0.2.0;\n",
        ),
        ("folds.wasm", "folds"),
        ("reactor.wasm", "reactor"),
        ("engines/lines.wasm", "engine"),
        ("ABOUT.md", "It lists pull requests."),
        ("LICENSE", "MIT"),
        ("screenshots/list.png", "picture"),
    ]
    .into_iter()
    .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
    .collect()
}

fn with(path: &str, text: &str) -> Held {
    let mut held = good();
    held.insert(path.to_owned(), text.as_bytes().to_vec());
    held
}

fn without(path: &str) -> Held {
    let mut held = good();
    held.remove(path).unwrap();
    held
}

struct Made {
    dir: TempDir,
    asked: Asked,
    release: Release,
    archive: Vec<u8>,
}

fn at(repo: &str, tag: &str) -> Asked {
    Asked::Release {
        repo: repo.to_owned(),
        tag: tag.to_owned(),
    }
}

fn made(held: &Held) -> Made {
    let archive = archived(held).unwrap();
    let release = Release::of(held, REPO, COMMIT, &archive)
        .unwrap_or_else(|_| Release::of(&good(), REPO, COMMIT, &archive).unwrap());
    Made {
        dir: tempfile::tempdir().unwrap(),
        asked: at(REPO, "v0.3.0"),
        release: Release {
            files: listed(held),
            ..release
        },
        archive,
    }
}

impl Made {
    fn archived_as(mut self, archive: Vec<u8>) -> Self {
        self.release.archive = digested(&archive);
        self.archive = archive;
        self
    }

    fn builtins(&self) -> PathBuf {
        self.dir.path().join("builtins")
    }

    fn opened(&self) -> PathBuf {
        self.dir.path().join("files")
    }

    fn checked_with(&self, description: &[u8]) -> Result<Release, String> {
        drop(std::fs::remove_dir_all(self.opened()));
        let files = Files {
            description: description.to_vec(),
            archive: self.archive.clone(),
        };
        examined(&self.builtins(), &self.asked, &files, &self.opened())
    }

    fn checked(&self) -> Result<Release, String> {
        self.checked_with(&self.release.written().unwrap())
    }

    fn refused(&self) -> String {
        reason(self.checked())
    }

    fn refused_with(&self, change: impl FnOnce(&mut serde_json::Value)) -> String {
        let mut description = serde_json::from_slice(&self.release.written().unwrap()).unwrap();
        change(&mut description);
        reason(self.checked_with(description.to_string().as_bytes()))
    }
}

fn reason(checked: Result<Release, String>) -> String {
    let said = checked.expect_err("the release passed");
    said.split_once(" can't be installed: ")
        .unwrap_or_else(|| panic!("{said}"))
        .1
        .to_owned()
}

fn entry(kind: EntryType, name: &[u8], size: u64) -> Header {
    let mut header = Header::new_ustar();
    header.set_entry_type(kind);
    header.set_mode(0o644);
    header.set_size(size);
    header.as_old_mut().name[..name.len()].copy_from_slice(name);
    header.set_cksum();
    header
}

fn packed(entries: &[(Header, &[u8])]) -> Vec<u8> {
    let mut tar = Builder::new(zipped());
    for (header, bytes) in entries {
        tar.append(header, *bytes).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

fn holding(name: &[u8]) -> String {
    made(&good())
        .archived_as(packed(&[(entry(EntryType::Regular, name, 1), b"x")]))
        .refused()
}

#[test]
fn a_good_release_is_unpacked_and_says_what_it_is() {
    let made = made(&good());
    let release = made.checked().unwrap();
    assert_eq!(release, made.release);
    assert_eq!(release.package, "kim:github-prs");
    assert_eq!(release.version, "0.3.0");
    assert_eq!(release.uses["mozaic:agent"], ">=0.13");
    assert_eq!(release.optional, ["mozaic:agent"]);
    for (path, bytes) in good() {
        assert_eq!(std::fs::read(made.opened().join(path)).unwrap(), bytes);
    }
}

#[test]
fn an_optional_package_without_a_range_isnt_listed() {
    let manifest = MANIFEST.replace("\"mozaic:agent\" = \">=0.13\"\n", "");
    let release = made(&with("mozaic.toml", &manifest)).checked().unwrap();
    assert!(release.optional.is_empty());
}

#[test]
fn every_form_of_a_github_address_becomes_one() {
    for form in [
        "https://github.com/kim/github-prs",
        "https://github.com/kim/github-prs/",
        "https://github.com/kim/github-prs.git",
        "git@github.com:kim/github-prs.git",
        "ssh://git@github.com/kim/github-prs",
        "ssh://git@github.com/kim/github-prs.git",
    ] {
        assert_eq!(address(form).as_deref(), Some(REPO), "{form}");
    }
    for other in [
        "http://github.com/kim/github-prs",
        "https://gitlab.com/kim/github-prs",
        "https://github.com.evil.example/kim/github-prs",
        "https://kim:secret@github.com/kim/github-prs",
        "https://github.com/kim",
        "https://github.com/kim/",
        "https://github.com/kim/github-prs/tree/main",
        "https://github.com/../github-prs",
        "https://github.com/kim/..",
        "https://github.com/kim/.git",
        "https://github.com/kim/a b",
        "https://github.com/kim/a?b",
        "/Users/kim/github-prs",
        "",
    ] {
        assert_eq!(address(other), None, "{other}");
    }
}

#[test]
fn rule_1_the_address_and_the_tag_are_plain() {
    let mut elsewhere = made(&good());
    elsewhere.asked = at("https://gitlab.com/kim/github-prs", "v0.3.0");
    assert_eq!(
        elsewhere.refused(),
        "its address isn't a GitHub repository's, such as https://github.com/kim/github-prs"
    );
    for tag in ["", "v1/../../x", "v1?x", "v1 2", "v1%2e"] {
        let mut made = made(&good());
        made.asked = at(REPO, tag);
        assert_eq!(
            made.refused(),
            "a release's tag holds only letters, digits, and ._+/-, without ..",
            "{tag}"
        );
    }
}

#[test]
fn rule_2_both_files_have_a_limit() {
    let mut made = made(&good());
    let long = vec![b' '; (256 << 10) + 1];
    assert_eq!(
        reason(made.checked_with(&long)),
        "its mozaic-extension.json is over 256 KB"
    );
    made.archive = vec![0; (100 << 20) + 1];
    assert_eq!(made.refused(), "its mozaic-extension.tar.gz is over 100 MB");
}

#[test]
fn rule_3_the_description_matches_its_schema() {
    let made = made(&good());
    for (field, value) in [
        ("package", "Kim:x"),
        ("package", "kim:x/y"),
        ("package", "kim"),
        ("version", "newest"),
        ("version", "0.3.0\n"),
        ("repo", "https://gitlab.com/kim/x"),
        ("repo", "https://github.com/kim/x.git"),
        ("commit", "1a2b3c"),
        ("commit", "1A2B3C4D5E6F1A2B3C4D5E6F1A2B3C4D5E6F1A2B"),
    ] {
        let said = made.refused_with(|json| json[field] = value.into());
        assert_eq!(
            said,
            format!("its mozaic-extension.json has a {field} that can't be one")
        );
    }
    let said = made.refused_with(|json| json["archive"]["sha256"] = "abc".into());
    assert_eq!(
        said,
        "its mozaic-extension.json has a sha256 that can't be one"
    );
    for field in [
        "format", "package", "version", "repo", "commit", "uses", "optional", "archive", "files",
    ] {
        let said = made.refused_with(|json| {
            json.as_object_mut().unwrap().remove(field);
        });
        assert!(said.starts_with("its mozaic-extension.json can't be read: "));
        assert!(said.contains(field), "{said}");
    }
    let said = made.refused_with(|json| {
        let file = json["files"][0].clone();
        json["files"] = vec![file; 513].into();
    });
    assert_eq!(said, "its mozaic-extension.json lists over 512 files");
}

#[test]
fn rule_3_a_newer_format_says_to_update_mozaic_whatever_else_it_holds() {
    let made = made(&good());
    assert_eq!(
        reason(made.checked_with(br#"{"format": 2, "parts": []}"#)),
        "this release was made for a newer Mozaic; update Mozaic first"
    );
    assert_eq!(
        made.refused_with(|json| json["format"] = 0.into()),
        "its mozaic-extension.json has a format that can't be one"
    );
}

#[test]
fn rule_3_the_release_names_the_repository_asked_for() {
    let made = made(&good());
    let moved = made.refused_with(|json| json["repo"] = "https://github.com/new/home".into());
    assert_eq!(
        moved,
        "its release names https://github.com/new/home; add it from there"
    );
    let mut described: serde_json::Value =
        serde_json::from_slice(&made.release.written().unwrap()).unwrap();
    described["repo"] = "https://github.com/Kim/GitHub-PRs".into();
    described["later"] = true.into();
    assert!(made.checked_with(described.to_string().as_bytes()).is_ok());
}

#[test]
fn rule_4_the_archive_is_the_one_described() {
    let said = "its mozaic-extension.tar.gz isn't the one its mozaic-extension.json describes";
    let made = made(&good());
    assert_eq!(
        made.refused_with(|json| json["archive"]["size"] = 1.into()),
        said
    );
    assert_eq!(
        made.refused_with(|json| json["archive"]["sha256"] = "0".repeat(64).into()),
        said
    );
}

#[test]
fn rule_5_only_plain_files_pass() {
    for kind in [
        EntryType::Symlink,
        EntryType::Link,
        EntryType::Directory,
        EntryType::Char,
        EntryType::Fifo,
        EntryType::GNULongName,
        EntryType::GNUSparse,
        EntryType::XHeader,
        EntryType::XGlobalHeader,
    ] {
        let mut header = entry(kind, b"ABOUT.md", 0);
        if matches!(kind, EntryType::Symlink | EntryType::Link) {
            header.set_link_name("/etc/passwd").unwrap();
            header.set_cksum();
        }
        let made = made(&good()).archived_as(packed(&[(header, b"")]));
        assert_eq!(
            made.refused(),
            "it holds ABOUT.md, which isn't a plain file",
            "{kind:?}"
        );
    }
}

#[test]
fn rule_5_an_archive_that_isnt_one_is_refused() {
    let broken = made(&good()).archived_as(b"not an archive".to_vec());
    assert!(
        broken
            .refused()
            .starts_with("its mozaic-extension.tar.gz can't be read: ")
    );
    let mut short = made(&good());
    let half = short.archive[..short.archive.len() / 2].to_vec();
    short = short.archived_as(half);
    short.refused();
}

#[test]
fn rule_6_only_the_files_an_extension_has_pass() {
    for path in [
        "lib/x.dylib",
        "folds.cwasm",
        "reactor.cwasm",
        "Cargo.toml",
        "wit/deps/x.wit",
        "wit/x.txt",
        "wit/history/x.txt",
        "screenshots/x.mp4",
        "screenshots/deep/x.png",
        "other.wasm",
        "MOZAIC.TOML",
    ] {
        let mut held = with(path, "x");
        if path == "MOZAIC.TOML" {
            held.remove("mozaic.toml");
        }
        assert_eq!(
            made(&held).refused(),
            format!("it holds {path}, which isn't a file an extension may have")
        );
    }
}

#[test]
fn rule_6_no_name_reaches_outside_the_folder_or_hides() {
    for name in [
        &b"../escaped.wasm"[..],
        b"../../Library/LaunchAgents/x.wasm",
        b"/tmp/escaped.wasm",
        b"wit/../../escaped.wit",
        b"./mozaic.toml",
        b"wit//x.wit",
        b"ABOUT.md/",
        b".git/config",
        b"wit/.x.wit",
        b"screenshots/a b.png",
        b"screenshots/a\\b.png",
        b"screenshots/a\x1b[2J.png",
        "screenshots/\u{e9}.png".as_bytes(),
        b"screenshots/\xff.png",
    ] {
        let said = holding(name);
        assert!(
            said.ends_with(
                "; a name there uses only letters, digits, and ._@+- and doesn't start with a dot"
            ),
            "{said}"
        );
        assert!(!said.contains('\u{1b}'), "{said:?}");
    }
    let made = made(&good());
    let long = made.archived_as(packed(&[(
        {
            let mut header = entry(EntryType::Regular, b"escaped.wasm", 1);
            let ustar = header.as_ustar_mut().unwrap();
            ustar.prefix[..5].copy_from_slice(b"../..");
            header.set_cksum();
            header
        },
        b"x",
    )]));
    assert!(long.refused().starts_with("it holds ../../escaped.wasm"));
    assert!(!long.dir.path().join("escaped.wasm").exists());
    assert!(!long.opened().exists());
}

#[test]
fn rule_6_a_name_comes_once_whatever_its_case() {
    let twice = |names: [&[u8]; 2]| {
        made(&good())
            .archived_as(packed(
                &names.map(|name| (entry(EntryType::Regular, name, 1), &b"x"[..])),
            ))
            .refused()
    };
    assert_eq!(
        twice([b"screenshots/a.png", b"screenshots/a.png"]),
        "it holds screenshots/a.png twice"
    );
    assert_eq!(
        twice([b"screenshots/a.png", b"screenshots/A.png"]),
        "it holds screenshots/A.png twice"
    );
}

#[test]
fn rule_6_it_has_a_manifest_and_one_wit_file() {
    assert_eq!(
        made(&without("mozaic.toml")).refused(),
        "it has no mozaic.toml"
    );
    let said = "it needs exactly one file in wit/ beside its history";
    assert_eq!(made(&without("wit/github-prs.wit")).refused(), said);
    assert_eq!(made(&with("wit/second.wit", WIT)).refused(), said);
}

#[test]
fn rule_6_each_file_has_a_limit() {
    for (path, most) in [("ABOUT.md", 1), ("screenshots/list.png", 10)] {
        let long = " ".repeat((most << 20) + 1);
        assert_eq!(
            made(&with(path, &long)).refused(),
            format!("its {path} is over {most} MB")
        );
    }
    let claims = entry(EntryType::Regular, b"folds.wasm", 64 << 20);
    let short = made(&good()).archived_as(packed(&[(claims, b"x")]));
    short.refused();
}

#[test]
fn rule_7_it_unpacks_to_a_limit() {
    let made = made(&good());
    let most = |files, bytes| {
        let into = tempfile::tempdir().unwrap();
        unpacked(&made.archive, into.path(), Most { files, bytes }).map(|held| held.len())
    };
    let bytes: u64 = good().values().map(|bytes| bytes.len() as u64).sum();
    assert_eq!(most(9, bytes), Ok(9));
    assert_eq!(most(8, bytes), Err("it holds over 8 files".to_owned()));
    assert_eq!(
        most(9, bytes - 1),
        Err("it unpacks to over 0 MB".to_owned())
    );
    assert_eq!((MOST.files, MOST.bytes), (512, 256 << 20));
}

#[test]
fn rule_8_its_files_are_the_ones_listed() {
    let said = |path: &str| format!("its {path} isn't the one its mozaic-extension.json lists");
    let made = made(&good());
    let index = made
        .release
        .files
        .iter()
        .position(|file| file.path == "folds.wasm")
        .unwrap();
    assert_eq!(
        made.refused_with(|json| json["files"][index]["sha256"] = "0".repeat(64).into()),
        said("folds.wasm")
    );
    assert_eq!(
        made.refused_with(|json| json["files"][index]["size"] = 1.into()),
        said("folds.wasm")
    );
    assert_eq!(
        made.refused_with(|json| {
            json["files"].as_array_mut().unwrap().remove(index);
        }),
        said("folds.wasm")
    );
    assert_eq!(
        made.refused_with(|json| {
            let mut file = json["files"][index].clone();
            file["path"] = "ABOUT.txt".into();
            json["files"].as_array_mut().unwrap().push(file);
        }),
        said("ABOUT.txt")
    );
    assert_eq!(
        made.refused_with(|json| {
            let file = json["files"][index].clone();
            json["files"].as_array_mut().unwrap().push(file);
        }),
        said("folds.wasm")
    );
}

#[test]
fn rule_9_its_description_agrees_with_its_files() {
    let made = made(&good());
    for (field, value) in [("package", "kim:other"), ("version", "0.3.1")] {
        assert_eq!(
            made.refused_with(|json| json[field] = value.into()),
            format!("its mozaic-extension.json and its WIT don't name the same {field}")
        );
    }
    assert_eq!(
        made.refused_with(|json| json["uses"]["mozaic:agent"] = "*".into()),
        "its mozaic-extension.json and its mozaic.toml don't have the same [uses]"
    );
    assert_eq!(
        made.refused_with(|json| json["optional"] = serde_json::json!([])),
        "its mozaic-extension.json and its WIT don't have the same optional packages"
    );
}

#[test]
fn rule_10_it_isnt_one_mozaic_ships_or_named_as_mozaics_own() {
    let shipped = made(&good());
    let wit = shipped.builtins().join("prs/wit");
    std::fs::create_dir_all(wit.join("history")).unwrap();
    std::fs::write(wit.join("history/prs.wit"), WIT).unwrap();
    assert!(shipped.checked().is_ok());
    std::fs::write(wit.join("prs.wit"), "package kim:github-prs@0.9.0;\n").unwrap();
    assert_eq!(shipped.refused(), "Mozaic ships kim:github-prs");

    let own = WIT.replace("package kim:", "package mozaic:");
    assert_eq!(
        made(&with("wit/github-prs.wit", &own)).refused(),
        "only what Mozaic ships is named mozaic:"
    );
}

#[test]
fn a_refusal_names_the_release_and_never_a_control_character() {
    let mut made = made(&good());
    made.asked = at("git@github.com:kim/github-prs.git", "v0.3.0");
    made.archive.push(0);
    assert_eq!(
        made.checked().err().unwrap(),
        "https://github.com/kim/github-prs's release v0.3.0 can't be installed: its mozaic-extension.tar.gz isn't the one its mozaic-extension.json describes"
    );
    made.asked = at(REPO, "v1\u{1b}[2J");
    assert!(!made.checked().err().unwrap().contains('\u{1b}'));
}

#[test]
fn an_archive_says_nothing_of_who_made_it_or_when() {
    let archive = archived(&good()).unwrap();
    assert_eq!(archive, archived(&good()).unwrap());
    assert_eq!(archive[3..8], [0, 0, 0, 0, 0]);
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive.as_slice()));
    let mut names = Vec::new();
    for entry in tar.entries().unwrap().raw(true) {
        let entry = entry.unwrap();
        let header = entry.header();
        assert_eq!(header.mode().unwrap(), 0o644);
        assert_eq!(header.mtime().unwrap(), 0);
        assert_eq!((header.uid().unwrap(), header.gid().unwrap()), (0, 0));
        assert_eq!(header.username().unwrap(), Some(""));
        assert_eq!(header.groupname().unwrap(), Some(""));
        names.push(String::from_utf8(entry.path_bytes().into_owned()).unwrap());
    }
    assert!(names.is_sorted(), "{names:?}");
    assert_eq!(names.len(), good().len());
}

#[test]
fn a_release_in_a_folder_may_name_any_repository() {
    let mut made = made(&good());
    made.asked = Asked::Folder(PathBuf::from("/tmp/packed"));
    assert!(made.checked().is_ok());
    made.archive.push(0);
    assert_eq!(
        made.checked().unwrap_err(),
        "the release in /tmp/packed can't be installed: its mozaic-extension.tar.gz isn't the one its mozaic-extension.json describes"
    );
}

#[test]
fn rule_11_it_would_load_in_this_mozaic() {
    let held = |manifest: &str| -> Held {
        let wit = "package kim:github-prs@0.3.0;\n";
        [("mozaic.toml", manifest), ("wit/github-prs.wit", wit)]
            .into_iter()
            .map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec()))
            .collect()
    };
    let verified = |manifest: &str| {
        let made = made(&held(manifest));
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let paths = Paths {
            builtins: made.builtins(),
            ..Paths::under(made.dir.path(), &repo)
        };
        std::fs::create_dir_all(&paths.builtins).unwrap();
        let files = Files {
            description: made.release.written().unwrap(),
            archive: made.archive.clone(),
        };
        let compiled = made.dir.path().join("compiled");
        verify(&paths, &made.asked, &files, &made.opened(), &compiled)
    };
    assert!(verified("").is_ok());
    assert!(reason(verified("brand-new = true\n")).contains("unknown field `brand-new`"));
}

#[test]
fn files_that_changed_after_they_were_checked_dont_pass() {
    let made = made(&good());
    let files: Vec<installed::File> = made
        .checked()
        .unwrap()
        .files
        .iter()
        .map(Into::into)
        .collect();
    let (folder, about) = (made.opened(), made.opened().join("ABOUT.md"));
    let holds = || still_holds(&folder, &files);
    assert_eq!(holds(), Ok(()));
    std::fs::write(&about, "Something else entirely").unwrap();
    assert!(
        holds()
            .unwrap_err()
            .contains("changed after they were checked")
    );
    std::fs::remove_file(&about).unwrap();
    assert!(holds().is_err());
    std::os::unix::fs::symlink("/etc/hosts", &about).unwrap();
    assert!(holds().unwrap_err().ends_with("isn't a plain file"));
    std::fs::remove_file(&about).unwrap();
    std::fs::write(&about, "It lists pull requests.").unwrap();
    std::fs::write(folder.join("wit/.DS_Store"), "x").unwrap();
    assert_eq!(holds(), Ok(()));
    std::fs::write(folder.join("screenshots/extra.png"), "x").unwrap();
    assert!(holds().is_err());
}

#[test]
fn what_cant_be_seen_is_written_out() {
    assert_eq!(
        printable("It's \"caf\u{e9}\" \\ \u{1b}[2J\u{202e}\u{200b}\r\nok"),
        "It's \"caf\u{e9}\" \\ \\u{1b}[2J\\u{202e}\\u{200b}\\r\nok"
    );
}
