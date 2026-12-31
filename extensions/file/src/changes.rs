use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

fn named(name: &str) -> Result<&str, String> {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\0']) {
        return Err(format!("“{name}” isn't a name a file or folder can have"));
    }
    Ok(name)
}

fn plain(path: &str) -> Result<&Path, String> {
    let at = Path::new(path);
    let rebuilt: PathBuf = at.components().collect();
    let walks_nowhere = at
        .components()
        .all(|part| matches!(part, Component::RootDir | Component::Normal(_)));
    if at.is_absolute() && walks_nowhere && rebuilt.as_os_str() == path {
        return Ok(at);
    }
    Err(format!("{path} isn't a full, plain path"))
}

fn label(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn taken(name: &str) -> String {
    format!("There's already something called {name} there")
}

fn failed(doing: &str, name: &str, error: &std::io::Error) -> String {
    if error.kind() == ErrorKind::AlreadyExists {
        return taken(name);
    }
    format!("couldn't {doing} {name}: {error}")
}

fn inside_folder(folder: &str, name: &str) -> Result<String, String> {
    let folder = plain(folder)?;
    Ok(folder.join(named(name)?).display().to_string())
}

pub fn new_file(folder: &str, name: &str) -> Result<String, String> {
    let path = inside_folder(folder, name)?;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| failed("make", name, &error))?;
    Ok(path)
}

fn made_folders(folder: &Path) -> Result<(), String> {
    let refused = || {
        format!(
            "{} isn't a folder, so the file can't be put back",
            folder.display()
        )
    };
    match fs::symlink_metadata(folder) {
        Ok(_) if folder.is_dir() => Ok(()),
        Ok(_) => Err(refused()),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            folder
                .parent()
                .map_or_else(|| Err(refused()), made_folders)?;
            match fs::create_dir(folder) {
                Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                    Err(format!("couldn't make {}: {error}", folder.display()))
                }
                _ => Ok(()),
            }
        }
        Err(error) => Err(format!("couldn't look at {}: {error}", folder.display())),
    }
}

pub fn put_back(path: &str, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = Path::new(path).parent() {
        made_folders(folder)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => {
                format!("{path} is there again, so it wasn't written over")
            }
            _ => format!("couldn't put {path} back: {error}"),
        })?;
    std::io::Write::write_all(&mut file, bytes).map_err(|error| {
        let _ = fs::remove_file(path);
        format!("couldn't put {path} back: {error}")
    })
}

pub fn new_folder(folder: &str, name: &str) -> Result<String, String> {
    let path = inside_folder(folder, name)?;
    fs::create_dir(&path).map_err(|error| failed("make", name, &error))?;
    Ok(path)
}

fn holds_a_root(path: &str, roots: &[String]) -> bool {
    let path = path.to_lowercase();
    let inside = format!("{}/", path.trim_end_matches('/'));
    roots.iter().any(|root| {
        let root = root.to_lowercase();
        let root = root.trim_end_matches('/');
        root == path || root.starts_with(&inside)
    })
}

fn changeable<'a>(
    path: &'a str,
    roots: &[String],
    done: &str,
) -> Result<(&'a Path, fs::Metadata), String> {
    let at = plain(path)?;
    if at.parent().is_none() || holds_a_root(path, roots) {
        return Err(format!(
            "{} is, or holds, a folder of a workspace's Files or your home folder, so it can't be {done}",
            label(at)
        ));
    }
    let found = fs::symlink_metadata(at)
        .map_err(|error| format!("couldn't find {}: {error}", label(at)))?;
    Ok((at, found))
}

pub fn trashable(path: &str, roots: &[String]) -> Result<(), String> {
    changeable(path, roots, "moved to the Trash").map(drop)
}

