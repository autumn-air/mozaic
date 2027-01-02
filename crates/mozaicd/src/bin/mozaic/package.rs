use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::{Compression, GzBuilder};
use mozaicd::{Paths, installed};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tar::{Archive, Builder, EntryType, Header};

use crate::engines;
use crate::upstream::HOSTS;

pub const DESCRIPTION: &str = "mozaic-extension.json";
pub const ARCHIVE: &str = "mozaic-extension.tar.gz";
pub const MANIFEST: &str = "mozaic.toml";
const FORMAT: u64 = 1;
pub const GITHUB: &str = "https://github.com/";
const FINDERS_OWN: &str = ".DS_Store";
const OWN: &str = "mozaic:";
const MB: u64 = 1 << 20;
pub const MOST_DESCRIBED: usize = 256 << 10;
pub const MOST_ARCHIVED: usize = 100 << 20;
const MOST: Most = Most {
    files: 512,
    bytes: 256 * MB,
};

#[derive(Clone, Copy)]
struct Most {
    files: usize,
    bytes: u64,
}

pub type Held = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digested {
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listed {
    pub path: String,
    #[serde(flatten)]
    pub digested: Digested,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub format: u64,
    pub package: String,
    pub version: String,
    pub repo: String,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mozaic: Option<String>,
    pub uses: BTreeMap<String, String>,
    pub optional: Vec<String>,
    pub archive: Digested,
    pub files: Vec<Listed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Release { repo: String, tag: String },
    Folder(PathBuf),
}

impl Asked {
    pub fn refused(&self, reason: &str) -> String {
        let named = match self {
            Asked::Release { repo, tag } => {
                format!("{}'s release {tag}", address(repo).as_ref().unwrap_or(repo))
            }
            Asked::Folder(folder) => format!("the release in {}", folder.display()),
        };
        printable(&format!("{named} can't be installed: {reason}"))
    }

    fn checked(&self) -> Result<(), String> {
        let Asked::Release { repo, tag } = self else {
            return Ok(());
        };
        if address(repo).is_none() {
            return Err(
                "its address isn't a GitHub repository's, such as https://github.com/kim/github-prs"
                    .to_owned(),
            );
        }
        tagged(tag)
    }

    fn named_by(&self, release: &Release) -> Result<(), String> {
        let Asked::Release { repo, .. } = self else {
            return Ok(());
        };
        let same = address(repo).is_some_and(|repo| repo.eq_ignore_ascii_case(&release.repo));
        if same {
            Ok(())
        } else {
            Err(format!(
                "its release names {}; add it from there",
                release.repo
            ))
        }
    }
}

#[derive(Debug)]
pub struct Files {
    pub description: Vec<u8>,
    pub archive: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Manifest,
    Wit,
    History,
    Code,
    Engine,
    Words,
    Picture,
}

impl Kind {
    pub fn of(path: &str) -> Option<Self> {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        match (folder, name, ending) {
            ("", MANIFEST, _) => Some(Kind::Manifest),
            ("", "folds.wasm" | "reactor.wasm", _) => Some(Kind::Code),
            ("", "ABOUT.md" | "LICENSE" | "LICENSE.md" | "LICENSE.txt" | "NOTICE", _) => {
                Some(Kind::Words)
            }
            ("wit", _, "wit") => Some(Kind::Wit),
            ("wit/history", _, "wit") => Some(Kind::History),
            ("screenshots", _, "png" | "jpg" | "jpeg" | "gif" | "svg") => Some(Kind::Picture),
            (_, _, "wasm") => Some(Kind::Engine),
            _ => None,
        }
    }

    fn most(self) -> u64 {
        match self {
            Kind::Manifest | Kind::Wit | Kind::History | Kind::Words => MB,
            Kind::Picture => 10 * MB,
            Kind::Code | Kind::Engine => 64 * MB,
        }
    }
}

struct Told {
    package: String,
    version: String,
    uses: BTreeMap<String, String>,
    optional: Vec<String>,
}

impl Release {
    pub fn of(files: &Held, repo: &str, commit: &str, archive: &[u8]) -> Result<Self, String> {
        let told = told(files)?;
        Ok(Release {
            format: FORMAT,
            package: told.package,
            version: told.version,
            repo: repo.to_owned(),
            commit: commit.to_owned(),
            mozaic: Some(mozaicd::VERSION.to_owned()),
            uses: told.uses,
            optional: told.optional,
            archive: digested(archive),
            files: listed(files),
        })
    }

    pub fn written(&self) -> Result<Vec<u8>, String> {
        let mut text = serde_json::to_vec_pretty(self)
            .map_err(|error| format!("writing {DESCRIPTION}: {error}"))?;
        text.push(b'\n');
        Ok(text)
    }

    pub fn tag(&self) -> String {
        format!("v{}", self.version)
    }
}

fn digested(bytes: &[u8]) -> Digested {
    Digested {
        size: bytes.len() as u64,
        sha256: format!("{:x}", Sha256::digest(bytes)),
    }
}

fn listed(files: &Held) -> Vec<Listed> {
    files
        .iter()
        .map(|(path, bytes)| Listed {
            path: path.clone(),
            digested: digested(bytes),
        })
        .collect()
}

fn plain(name: &str, others: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|one| one.is_ascii_alphanumeric() || others.contains(one))
}

