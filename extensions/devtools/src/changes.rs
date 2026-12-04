const FILE_HEADER: &str = "diff --git a/";

#[derive(Debug, PartialEq, Eq)]
pub struct FilePatch {
    pub path: String,
    pub patch: String,
    pub added: u32,
    pub removed: u32,
}

fn path_of(lines: &[&str]) -> String {
    let named = |prefix: &str| {
        lines
            .iter()
            .take_while(|line| !line.starts_with("@@"))
            .find_map(|line| line.strip_prefix(prefix))
            .filter(|path| *path != "/dev/null")
            .map(str::to_owned)
    };
    named("+++ b/")
        .or_else(|| named("--- a/"))
        .or_else(|| {
            lines
                .first()
                .and_then(|header| header.rsplit_once(" b/"))
                .map(|(_, path)| path.to_owned())
        })
        .unwrap_or_default()
}

fn counted(lines: &[&str], mark: char) -> u32 {
    let count = lines
        .iter()
        .skip_while(|line| !line.starts_with("@@"))
        .filter(|line| line.starts_with(mark))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

fn file(lines: &[&str]) -> FilePatch {
    FilePatch {
        path: path_of(lines),
        patch: lines.join("\n"),
        added: counted(lines, '+'),
        removed: counted(lines, '-'),
    }
}

pub fn split(patch: &str) -> Vec<FilePatch> {
    let mut files = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in patch.lines() {
        if line.starts_with(FILE_HEADER) && !current.is_empty() {
            files.push(file(&current));
            current.clear();
        }
        if line.starts_with(FILE_HEADER) || !current.is_empty() {
            current.push(line);
        }
    }
    if !current.is_empty() {
        files.push(file(&current));
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "diff --git a/src/folds.rs b/src/folds.rs
index 1111111..2222222 100644
--- a/src/folds.rs
+++ b/src/folds.rs
@@ -1,3 +1,4 @@
 use serde::Serialize;
-const OLD: u32 = 1;
+const NEW: u32 = 2;
+const MORE: u32 = 3;

diff --git a/notes.md b/notes.md
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/notes.md
@@ -0,0 +1 @@
+--- a note
diff --git a/old.txt b/old.txt
deleted file mode 100644
--- a/old.txt
+++ /dev/null
@@ -1,2 +0,0 @@
-gone
---- also gone
diff --git a/icon.png b/icon.png
Binary files a/icon.png and b/icon.png differ
";

    #[test]
    fn a_diff_splits_into_each_files_patch_with_what_it_added_and_removed() {
        let files = split(PATCH);
        let summary: Vec<(&str, u32, u32)> = files
            .iter()
            .map(|file| (file.path.as_str(), file.added, file.removed))
            .collect();
        assert_eq!(
            summary,
            [
                ("src/folds.rs", 2, 1),
                ("notes.md", 1, 0),
                ("old.txt", 0, 2),
                ("icon.png", 0, 0),
            ]
        );
        assert!(files[0].patch.starts_with("diff --git a/src/folds.rs"));
        assert!(files[0].patch.ends_with("+const MORE: u32 = 3;\n"));
        assert!(split("").is_empty());
    }
}
