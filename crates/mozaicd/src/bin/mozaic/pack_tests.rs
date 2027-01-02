use std::process::Command;

use tempfile::TempDir;

use super::*;

const WIT: &str = "package kim:queue@0.3.0;\n";
const FOLD: &str = include_str!("../../../../../fixtures/components/fold.wat");
const REACTOR: &str = include_str!("../../../../../fixtures/components/reactor.wat");
const ENGINE: &str = "[[script-engine]]\nlanguage = \"lines\"\nfile = \"./engines/lines.wasm\"\ndescription = \"One call a line.\"\n";

struct Home {
    dir: TempDir,
    paths: Paths,
}

impl Home {
    fn source(&self) -> PathBuf {
        self.paths.home.join("queue")
    }

    fn built(&self) -> PathBuf {
        self.dir.path().join("built")
    }

    fn write(&self, path: &str, text: &str) {
        written(&self.source().join(path), text);
    }

    fn here(&self) -> Folders {
        Folders::new(vec![(self.paths.home.clone(), "/home")])
    }

    fn packed(&self, into: Option<&Path>) -> Result<Packed, String> {
        let source = Source::of(&self.source())?;
        packed(&self.paths, &source, &self.built(), &self.here(), into)
    }
}

fn written(path: &Path, text: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn component(text: &str) -> Vec<u8> {
    wat::parse_str(text).unwrap()
}

fn git(folder: &Path, args: &[&str]) {
    let mut git = Command::new("git");
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            git.env_remove(name);
        }
    }
    let done = git
        .current_dir(folder)
        .args([
            "-c",
            "user.name=Tester",
            "-c",
            "user.email=tester@localhost",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

fn committed(folder: &Path) {
    git(folder, &["add", "--all"]);
    git(folder, &["commit", "--quiet", "--message", "A look"]);
}

fn home() -> Home {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        builtins: dir.path().join("builtins"),
        home: dir.path().canonicalize().unwrap().join("home"),
        ..Paths::under(
            dir.path(),
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        )
    };
    std::fs::create_dir_all(&paths.builtins).unwrap();
    let home = Home { dir, paths };
    home.write("mozaic.toml", ENGINE);
    home.write("wit/queue.wit", WIT);
    home.write("src/lib.rs", "");
    home.write("engines/lines.wasm", "engine");
    home.write("ABOUT.md", "A queue.");
    home.write("LICENSE", "MIT");
    home.write("screenshots/list.png", "picture");
    home.write(
        ".gitignore",
        "/folds.wasm\n/reactor.wasm\n.DS_Store\nprivate*\n",
    );
    let source = home.source();
    git(&source, &["init", "--quiet"]);
    git(
        &source,
        &["remote", "add", "origin", "git@github.com:kim/queue.git"],
    );
    committed(&source);
    written(&home.built().join("mozaic.toml"), ENGINE);
    written(&home.built().join("wit/queue.wit"), WIT);
    written(&home.built().join("folds.wasm"), component(FOLD));
    written(&home.built().join("reactor.wasm"), component(REACTOR));
    home
}

fn paths_in(release: &Release) -> Vec<&str> {
    release
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect()
}

#[test]
fn a_built_folder_becomes_two_files_named_for_the_package() {
    let home = home();
    home.write("folds.wasm", "quick folds");
    let packed = home.packed(None).unwrap();
    assert_eq!(
        packed.folder,
        home.paths.cache.join("packed/kim-queue-0.3.0")
    );
    assert_eq!(
        paths_in(&packed.release),
        [
            "ABOUT.md",
            "LICENSE",
            "engines/lines.wasm",
            "folds.wasm",
            "mozaic.toml",
            "reactor.wasm",
            "screenshots/list.png",
            "wit/queue.wit",
        ]
    );
    assert_eq!(packed.release.repo, "https://github.com/kim/queue");
    let folds = packed
        .release
        .files
        .iter()
        .find(|file| file.path == "folds.wasm")
        .unwrap();
    assert_eq!(folds.digested.size, component(FOLD).len() as u64);
    let held: Vec<_> = std::fs::read_dir(&packed.folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(held.len(), 2, "{held:?}");
    let read: Release =
        serde_json::from_slice(&std::fs::read(packed.folder.join(package::DESCRIPTION)).unwrap())
            .unwrap();
    assert_eq!(read, packed.release);
}

#[test]
fn the_same_commit_packs_to_the_same_bytes_with_its_history() {
    let home = home();
    home.write("wit/history/queue@0.2.0.wit", "package kim:queue@0.2.0;\n");
    committed(&home.source());
    let bytes = |name: &str| {
        let into = home.dir.path().join(name);
        let packed = home.packed(Some(&into)).unwrap();
        assert!(paths_in(&packed.release).contains(&"wit/history/queue@0.2.0.wit"));
        [package::ARCHIVE, package::DESCRIPTION].map(|file| std::fs::read(into.join(file)).unwrap())
    };
    assert_eq!(bytes("once"), bytes("twice"));
}

#[test]
fn what_git_leaves_out_or_a_release_cant_hold_isnt_packed() {
    let home = home();
    home.write("screenshots/clip.mp4", "clip");
    committed(&home.source());
    home.write("screenshots/.DS_Store", "where the folder was");
    home.write("screenshots/private.png", "mine");
    home.write("wit/history/private@0.1.0.wit", "mine");
    written(&home.built().join("screenshots/private.png"), "mine");
    let packed = home.packed(None).unwrap();
    assert_eq!(packed.left_out, ["screenshots/clip.mp4"]);
    assert!(
        paths_in(&packed.release)
            .iter()
            .all(|path| !path.contains("private") && !path.contains("clip")),
        "{:?}",
        packed.release
    );
}

#[test]
fn a_link_isnt_followed_out_of_the_folder() {
    let home = home();
    let secret = home.paths.home.join("secret.md");
    written(&secret, "secret");
    std::fs::remove_file(home.source().join("ABOUT.md")).unwrap();
    std::os::unix::fs::symlink(&secret, home.source().join("ABOUT.md")).unwrap();
    committed(&home.source());
    assert_eq!(
        home.packed(None).err().unwrap(),
        "ABOUT.md is a link, and a release holds only plain files; commit a copy of what it links to"
    );
}

#[test]
fn a_wasm_file_that_names_your_home_stops_it_and_nothing_is_written() {
    let home = home();
    let given = home.dir.path().join("home");
    for named in [home.paths.home.clone(), given] {
        written(
            &home.built().join("reactor.wasm"),
            format!("\0asm{}/.cargo/registry/x.rs", named.display()),
        );
        let folders = Folders::new(vec![(named.clone(), "/home")]);
        let source = Source::of(&home.source()).unwrap();
        let said = packed(&home.paths, &source, &home.built(), &folders, None)
            .err()
            .unwrap();
        assert!(
            said.starts_with(&format!(
                "reactor.wasm names {}, a folder on this Mac",
                named.display()
            )),
            "{said}"
        );
    }
    written(&home.built().join("reactor.wasm"), component(REACTOR));
    home.write(
        "engines/lines.wasm",
        &format!("engine{}", home.paths.home.display()),
    );
    committed(&home.source());
    assert!(
        home.packed(None)
            .err()
            .unwrap()
            .starts_with("engines/lines.wasm names ")
    );
    assert!(!home.paths.cache.join("packed").exists());
}

#[test]
fn a_release_that_couldnt_be_added_isnt_written() {
    let home = home();
    home.write("screenshots/My list.png", "picture");
    committed(&home.source());
    let said = home.packed(None).err().unwrap();
    assert!(
        said.starts_with("https://github.com/kim/queue's release v0.3.0 can't be installed: it holds screenshots/My list.png"),
        "{said}"
    );
    assert!(!home.paths.cache.join("packed").exists());
}

#[test]
fn only_a_committed_repository_of_its_own_on_github_is_packed() {
    let home = home();
    let source = home.source();
    let refused = |folder: &Path| Source::of(folder).err().unwrap();

    home.write("src/lib.rs", "changed");
    let said = "commit your changes first, so the release names the commit it was built from";
    assert_eq!(refused(&source), said);
    committed(&source);
    home.write("src/new.rs", "");
    git(&source, &["config", "status.showUntrackedFiles", "no"]);
    assert_eq!(refused(&source), said);
    committed(&source);
    assert_eq!(Source::of(&source).unwrap().commit.len(), 40);

    assert!(refused(&source.join("src")).contains("isn't the top of its git repository"));

    for (origin, command) in [
        ("https://kim:secret@github.com/kim/queue", "set-url"),
        ("https://gitlab.com/kim/queue", "set-url"),
    ] {
        git(&source, &["remote", command, "origin", origin]);
        let said = refused(&source);
        assert!(said.contains("has no origin on GitHub"), "{said}");
        assert!(!said.contains("secret"), "{said}");
    }
    git(&source, &["remote", "remove", "origin"]);
    assert!(refused(&source).contains("has no origin on GitHub"));

    let plain = home.dir.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    assert!(refused(&plain).contains("isn't a git repository"));
}

#[test]
fn a_file_git_was_told_to_hide_the_changes_of_is_refused_by_name() {
    let home = home();
    let source = home.source();
    for path in ["ABOUT.md", "src/lib.rs"] {
        for flag in ["skip-worktree", "assume-unchanged"] {
            git(&source, &["update-index", &format!("--{flag}"), path]);
            let kept = std::fs::read_to_string(source.join(path)).unwrap();
            home.write(path, "changed here alone");
            assert_eq!(
                git::run_outside_hooks(&source, &["status", "--porcelain"]).unwrap(),
                ""
            );
            assert_eq!(
                Source::of(&source).unwrap_err(),
                format!(
                    "git was told to hide changes to {path}; run git update-index --no-{flag} {path}, then commit what changed"
                )
            );
            home.write(path, &kept);
            git(&source, &["update-index", &format!("--no-{flag}"), path]);
            Source::of(&source).unwrap();
        }
    }
    git(&source, &["update-index", "--skip-worktree", "ABOUT.md"]);
    git(&source, &["update-index", "--assume-unchanged", "ABOUT.md"]);
    assert!(
        Source::of(&source)
            .unwrap_err()
            .contains("--no-skip-worktree ABOUT.md")
    );
}

#[test]
fn only_one_pack_at_a_time_builds_in_the_packing_folder() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("cache/packing");
    let first = alone(&target).unwrap();
    let second = File::open(target.join(LOCK)).unwrap();
    assert!(matches!(second.try_lock(), Err(TryLockError::WouldBlock)));
    drop(first);
    assert!(second.try_lock().is_ok());
}

#[test]
fn each_folder_a_build_can_name_is_replaced_the_longest_last() {
    let paths = Paths::under(Path::new("/Users/kim"), Path::new("/Apps/sdk"));
    let folders = folders(
        &paths,
        Path::new("/Users/kim/code/queue"),
        Some("/Volumes/tools/cargo".into()),
        None,
    );
    let named: Vec<String> = folders
        .iter()
        .map(|(folder, name)| format!("{}={name}", folder.display()))
        .collect();
    assert_eq!(
        named,
        [
            "/Apps/sdk=/mozaic",
            "/Users/kim=/home",
            "/Users/kim/cache=/cache",
            "/Users/kim/.rustup=/rustup",
            "/Volumes/tools/cargo=/cargo",
            "/Users/kim/code/queue=/extension",
        ]
    );
    let usual = super::folders(&paths, Path::new("/x/y"), None, None);
    assert!(
        usual
            .iter()
            .any(|(folder, _)| folder == Path::new("/Users/kim/.cargo"))
    );
}

#[test]
fn a_folder_is_looked_for_as_given_and_as_the_disk_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().canonicalize().unwrap().join("real");
    std::fs::create_dir_all(&real).unwrap();
    let link = dir
        .path()
        .canonicalize()
        .unwrap()
        .join("a-much-longer-link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let folders = Folders::new(vec![
        (link.clone(), "/home"),
        (PathBuf::from("/"), "/root"),
        (PathBuf::from("relative"), "/relative"),
    ]);
    let found: Vec<&PathBuf> = folders.iter().map(|(folder, _)| folder).collect();
    assert_eq!(found, [&real, &link]);
}

#[test]
fn what_it_prints_names_the_commit_to_push_and_the_two_files() {
    let home = home();
    let packed = home
        .packed(Some(&home.dir.path().join("my release")))
        .unwrap();
    let said = said(&packed);
    let commit = &packed.release.commit;
    let folder = packed.folder.display().to_string();
    assert_eq!(
        said,
        format!(
            "packed kim:queue 0.3.0 at {}\n  {folder}/mozaic-extension.tar.gz\n  {folder}/mozaic-extension.json\nPush that commit, then attach both files to a release:\n  gh release create v0.3.0 --target {commit} '{folder}/mozaic-extension.tar.gz' '{folder}/mozaic-extension.json'\nTry it first with: mozaic ext add '{folder}' --prebuilt\n",
            &commit[..12]
        )
    );
}
