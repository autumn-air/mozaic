use std::path::Path;
use std::process::{Command, ExitCode};

use mozaicd::Paths;

use crate::git;

pub const FEEDBACK: &str = "mozaic.feedback";
const REPO: &str = "autumn-air/mozaic";
const WINDOW: &str = "window";
const TITLE_CHARS: usize = 72;

#[derive(Debug, PartialEq, Eq)]
pub enum How {
    Customized,
    Linked,
    Yours,
}

#[derive(Debug, PartialEq, Eq)]
pub struct YourExtension {
    pub name: String,
    pub how: How,
}

pub struct About {
    pub version: String,
    pub system: String,
    pub arch: String,
    pub extensions: Vec<YourExtension>,
}

struct Asked<'a> {
    text: &'a str,
    about: Option<&'a str>,
    changing: bool,
}

fn asked(args: &[String]) -> Option<Asked<'_>> {
    let (text, mut rest) = args.split_first()?;
    let mut asked = Asked {
        text,
        about: None,
        changing: false,
    };
    while let Some((flag, after)) = rest.split_first() {
        rest = match (flag.as_str(), after) {
            ("--about", [about, after @ ..]) => {
                asked.about = Some(about);
                after
            }
            ("--changing", after) => {
                asked.changing = true;
                after
            }
            _ => return None,
        };
    }
    Some(asked)
}

fn changing(paths: &Paths, about: Option<&str>) -> Result<std::path::PathBuf, String> {
    let name = about.ok_or("--changing needs --about, the extension you're changing")?;
    let copy = paths.your_extensions().join(name);
    if copy.join(".git").is_dir() {
        Ok(copy)
    } else {
        Err(format!(
            "you have no copy of {name} to change; mozaic ext customize {name} makes one"
        ))
    }
}