fn has_entry(folder: &Path, name: &str) -> Result<bool, String> {
    let entries = fs::read_dir(folder)
        .map_err(|error| format!("couldn't read {}: {error}", folder.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("couldn't read {}: {error}", folder.display()))?;
        if entry.file_name().to_str() == Some(name) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn only_the_case_changes(from: &Path, to: &Path, name: &str) -> Result<bool, String> {
    let Some(folder) = from.parent() else {
        return Ok(false);
    };
    Ok(label(from).to_lowercase() == name.to_lowercase()
        && fs::symlink_metadata(to).is_ok()
        && !has_entry(folder, name)?)
}

fn move_folder(from: &Path, to: &Path, name: &str) -> Result<(), String> {
    fs::create_dir(to).map_err(|error| failed("rename to", name, &error))?;
    fs::rename(from, to).map_err(|error| {
        if let Err(left) = fs::remove_dir(to) {
            eprintln!("couldn't remove the empty {}: {left}", to.display());
        }
        failed("rename to", name, &error)
    })
}

fn move_file(from: &Path, to: &Path, name: &str) -> Result<(), String> {
    fs::hard_link(from, to).map_err(|error| failed("rename to", name, &error))?;
    fs::remove_file(from).map_err(|error| {
        if let Err(left) = fs::remove_file(to) {
            eprintln!("couldn't remove the second name {}: {left}", to.display());
        }
        failed("rename", &label(from), &error)
    })
}

pub fn rename(path: &str, name: &str, roots: &[String]) -> Result<String, String> {
    let name = named(name)?;
    let (from, found) = changeable(path, roots, "renamed")?;
    let Some(folder) = from.parent() else {
        return Err(format!("{path} has no folder to be renamed in"));
    };
    let to = folder.join(name);
    let renamed = to.display().to_string();
    if to == from {
        return Ok(renamed);
    }
    if only_the_case_changes(from, &to, name)? {
        fs::rename(from, &to).map_err(|error| failed("rename to", name, &error))?;
    } else if found.is_dir() {
        move_folder(from, &to, name)?;
    } else {
        move_file(from, &to, name)?;
    }
    Ok(renamed)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::*;

    fn text(path: &Path) -> String {
        path.display().to_string()
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn holding(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, body) in files {
            let at = folder.path().join(name);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, body).unwrap();
        }
        folder
    }

    #[test]
    fn a_name_cannot_leave_its_folder() {
        let folder = holding(&[("a.txt", "a")]);
        let inside = text(folder.path());
        let file = text(&folder.path().join("a.txt"));
        for name in ["", ".", "..", "../b", "b/c", "/etc", "b\0c"] {
            assert!(new_file(&inside, name).is_err(), "{name:?}");
            assert!(new_folder(&inside, name).is_err(), "{name:?}");
            assert!(rename(&file, name, &[]).is_err(), "{name:?}");
        }
        assert_eq!(names(folder.path()), ["a.txt"]);
    }

    #[test]
    fn new_files_and_folders_never_replace_what_is_there() {
        let folder = holding(&[("a.txt", "kept"), ("b/inner", "kept")]);
        let inside = text(folder.path());
        symlink("nowhere", folder.path().join("dangling")).unwrap();
        for name in ["a.txt", "A.TXT", "b", "dangling"] {
            let file = new_file(&inside, name).unwrap_err();
            assert!(file.contains("already"), "{file}");
            assert!(new_folder(&inside, name).unwrap_err().contains("already"));
        }
        assert_eq!(
            fs::read_to_string(folder.path().join("a.txt")).unwrap(),
            "kept"
        );
        assert!(!folder.path().join("nowhere").exists());
        let made = new_file(&inside, "c.txt").unwrap();
        assert_eq!(made, text(&folder.path().join("c.txt")));
        assert_eq!(fs::read_to_string(made).unwrap(), "");
        assert!(Path::new(&new_folder(&inside, "d").unwrap()).is_dir());
    }

    #[test]
    fn a_path_must_be_plain_and_absolute() {
        let folder = holding(&[("a/b.txt", "b")]);
        let inside = text(folder.path());
        for path in [
            "a/b.txt".to_owned(),
            format!("{inside}/a/"),
            format!("{inside}/a/../a"),
            format!("{inside}/a/."),
            "/".to_owned(),
        ] {
            assert!(rename(&path, "z", &[]).is_err(), "{path}");
            assert!(trashable(&path, &[]).is_err(), "{path}");
        }
        assert!(new_file("relative", "z").is_err());
        assert_eq!(names(folder.path()), ["a"]);
    }

    #[test]
    fn renaming_moves_a_file_or_folder_and_never_over_another() {
        let folder = holding(&[("a.txt", "a"), ("b.txt", "b"), ("c/in", "c"), ("d/in", "d")]);
        fs::create_dir(folder.path().join("empty")).unwrap();
        let at = |name: &str| text(&folder.path().join(name));
        for (from, to) in [
            ("a.txt", "b.txt"),
            ("a.txt", "B.TXT"),
            ("a.txt", "empty"),
            ("c", "d"),
            ("c", "empty"),
            ("c", "a.txt"),
        ] {
            let refused = rename(&at(from), to, &[]).unwrap_err();
            assert!(refused.contains("already"), "{from} to {to}: {refused}");
        }
        assert_eq!(names(folder.path()), ["a.txt", "b.txt", "c", "d", "empty"]);
        assert_eq!(fs::read_to_string(at("b.txt")).unwrap(), "b");
        assert!(names(&folder.path().join("empty")).is_empty());
        assert_eq!(rename(&at("a.txt"), "z.txt", &[]).unwrap(), at("z.txt"));
        assert_eq!(rename(&at("c"), "y", &[]).unwrap(), at("y"));
        assert_eq!(names(folder.path()), ["b.txt", "d", "empty", "y", "z.txt"]);
        assert_eq!(fs::read_to_string(at("y/in")).unwrap(), "c");
        assert_eq!(rename(&at("z.txt"), "z.txt", &[]).unwrap(), at("z.txt"));
    }

    #[test]
    fn renaming_can_change_only_the_case() {
        let folder = holding(&[("read.md", "r"), ("src/in", "s")]);
        let at = |name: &str| text(&folder.path().join(name));
        rename(&at("read.md"), "Read.md", &[]).unwrap();
        rename(&at("src"), "Src", &[]).unwrap();
        assert_eq!(names(folder.path()), ["Read.md", "Src"]);
        assert_eq!(fs::read_to_string(at("Read.md")).unwrap(), "r");
    }

    #[test]
    fn a_link_is_renamed_itself_and_its_target_stays() {
        let folder = holding(&[("real/in", "kept")]);
        let at = |name: &str| text(&folder.path().join(name));
        symlink("real", folder.path().join("to-folder")).unwrap();
        symlink("real/in", folder.path().join("to-file")).unwrap();
        symlink("nowhere", folder.path().join("dangling")).unwrap();
        for (from, to) in [
            ("to-folder", "one"),
            ("to-file", "two"),
            ("dangling", "three"),
        ] {
            rename(&at(from), to, &[]).unwrap();
            assert!(fs::symlink_metadata(at(to)).unwrap().is_symlink(), "{to}");
        }
        assert_eq!(names(folder.path()), ["one", "real", "three", "two"]);
        assert_eq!(fs::read_to_string(at("real/in")).unwrap(), "kept");
    }

    #[test]
    fn a_workspace_folder_and_what_holds_it_stay_where_they_are() {
        let folder = holding(&[("outer/repo/in", "kept"), ("outer/other", "o")]);
        let at = |name: &str| text(&folder.path().join(name));
        let roots = [at("outer/repo")];
        for path in [at("outer/repo"), at("outer"), at("Outer/Repo")] {
            assert!(rename(&path, "gone", &roots).is_err(), "{path}");
            assert!(trashable(&path, &roots).is_err(), "{path}");
        }
        assert!(trashable(&at("outer/repo/in"), &roots).is_ok());
        assert!(trashable(&at("outer/other"), &roots).is_ok());
        assert!(trashable(&at("outer/missing"), &roots).is_err());
        assert_eq!(names(&folder.path().join("outer")), ["other", "repo"]);
    }
}
