use std::os::unix::fs::symlink;
use std::path::Path;

use mozaic_file::{
    ContentRef, FileChanged, FollowRename, Load, LoadReply, NewFile, NewFolder, OpenPath, PutBack,
    PutBackReply, Rename, Reveal, Save, SaveReply, Trash, View,
};
use mozaic_test::Rig;
use mozaic_wit_json::WitResult;
use mozaic_workspace::{AddFolder, CreateWorkspace};

fn rig() -> Rig {
    Rig::new(&["extensions/workspace", "extensions/file"])
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn files_are_made_and_renamed_from_inside_the_sandbox_without_replacing_anything() {
    let home = tempfile::tempdir().unwrap();
    let inside = text(home.path());
    let at = |name: &str| text(&home.path().join(name));
    std::fs::write(at("taken"), "kept").unwrap();
    std::fs::create_dir(at("empty")).unwrap();
    symlink("taken", at("link")).unwrap();
    let rig = rig();
    let made: WitResult<String, String> = rig.request(
        "panel:files",
        &NewFile {
            folder: inside.clone(),
            name: "a".to_owned(),
        },
    );
    assert_eq!(made, WitResult::Ok { value: at("a") });
    let folder: WitResult<String, String> = rig.request(
        "panel:files",
        &NewFolder {
            folder: inside.clone(),
            name: "d".to_owned(),
        },
    );
    assert_eq!(folder, WitResult::Ok { value: at("d") });
    let rename = |from: &str, name: &str| -> WitResult<String, String> {
        rig.request(
            "panel:files",
            &Rename {
                path: at(from),
                name: name.to_owned(),
            },
        )
    };
    assert!(matches!(rename("a", "taken"), WitResult::Err { .. }));
    assert!(matches!(rename("d", "empty"), WitResult::Err { .. }));
    assert_eq!(rename("a", "b"), WitResult::Ok { value: at("b") });
    assert_eq!(rename("d", "e"), WitResult::Ok { value: at("e") });
    assert_eq!(rename("link", "l2"), WitResult::Ok { value: at("l2") });
    assert_eq!(rename("b", "B"), WitResult::Ok { value: at("B") });
    assert!(std::fs::symlink_metadata(at("l2")).unwrap().is_symlink());
    assert_eq!(std::fs::read_to_string(at("taken")).unwrap(), "kept");
    let mut names: Vec<_> = std::fs::read_dir(&inside)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["B", "e", "empty", "l2", "taken"]);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_workspace_folder_is_neither_renamed_nor_trashed() {
    let home = tempfile::tempdir().unwrap();
    let repo = home.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    let rig = rig();
    let made: WitResult<String, String> = rig.request(
        mozaic_workspace::PACKAGE,
        &CreateWorkspace {
            name: "one".to_owned(),
            glyph: None,
            color: None,
        },
    );
    let WitResult::Ok { value: workspace } = made else {
        panic!("no workspace: {made:?}");
    };
    let added: WitResult<(), String> = rig.request(
        mozaic_workspace::PACKAGE,
        &AddFolder {
            workspace,
            folder: text(&repo),
        },
    );
    assert_eq!(added, WitResult::Ok { value: () });
    let renamed: WitResult<String, String> = rig.request(
        "panel:files",
        &Rename {
            path: text(&repo),
            name: "other".to_owned(),
        },
    );
    assert!(matches!(renamed, WitResult::Err { value } if value.contains("workspace")));
    let trashed: WitResult<(), String> = rig.request("panel:files", &Trash { path: text(&repo) });
    assert!(matches!(trashed, WitResult::Err { value } if value.contains("workspace")));
    assert!(repo.is_dir());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn trash_hands_the_path_to_macos_and_says_nothing_was_deleted_when_it_fails() {
    let home = tempfile::tempdir().unwrap();
    let path = text(&home.path().join("-rf"));
    std::fs::write(&path, "kept").unwrap();
    let rig = rig();
    let expected = path.clone();
    let trashed: WitResult<(), String> =
        rig.request_driving("panel:files", &Trash { path: path.clone() }, move |trash| {
            assert_eq!(trash.program, "/usr/bin/trash");
            assert_eq!(trash.args, [expected]);
            trash.send_line("you don't have permission");
            trash.exit(Some(1));
        });
    let WitResult::Err { value } = trashed else {
        panic!("said it was trashed");
    };
    assert!(value.contains("Nothing was deleted"), "{value}");
    assert!(value.contains("permission"), "{value}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_panel_follows_its_renamed_file_and_never_saves_it_back() {
    let home = tempfile::tempdir().unwrap();
    let old = text(&home.path().join("old.txt"));
    let new = text(&home.path().join("new.txt"));
    std::fs::write(&old, "one").unwrap();
    let rig = rig();
    let _: WitResult<(), String> = rig.request(
        "panel:a",
        &OpenPath {
            path: old.clone(),
            view: Some(View::Edit),
            preview: None,
        },
    );
    let loaded: LoadReply = rig.request("panel:a", &Load {});
    let LoadReply::Ok { value: loaded } = loaded else {
        panic!("not loaded");
    };
    std::fs::rename(&old, &new).unwrap();
    let save = |base: Option<String>, content: ContentRef| -> SaveReply {
        rig.request("panel:a", &Save { content, base })
    };
    for base in [Some(loaded.content.hash.clone()), None] {
        assert!(matches!(
            save(base, loaded.content.clone()),
            SaveReply::Err { value } if value.contains("moved or deleted")
        ));
        assert!(!Path::new(&old).exists());
    }
    let followed: WitResult<(), String> = rig.request(
        "panel:a",
        &FollowRename {
            from: old.clone(),
            to: new.clone(),
        },
    );
    assert_eq!(followed, WitResult::Ok { value: () });
    let path: Option<String> = rig.query("panel:a", &mozaic_file::Path {});
    assert_eq!(path, Some(new.clone()));
    let _: LoadReply = rig.request("panel:a", &Load {});
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&new, "two").unwrap();
    mozaic_test::until("a change to the renamed file", || {
        (!rig.live::<FileChanged>("panel:a").is_empty()).then_some(())
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn reveal_asks_finder_to_select_the_path() {
    let home = tempfile::tempdir().unwrap();
    let path = text(&home.path().join("a b"));
    std::fs::write(&path, "kept").unwrap();
    let rig = rig();
    let expected = path.clone();
    let revealed: WitResult<(), String> = rig.request_driving(
        "panel:files",
        &Reveal { path: path.clone() },
        move |finder| {
            assert_eq!(finder.program, "/usr/bin/open");
            assert_eq!(finder.args, ["-R".to_owned(), expected]);
            finder.exit(Some(0));
        },
    );
    assert_eq!(revealed, WitResult::Ok { value: () });
}

fn opened_at(rig: &Rig, path: &str) -> ContentRef {
    let _: WitResult<(), String> = rig.request(
        "panel:a",
        &OpenPath {
            path: path.to_owned(),
            view: Some(View::Edit),
            preview: None,
        },
    );
    let LoadReply::Ok { value } = rig.request("panel:a", &Load {}) else {
        panic!("not loaded");
    };
    value.content
}

fn changes_after(rig: &Rig, write: impl FnOnce()) {
    let before = rig.live::<FileChanged>("panel:a").len();
    std::thread::sleep(std::time::Duration::from_millis(20));
    write();
    mozaic_test::until("a change to the file", || {
        (rig.live::<FileChanged>("panel:a").len() > before).then_some(())
    });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_vanished_file_is_put_back_with_its_folders_and_watched_again() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("a");
    std::fs::create_dir_all(folder.join("b")).unwrap();
    let path = text(&folder.join("b/note.txt"));
    std::fs::write(&path, "one").unwrap();
    let rig = rig();
    let content = opened_at(&rig, &path);
    std::fs::remove_dir_all(&folder).unwrap();
    let put: PutBackReply = rig.request(
        "panel:a",
        &PutBack {
            content: content.clone(),
        },
    );
    assert!(matches!(put, PutBackReply::Ok { .. }), "{put:?}");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "one");
    changes_after(&rig, || std::fs::write(&path, "two").unwrap());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn putting_back_never_writes_over_a_file_or_makes_folders_through_one() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("a");
    std::fs::create_dir(&folder).unwrap();
    let path = text(&folder.join("note.txt"));
    std::fs::write(&path, "one").unwrap();
    let rig = rig();
    let content = opened_at(&rig, &path);
    let put = || -> PutBackReply {
        rig.request(
            "panel:a",
            &PutBack {
                content: content.clone(),
            },
        )
    };
    std::fs::write(&path, "theirs").unwrap();
    assert!(matches!(put(), PutBackReply::Err { value } if value.contains("there again")));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "theirs");
    std::fs::remove_dir_all(&folder).unwrap();
    std::fs::write(&folder, "a file now").unwrap();
    assert!(matches!(put(), PutBackReply::Err { value } if value.contains("isn't a folder")));
    std::fs::remove_file(&folder).unwrap();
    symlink("nowhere", &folder).unwrap();
    assert!(matches!(put(), PutBackReply::Err { value } if value.contains("isn't a folder")));
    assert!(!home.path().join("nowhere").exists());
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_file_that_comes_back_by_itself_is_noticed() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("a");
    std::fs::create_dir(&folder).unwrap();
    let path = text(&folder.join("note.txt"));
    std::fs::write(&path, "one").unwrap();
    let rig = rig();
    opened_at(&rig, &path);
    std::fs::remove_dir_all(&folder).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    changes_after(&rig, || {
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(&path, "two").unwrap();
    });
}
