use mozaic_file::{ContentRef, FindFiles, ListFolder, Open};
use mozaic_test::Rig;
use mozaic_ui::TreeNode;
use mozaic_wit_json::WitResult;

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn files_marks_dotfiles_and_opens_a_link_out_of_the_folder_where_it_points() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("notes");
    let dotfiles = home.path().join("dotfiles");
    std::fs::create_dir_all(folder.join(".git")).unwrap();
    std::fs::create_dir_all(&dotfiles).unwrap();
    std::fs::write(dotfiles.join("zshrc"), "export EDITOR=vi\n").unwrap();
    std::os::unix::fs::symlink("../dotfiles/zshrc", folder.join(".zshrc")).unwrap();
    std::fs::write(folder.join("README.md"), "# Notes\n").unwrap();
    let rig = Rig::new(&["extensions/file"]);
    let listed: WitResult<Vec<TreeNode>, String> = rig.request(
        "panel:files",
        &ListFolder {
            path: folder.display().to_string(),
            beside: None,
        },
    );
    let WitResult::Ok { value: nodes } = listed else {
        panic!("couldn't list the folder: {listed:?}");
    };
    let names: Vec<(&str, Option<bool>, Option<bool>)> = nodes
        .iter()
        .map(|node| (node.label.as_str(), node.hidden, node.link))
        .collect();
    assert_eq!(
        names,
        [
            (".zshrc", Some(true), Some(true)),
            ("README.md", None, None)
        ]
    );
    let opens = nodes[0].action.as_ref().unwrap();
    let payload: serde_json::Value = serde_json::from_str(&opens.payload).unwrap();
    let target = dotfiles.join("zshrc").display().to_string();
    assert_eq!(payload["path"], target);
    let opened = rig.request(
        "panel:files",
        &Open {
            path: target,
            beside: None,
        },
    );
    assert_eq!(opened, WitResult::Ok { value: () });
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn find_files_refuses_what_is_not_a_folder() {
    let rig = Rig::new(&["extensions/file"]);
    let found: WitResult<ContentRef, String> = rig.request(
        "mozaic:file",
        &FindFiles {
            folder: "/nowhere/at/all".to_owned(),
        },
    );
    assert!(matches!(found, WitResult::Err { value } if value.contains("isn't a folder")));
}

const A_BIG_LISTING: usize = 190_000;

fn finding_in(rig: &Rig, folder: &str, lines: usize, code: i32) -> WitResult<ContentRef, String> {
    rig.request_driving(
        "mozaic:file",
        &FindFiles {
            folder: folder.to_owned(),
        },
        move |listing| {
            let mut chunk = String::new();
            for at in 0..lines {
                chunk.push_str(&format!("service/src/deeply/nested/folder/file-{at}.ts\n"));
                if chunk.len() > 64 * 1024 {
                    listing.send_line(chunk.trim_end());
                    chunk.clear();
                }
            }
            listing.send_line(chunk.trim_end());
            listing.exit(Some(code));
        },
    )
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn find_files_keeps_a_huge_listing_out_of_the_reactors_fuel() {
    let rig = Rig::new(&["extensions/file"]);
    let folder = rig.dir().display().to_string();
    let found = finding_in(&rig, &folder, A_BIG_LISTING, 0);
    let WitResult::Ok { value } = found else {
        panic!("the listing wasn't answered: {found:?}");
    };
    assert!(rig.read(&value.hash).lines().count() >= A_BIG_LISTING);
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn find_files_says_when_a_listing_has_too_many_files_instead_of_crashing() {
    let rig = Rig::new(&["extensions/file"]);
    let folder = rig.dir().display().to_string();
    let found = finding_in(&rig, &folder, 10, 3);
    assert!(
        matches!(&found, WitResult::Err { value } if value == "Too many files to search in ~"),
        "{found:?}"
    );
    let rig = Rig::new(&["extensions/file"]);
    let found = finding_in(&rig, &rig.dir().display().to_string(), 0, 1);
    assert!(matches!(found, WitResult::Err { value } if value.contains("couldn't list")));
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn find_files_stops_a_listing_that_runs_past_its_time() {
    let rig = Rig::new(&["extensions/file"]);
    let folder = rig.dir().display().to_string();
    let found = rig.request_driving(
        "mozaic:file",
        &FindFiles {
            folder: folder.clone(),
        },
        |listing| {
            mozaic_test::until_within(
                std::time::Duration::from_secs(30),
                "the listing's kill",
                || listing.killed().then_some(()),
            );
            listing.exit(None);
        },
    );
    assert!(
        matches!(&found, WitResult::Err { value } if value.contains("took too long")),
        "{found:?}"
    );
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_huge_folder_lists_its_first_entries_instead_of_running_the_reactor_out_of_fuel() {
    let home = tempfile::tempdir().unwrap();
    let folder = home.path().join("cache");
    std::fs::create_dir_all(&folder).unwrap();
    for at in 0..150_000 {
        std::fs::File::create(folder.join(format!("entry-{at:06}.bin"))).unwrap();
    }
    let rig = Rig::new(&["extensions/file"]);
    let listed: WitResult<Vec<TreeNode>, String> = rig.request(
        "panel:files",
        &ListFolder {
            path: folder.display().to_string(),
            beside: None,
        },
    );
    let WitResult::Ok { value: nodes } = listed else {
        panic!("the folder wasn't listed: {listed:?}");
    };
    assert_eq!(nodes.len(), 2_001);
    assert_eq!(nodes.last().unwrap().label, "and more");
}
