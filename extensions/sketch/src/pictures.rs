use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::expand::Picture;
use crate::paths::cleaned;

pub const LARGEST_PICTURE: u64 = 5 << 20;
pub const MOST_PICTURES: usize = 24;
pub const MOST_PICTURE_BYTES: u64 = 20 << 20;
const MOST_CACHED: usize = 64;
const KIND: &str = "sketch-image";
const FIRST_BYTES: usize = 1_024;

#[derive(Clone)]
struct Kept {
    size: u64,
    modified: u128,
    picture: Picture,
}

thread_local! {
    static KEPT: RefCell<HashMap<PathBuf, Kept>> = RefCell::new(HashMap::new());
}

fn megabytes(size: u64) -> String {
    let tenths = size.saturating_mul(10) / (1 << 20);
    format!("{}.{}", tenths / 10, tenths % 10)
}

pub fn sniffed(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if String::from_utf8_lossy(&bytes[..bytes.len().min(FIRST_BYTES)]).contains("<svg") {
        Some("svg")
    } else {
        None
    }
}

pub fn within(written: &str, sketch: &Path, roots: &[PathBuf]) -> Result<PathBuf, String> {
    let written = written.trim();
    if written.is_empty() {
        return Err("names no file".to_owned());
    }
    let folder = sketch.parent().unwrap_or(sketch);
    let path = cleaned(&folder.join(written));
    let root = roots
        .iter()
        .find(|root| path.starts_with(root))
        .ok_or_else(|| {
            "is outside this sketch's folder and its project, so Mozaic won't read it".to_owned()
        })?;
    let mut here = root.clone();
    for part in path.strip_prefix(root).unwrap_or(&path).components() {
        here.push(part);
        let linked = std::fs::symlink_metadata(&here)
            .is_ok_and(|metadata| metadata.file_type().is_symlink());
        if linked {
            return Err("goes through a link, which Mozaic won't follow".to_owned());
        }
    }
    Ok(path)
}

fn modified(metadata: &std::fs::Metadata) -> u128 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos())
}

fn kept(path: &Path, size: u64, modified: u128) -> Result<Picture, String> {
    let held = KEPT.with_borrow(|kept| kept.get(path).cloned());
    if let Some(held) = held
        && held.size == size
        && held.modified == modified
    {
        return Ok(held.picture);
    }
    let bytes = std::fs::read(path).map_err(|error| format!("couldn't be read: {error}"))?;
    let format =
        sniffed(&bytes).ok_or_else(|| "isn't a PNG, JPEG, GIF, or SVG picture".to_owned())?;
    let content = mozaic_reactor::content::put(KIND, &bytes)?;
    let picture = Picture {
        hash: content.hash,
        format,
    };
    KEPT.with_borrow_mut(|kept| {
        if kept.len() >= MOST_CACHED {
            kept.clear();
        }
        kept.insert(
            path.to_owned(),
            Kept {
                size,
                modified,
                picture: picture.clone(),
            },
        );
    });
    Ok(picture)
}

pub struct Pictures {
    sketch: PathBuf,
    project: fn(&str) -> Option<String>,
    roots: OnceCell<Vec<PathBuf>>,
    count: Cell<usize>,
    bytes: Cell<u64>,
}

impl Pictures {
    pub fn new(sketch: &str, project: fn(&str) -> Option<String>) -> Self {
        Self {
            sketch: PathBuf::from(sketch),
            project,
            roots: OnceCell::new(),
            count: Cell::new(0),
            bytes: Cell::new(0),
        }
    }

    fn roots(&self) -> &[PathBuf] {
        self.roots.get_or_init(|| {
            let folder = self.sketch.parent().map(Path::to_path_buf);
            let project = (self.project)(&self.sketch.display().to_string()).map(PathBuf::from);
            folder.into_iter().chain(project).collect()
        })
    }