pub fn address(given: &str) -> Option<String> {
    let path = HOSTS.iter().find_map(|host| given.strip_prefix(host))?;
    let path = path.trim_end_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    let named = |part: &str| plain(part, "._-") && part != "." && part != "..";
    (named(owner) && named(name)).then(|| format!("{GITHUB}{owner}/{name}"))
}

pub fn tagged(tag: &str) -> Result<(), String> {
    if plain(tag, "._+/-") && !tag.contains("..") {
        Ok(())
    } else {
        Err("a release's tag holds only letters, digits, and ._+/-, without ..".to_owned())
    }
}

fn zipped() -> GzEncoder<Vec<u8>> {
    GzBuilder::new().write(Vec::new(), Compression::best())
}

pub fn archived(files: &Held) -> Result<Vec<u8>, String> {
    let mut tar = Builder::new(zipped());
    for (path, bytes) in files {
        let mut header = Header::new_ustar();
        header
            .set_path(path)
            .map_err(|error| format!("{path} can't go in an archive: {error}"))?;
        header.set_entry_type(EntryType::Regular);
        header.set_mode(0o644);
        header.set_uid(0);
        header.set_gid(0);
        header.set_mtime(0);
        header.set_size(bytes.len() as u64);
        header.set_cksum();
        tar.append(&header, bytes.as_slice())
            .map_err(|error| format!("packing {path}: {error}"))?;
    }
    tar.into_inner()
        .and_then(GzEncoder::finish)
        .map_err(|error| format!("packing {ARCHIVE}: {error}"))
}

pub fn verify(
    paths: &Paths,
    asked: &Asked,
    files: &Files,
    into: &Path,
    compiled: &Path,
) -> Result<Release, String> {
    let release = examined(&paths.builtins, asked, files, into)?;
    mozaicd::check_folder(paths, into, compiled).map_err(|reason| asked.refused(&reason))?;
    Ok(release)
}

fn examined(builtins: &Path, asked: &Asked, files: &Files, into: &Path) -> Result<Release, String> {
    verified(builtins, asked, files, into).map_err(|reason| asked.refused(&reason))
}

pub fn printable(text: &str) -> String {
    text.chars()
        .map(|one| {
            if hidden(one) {
                one.escape_debug().to_string()
            } else {
                one.to_string()
            }
        })
        .collect()
}

fn hidden(one: char) -> bool {
    !matches!(one, '\n' | '"' | '\'' | '\\') && one.escape_debug().len() > 1
}

fn verified(builtins: &Path, asked: &Asked, files: &Files, into: &Path) -> Result<Release, String> {
    asked.checked()?;
    if files.archive.len() > MOST_ARCHIVED {
        return Err(format!("its {ARCHIVE} is over 100 MB"));
    }
    let release = described(&files.description)?;
    asked.named_by(&release)?;
    if digested(&files.archive) != release.archive {
        return Err(format!(
            "its {ARCHIVE} isn't the one its {DESCRIPTION} describes"
        ));
    }
    let held = unpacked(&files.archive, into, MOST)?;
    let words = words(&held, into)?;
    only_its_engines(&held, &words)?;
    as_listed(&release, &held)?;
    agrees(&release, &told(&words)?)?;
    not_mozaics_own(builtins, &release.package)?;
    Ok(release)
}