pub fn feedback(args: &[String]) -> Result<ExitCode, String> {
    let Asked {
        text,
        about,
        changing: is_changing,
    } = asked(args).ok_or_else(|| crate::USAGE.to_owned())?;
    let Some(title) = title(text) else {
        return Err("say what happened, or what you'd like".to_owned());
    };
    let paths = Paths::from_env().map_err(|error| format!("{error:#}"))?;
    let copy = is_changing.then(|| changing(&paths, about)).transpose()?;
    let extensions = your_extensions(&paths.your_extensions(), &paths.sdk.join("extensions"));
    let about_mozaic = About {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        system: system(),
        arch: arch(std::env::consts::ARCH).to_owned(),
        extensions,
    };
    let body = body(text, about, &about_mozaic);
    let upstream = std::env::var("MOZAIC_UPSTREAM").ok();
    let output = Command::new("gh")
        .args(["issue", "create", "--repo", &repo(upstream.as_deref())])
        .args(["--title", &title, "--body", &body])
        .output()
        .map_err(|error| crate::doctor::unran("gh issue create", &error))?;
    let said = String::from_utf8_lossy(&output.stdout);
    match said.lines().last() {
        Some(url) if output.status.success() => {
            let url = url.trim();
            if let Some(copy) = copy {
                git::run(&copy, &["config", "--add", FEEDBACK, url])?;
            }
            println!("{url}");
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(format!(
            "gh issue create: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
    }
}

pub fn title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= TITLE_CHARS {
        return Some(line.to_owned());
    }
    let cut: String = line.chars().take(TITLE_CHARS - 1).collect();
    let words = cut
        .rsplit_once(' ')
        .map_or(cut.as_str(), |(words, _)| words);
    Some(format!("{}…", words.trim_end()))
}

fn named(extension: &YourExtension) -> String {
    match extension.how {
        How::Customized => format!("{} (customized)", extension.name),
        How::Linked => format!("{} (linked)", extension.name),
        How::Yours => extension.name.clone(),
    }
}

fn about_line(about: &str, extensions: &[YourExtension]) -> String {
    if about == WINDOW {
        return "Mozaic's window".to_owned();
    }
    extensions
        .iter()
        .find(|extension| extension.name == about)
        .map_or_else(|| about.to_owned(), named)
}

pub fn body(text: &str, about: Option<&str>, mozaic: &About) -> String {
    let yours = if mozaic.extensions.is_empty() {
        "none".to_owned()
    } else {
        let names: Vec<String> = mozaic.extensions.iter().map(named).collect();
        names.join(", ")
    };
    let mut lines = vec![text.trim().to_owned(), String::new(), "---".to_owned()];
    if let Some(about) = about {
        lines.push(format!("About: {}", about_line(about, &mozaic.extensions)));
    }
    lines.push(format!(
        "Mozaic {} · macOS {} ({})",
        mozaic.version, mozaic.system, mozaic.arch
    ));
    lines.push(format!("Your extensions: {yours}"));
    lines.join("\n")
}

pub fn repo(upstream: Option<&str>) -> String {
    let Some(url) = upstream.map(str::trim).filter(|url| !url.is_empty()) else {
        return REPO.to_owned();
    };
    let path = [
        "https://github.com/",
        "ssh://git@github.com/",
        "git@github.com:",
    ]
    .iter()
    .find_map(|prefix| url.strip_prefix(prefix))
    .unwrap_or(url);
    path.trim_end_matches('/')
        .trim_end_matches(".git")
        .to_owned()
}

fn system() -> String {
    Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn arch(arch: &str) -> &str {
    if arch == "aarch64" { "arm64" } else { arch }
}

fn is_extension(folder: &Path) -> bool {
    folder.join("mozaic.toml").is_file()
}

pub fn your_extensions(yours: &Path, shipped: &Path) -> Vec<YourExtension> {
    let Ok(entries) = std::fs::read_dir(yours) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.') && is_extension(&yours.join(name)))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let here = yours.join(&name);
            let how = if here.is_symlink() {
                How::Linked
            } else if is_extension(&shipped.join(&name)) {
                How::Customized
            } else {
                How::Yours
            };
            YourExtension { name, how }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(extensions: Vec<YourExtension>) -> About {
        About {
            version: "0.1.0".to_owned(),
            system: "26.5.2".to_owned(),
            arch: "arm64".to_owned(),
            extensions,
        }
    }

    #[test]
    fn an_issue_holds_what_you_wrote_what_its_about_and_your_mozaic() {
        let yours = vec![
            YourExtension {
                name: "git".to_owned(),
                how: How::Customized,
            },
            YourExtension {
                name: "pr-watch".to_owned(),
                how: How::Yours,
            },
        ];
        assert_eq!(
            body(
                " Branches should show ahead and behind \n",
                Some("git"),
                &about(yours)
            ),
            "Branches should show ahead and behind\n\n---\nAbout: git (customized)\nMozaic 0.1.0 · macOS 26.5.2 (arm64)\nYour extensions: git (customized), pr-watch"
        );
        assert_eq!(
            body("The rail is too wide", Some("window"), &about(Vec::new())),
            "The rail is too wide\n\n---\nAbout: Mozaic's window\nMozaic 0.1.0 · macOS 26.5.2 (arm64)\nYour extensions: none"
        );
        assert_eq!(
            body("Hi", None, &about(Vec::new())),
            "Hi\n\n---\nMozaic 0.1.0 · macOS 26.5.2 (arm64)\nYour extensions: none"
        );
    }

    #[test]
    fn an_issues_title_is_its_first_line_cut_short() {
        assert_eq!(
            title("\n  Make tabs wider\nThey're cramped"),
            Some("Make tabs wider".to_owned())
        );
        assert_eq!(title("  \n "), None);
        let long = "word ".repeat(30);
        let cut = title(&long).unwrap();
        assert_eq!(cut, format!("{}…", ["word"; 14].join(" ")));
        assert_eq!(title(&"x".repeat(80)).unwrap().chars().count(), TITLE_CHARS);
    }

    #[test]
    fn feedback_goes_to_the_repository_offers_go_to() {
        assert_eq!(repo(None), "autumn-air/mozaic");
        assert_eq!(repo(Some("")), "autumn-air/mozaic");
        assert_eq!(repo(Some("https://github.com/me/mozaic.git")), "me/mozaic");
        assert_eq!(repo(Some("git@github.com:me/mozaic.git")), "me/mozaic");
        assert_eq!(repo(Some("https://github.com/me/mozaic/")), "me/mozaic");
    }

    #[test]
    fn your_extensions_say_which_are_copies_links_or_your_own() {
        let root = tempfile::tempdir().unwrap();
        let (yours, shipped, elsewhere) = (
            root.path().join("yours"),
            root.path().join("shipped"),
            root.path().join("elsewhere"),
        );
        for folder in [
            yours.join("git"),
            yours.join("pr-watch"),
            yours.join(".hidden"),
            shipped.join("git"),
            elsewhere.join("linked"),
        ] {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("mozaic.toml"), "").unwrap();
        }
        std::fs::create_dir_all(yours.join("target")).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("linked"), yours.join("linked")).unwrap();
        let named = |name: &str, how| YourExtension {
            name: name.to_owned(),
            how,
        };
        assert_eq!(
            your_extensions(&yours, &shipped),
            vec![
                named("git", How::Customized),
                named("linked", How::Linked),
                named("pr-watch", How::Yours),
            ]
        );
        assert_eq!(
            your_extensions(&root.path().join("none"), &shipped),
            Vec::new()
        );
    }
}