    pub fn fetch(&self, written: &str) -> Result<Picture, String> {
        if self.count.get() >= MOST_PICTURES {
            return Err(format!(
                "isn't drawn: a sketch shows its first {MOST_PICTURES} pictures"
            ));
        }
        self.count.set(self.count.get() + 1);
        let path = within(written, &self.sketch, self.roots())?;
        let metadata =
            std::fs::metadata(&path).map_err(|_| format!("isn't there: {}", path.display()))?;
        if !metadata.is_file() {
            return Err(format!("isn't a file: {}", path.display()));
        }
        let size = metadata.len();
        if size > LARGEST_PICTURE {
            return Err(format!(
                "is {} MB, and a picture in a sketch is at most {} MB",
                megabytes(size),
                LARGEST_PICTURE >> 20
            ));
        }
        if self.bytes.get() + size > MOST_PICTURE_BYTES {
            return Err(format!(
                "isn't drawn: a sketch's pictures add up to at most {} MB",
                MOST_PICTURE_BYTES >> 20
            ));
        }
        self.bytes.set(self.bytes.get() + size);
        kept(&path, size, modified(&metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().expect("a folder");
        let repo = dir.path().join("repo");
        let sketches = repo.join(".mozaic/sketches");
        std::fs::create_dir_all(&sketches).expect("folders");
        let sketch = sketches.join("flow.sketch.json");
        (dir, repo, sketch)
    }

    #[test]
    fn a_picture_is_a_png_jpeg_gif_or_svg_by_its_first_bytes_and_nothing_else() {
        assert_eq!(sniffed(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(sniffed(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpeg"));
        assert_eq!(sniffed(b"GIF89a.."), Some("gif"));
        assert_eq!(sniffed(b"GIF87a.."), Some("gif"));
        assert_eq!(
            sniffed(b"<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            Some("svg")
        );
        assert_eq!(sniffed(b"<html><body>hi</body></html>"), None);
        assert_eq!(sniffed(b""), None);
        assert_eq!(sniffed(b"#!/bin/sh\necho secrets"), None);
    }

    #[test]
    fn a_path_is_read_from_the_sketchs_folder_and_must_stay_in_it_or_its_project() {
        let (_dir, repo, sketch) = folders();
        let roots = [sketch.parent().expect("folder").to_path_buf(), repo.clone()];
        let sketch_folder = sketch.parent().expect("folder");
        assert_eq!(
            within("shots/a.png", &sketch, &roots),
            Ok(sketch_folder.join("shots/a.png"))
        );
        assert_eq!(
            within("../../docs/b.png", &sketch, &roots),
            Ok(repo.join("docs/b.png"))
        );
        assert_eq!(
            within(
                &repo.join("docs/c.png").display().to_string(),
                &sketch,
                &roots
            ),
            Ok(repo.join("docs/c.png"))
        );
        for outside in [
            "../../../elsewhere.png",
            "/etc/passwd",
            "../../../../x/y.png",
        ] {
            let refused = within(outside, &sketch, &roots).expect_err(outside);
            assert!(
                refused.contains("outside this sketch's folder"),
                "{refused}"
            );
        }
        assert_eq!(
            within("  ", &sketch, &roots),
            Err("names no file".to_owned())
        );
    }

    #[test]
    #[cfg(unix)]
    fn a_path_through_a_link_is_refused() {
        let (dir, repo, sketch) = folders();
        let sketch_folder = sketch.parent().expect("folder");
        let outside = dir.path().join("outside");
        std::fs::create_dir(&outside).expect("folder");
        std::fs::write(outside.join("secret.png"), "x").expect("file");
        std::os::unix::fs::symlink(&outside, sketch_folder.join("leak")).expect("link");
        let roots = [sketch_folder.to_path_buf(), repo];
        let refused = within("leak/secret.png", &sketch, &roots).expect_err("a link");
        assert!(refused.contains("link"), "{refused}");
    }

    #[test]
    fn sizes_read_in_megabytes_to_a_tenth() {
        assert_eq!(megabytes(5 << 20), "5.0");
        assert_eq!(megabytes((7 << 20) + (1 << 19)), "7.5");
        assert_eq!(megabytes(100), "0.0");
    }
}