pub fn described(text: &[u8]) -> Result<Release, String> {
    if text.len() > MOST_DESCRIBED {
        return Err(format!("its {DESCRIPTION} is over 256 KB"));
    }
    let unreadable = |error: serde_json::Error| format!("its {DESCRIPTION} can't be read: {error}");
    let value: Value = serde_json::from_slice(text).map_err(unreadable)?;
    if value["format"]
        .as_u64()
        .is_some_and(|format| format > FORMAT)
    {
        return Err("this release was made for a newer Mozaic; update Mozaic first".to_owned());
    }
    let release: Release = serde_json::from_value(value).map_err(unreadable)?;
    let hex = |text: &str, lengths: &[usize]| {
        lengths.contains(&text.len())
            && text
                .bytes()
                .all(|one| matches!(one, b'0'..=b'9' | b'a'..=b'f'))
    };
    let wrong = [
        ("format", release.format == FORMAT),
        ("package", names_a_package(&release.package)),
        ("version", Version::parse(&release.version).is_ok()),
        (
            "repo",
            address(&release.repo).as_deref() == Some(release.repo.as_str()),
        ),
        ("commit", hex(&release.commit, &[40, 64])),
        ("sha256", hex(&release.archive.sha256, &[64])),
    ]
    .into_iter()
    .find(|(_, right)| !right);
    if let Some((field, _)) = wrong {
        return Err(format!("its {DESCRIPTION} has a {field} that can't be one"));
    }
    if release.files.len() > MOST.files {
        return Err(format!("its {DESCRIPTION} lists over {} files", MOST.files));
    }
    Ok(release)
}

fn names_a_package(package: &str) -> bool {
    package.split_once(':').is_some_and(|(namespace, name)| {
        crate::scaffold::named(namespace) && crate::scaffold::named(name)
    })
}

fn named_safely(path: &str) -> bool {
    path.split('/')
        .all(|name| plain(name, "._@+-") && !name.starts_with('.'))
}

fn unpacked(archive: &[u8], into: &Path, most: Most) -> Result<BTreeMap<String, Digested>, String> {
    let unreadable = |error: std::io::Error| format!("its {ARCHIVE} can't be read: {error}");
    let mut held = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut left = most.bytes;
    let mut tar = Archive::new(GzDecoder::new(archive));
    for entry in tar.entries().map_err(unreadable)?.raw(true) {
        let mut entry = entry.map_err(unreadable)?;
        let path = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        if entry.header().entry_type() != EntryType::Regular {
            return Err(format!("it holds {path}, which isn't a plain file"));
        }
        if !named_safely(&path) {
            return Err(format!(
                "it holds {path}; a name there uses only letters, digits, and ._@+- and doesn't start with a dot"
            ));
        }
        let kind = Kind::of(&path).ok_or_else(|| not_a_file_of_one(&path))?;
        if !names.insert(path.to_ascii_lowercase()) {
            return Err(format!("it holds {path} twice"));
        }
        if held.len() == most.files {
            return Err(format!("it holds over {} files", most.files));
        }
        let mut bytes = Vec::new();
        entry
            .by_ref()
            .take(kind.most().min(left) + 1)
            .read_to_end(&mut bytes)
            .map_err(unreadable)?;
        let size = bytes.len() as u64;
        if size > kind.most() {
            return Err(format!("its {path} is over {} MB", kind.most() / MB));
        }
        left = left
            .checked_sub(size)
            .ok_or_else(|| format!("it unpacks to over {} MB", most.bytes / MB))?;
        write_new(into, &path, &bytes)?;
        held.insert(path, digested(&bytes));
    }
    Ok(held)
}

fn not_a_file_of_one(path: &str) -> String {
    format!("it holds {path}, which isn't a file an extension may have")
}

fn write_new(into: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let file = into.join(path);
    let failed = |error: std::io::Error| format!("writing {}: {error}", file.display());
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(failed)?;
    }
    std::fs::File::create_new(&file)
        .and_then(|mut made| made.write_all(bytes))
        .map_err(failed)
}

fn words(held: &BTreeMap<String, Digested>, into: &Path) -> Result<Held, String> {
    held.keys()
        .filter(|path| matches!(Kind::of(path), Some(Kind::Manifest | Kind::Wit)))
        .map(|path| {
            let file = into.join(path);
            std::fs::read(&file)
                .map(|bytes| (path.clone(), bytes))
                .map_err(|error| format!("{}: {error}", file.display()))
        })
        .collect()
}

fn text<'a>(files: &'a Held, path: &str) -> Result<&'a str, String> {
    let bytes = files.get(path).ok_or_else(|| format!("it has no {path}"))?;
    std::str::from_utf8(bytes).map_err(|_| format!("its {path} isn't text"))
}

pub fn manifest(files: &Held) -> Result<toml::Table, String> {
    text(files, MANIFEST)?
        .parse()
        .map_err(|error: toml::de::Error| {
            format!("its {MANIFEST} can't be read: {}", error.message())
        })
}

fn told(files: &Held) -> Result<Told, String> {
    let manifest = manifest(files)?;
    let mut wits = files
        .keys()
        .filter(|path| Kind::of(path) == Some(Kind::Wit));
    let (Some(wit), None) = (wits.next(), wits.next()) else {
        return Err("it needs exactly one file in wit/ beside its history".to_owned());
    };
    let declared = mozaic_witgen::declared(Path::new(wit), text(files, wit)?)
        .map_err(|error| format!("its WIT can't be read: {error:#}"))?;
    let uses = uses_in(&manifest)?;
    let optional: BTreeSet<String> = declared
        .optional
        .into_iter()
        .filter(|package| uses.contains_key(package))
        .collect();
    Ok(Told {
        package: declared.package,
        version: declared.version,
        uses,
        optional: optional.into_iter().collect(),
    })
}

