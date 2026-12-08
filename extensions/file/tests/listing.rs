use mozaic_file::{ListFiles, ListFolder, Open};
use mozaic_test::Rig;
use mozaic_ui::TreeNode;
use mozaic_wit_json::WitResult;

#[test]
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
fn open_file_refuses_to_list_what_isnt_a_folder() {
    let home = tempfile::tempdir().unwrap();
    let rig = Rig::new(&["extensions/file"]);
    let missing: WitResult<Vec<String>, String> = rig.request(
        "workspace:main",
        &ListFiles {
            folder: home.path().join("gone").display().to_string(),
        },
    );
    assert!(matches!(missing, WitResult::Err { .. }), "{missing:?}");
}