fn uses_in(manifest: &toml::Table) -> Result<BTreeMap<String, String>, String> {
    manifest.get("uses").map_or_else(
        || Ok(BTreeMap::new()),
        |uses| {
            uses.clone().try_into().map_err(|_| {
                format!("its {MANIFEST}'s [uses] isn't a table of packages and ranges")
            })
        },
    )
}

fn only_its_engines(held: &BTreeMap<String, Digested>, words: &Held) -> Result<(), String> {
    let engines = engine_files(&manifest(words)?);
    held.keys()
        .filter(|path| Kind::of(path) == Some(Kind::Engine))
        .find(|path| !engines.contains(*path))
        .map_or(Ok(()), |path| Err(not_a_file_of_one(path)))
}

pub fn engine_files(manifest: &toml::Table) -> BTreeSet<String> {
    engines::rows(manifest)
        .iter()
        .map(|row| {
            row.file
                .split('/')
                .filter(|part| !part.is_empty() && *part != ".")
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

impl From<&Listed> for installed::File {
    fn from(Listed { path, digested }: &Listed) -> Self {
        installed::File {
            path: path.clone(),
            size: digested.size,
            sha256: digested.sha256.clone(),
        }
    }
}

pub fn holds_only(folder: &Path, files: &[installed::File]) -> Result<bool, String> {
    let listed: BTreeMap<String, Digested> = files
        .iter()
        .map(|installed::File { path, size, sha256 }| {
            let digested = Digested {
                size: *size,
                sha256: sha256.clone(),
            };
            (path.clone(), digested)
        })
        .collect();
    Ok(on_disk(folder, "")? == listed)
}

pub fn still_holds(folder: &Path, files: &[installed::File]) -> Result<(), String> {
    if holds_only(folder, files)? {
        Ok(())
    } else {
        Err(format!(
            "the files in {} changed after they were checked; run it again",
            folder.display()
        ))
    }
}

fn on_disk(root: &Path, inside: &str) -> Result<BTreeMap<String, Digested>, String> {
    let folder = root.join(inside);
    let failed = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(&folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        if entry.file_name() == FINDERS_OWN {
            continue;
        }
        let path = format!("{inside}{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type().map_err(failed)?;
        if kind.is_dir() {
            found.extend(on_disk(root, &format!("{path}/"))?);
        } else if kind.is_file() {
            let bytes = std::fs::read(entry.path()).map_err(failed)?;
            found.insert(path, digested(&bytes));
        } else {
            return Err(format!("{} isn't a plain file", entry.path().display()));
        }
    }
    Ok(found)
}

fn as_listed(release: &Release, held: &BTreeMap<String, Digested>) -> Result<(), String> {
    let mut left = held.clone();
    let stray = release
        .files
        .iter()
        .find(|file| left.remove(&file.path).as_ref() != Some(&file.digested))
        .map(|file| file.path.clone())
        .or_else(|| left.into_keys().next());
    stray.map_or(Ok(()), |path| {
        Err(format!("its {path} isn't the one its {DESCRIPTION} lists"))
    })
}

fn agrees(release: &Release, told: &Told) -> Result<(), String> {
    if release.package != told.package {
        return Err(format!(
            "its {DESCRIPTION} and its WIT don't name the same package"
        ));
    }
    if release.version != told.version {
        return Err(format!(
            "its {DESCRIPTION} and its WIT don't name the same version"
        ));
    }
    if release.uses != told.uses {
        return Err(format!(
            "its {DESCRIPTION} and its {MANIFEST} don't have the same [uses]"
        ));
    }
    let optional: BTreeSet<&String> = release.optional.iter().collect();
    if optional != told.optional.iter().collect() {
        return Err(format!(
            "its {DESCRIPTION} and its WIT don't have the same optional packages"
        ));
    }
    Ok(())
}

fn not_mozaics_own(builtins: &Path, package: &str) -> Result<(), String> {
    if package.starts_with(OWN) {
        return Err(format!("only what Mozaic ships is named {OWN}"));
    }
    let shipped =
        mozaic_witgen::extension_wit_dirs(builtins).map_err(|error| format!("{error:#}"))?;
    if crate::share::holds(&shipped, package)? {
        return Err(format!("Mozaic ships {package}"));
    }
    Ok(())
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
