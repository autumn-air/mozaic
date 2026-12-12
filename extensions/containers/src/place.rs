use std::path::{Path, PathBuf};

use mozaic_pty::Launch;
use serde_json::Value;

use crate::mozaic_containers::{Runtime, Settings};

const ENTER_DOCKER: &str = include_str!("enter.sh");
const ENTER_APPLE: &str = include_str!("enter-apple.sh");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Container {
    pub runtime: Runtime,
    pub name: String,
    pub folder: PathBuf,
    pub cwd: PathBuf,
    pub image: String,
    pub dockerfile: Option<(PathBuf, PathBuf)>,
    pub ports: Vec<String>,
    pub user: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Devcontainer {
    image: Option<String>,
    dockerfile: Option<(PathBuf, PathBuf)>,
    ports: Vec<String>,
    user: Option<String>,
    compose: bool,
}

pub fn for_cwd(settings: &Settings, cwd: &Path) -> Option<Container> {
    let (runtime, folder) = [
        (Runtime::Docker, &settings.folders),
        (Runtime::Apple, &settings.apple_folders),
    ]
    .into_iter()
    .flat_map(|(runtime, folders)| {
        folders
            .iter()
            .map(PathBuf::from)
            .filter(|folder| cwd.starts_with(folder))
            .map(move |folder| (runtime, folder))
    })
    .max_by_key(|(_, folder)| folder.components().count())?;
    let dev = devcontainer(&folder);
    let note = dev.compose.then(|| {
        format!(
            "This folder's devcontainer uses Docker Compose, which Mozaic doesn't start yet, so it runs {} instead.",
            settings.image
        )
    });
    Some(Container {
        runtime,
        name: name_of(&folder),
        cwd: cwd.to_owned(),
        image: dev.image.unwrap_or_else(|| settings.image.clone()),
        dockerfile: dev.dockerfile,
        ports: settings.ports.iter().cloned().chain(dev.ports).collect(),
        user: dev.user,
        note,
        folder,
    })
}

impl Container {
    pub fn env(&self, rebuild: bool) -> Vec<(&'static str, String)> {
        let mut env = vec![
            ("MOZAIC_CONTAINER_NAME", self.name.clone()),
            ("MOZAIC_CONTAINER_FOLDER", self.folder.display().to_string()),
            ("MOZAIC_CONTAINER_CWD", self.cwd.display().to_string()),
            ("MOZAIC_CONTAINER_IMAGE", self.image.clone()),
            ("MOZAIC_CONTAINER_PORTS", self.ports.join(" ")),
        ];
        if let Some((dockerfile, context)) = &self.dockerfile {
            env.push((
                "MOZAIC_CONTAINER_DOCKERFILE",
                dockerfile.display().to_string(),
            ));
            env.push(("MOZAIC_CONTAINER_CONTEXT", context.display().to_string()));
        }
        if let Some(user) = &self.user {
            env.push(("MOZAIC_CONTAINER_USER", user.clone()));
        }
        if let Some(note) = &self.note {
            env.push(("MOZAIC_CONTAINER_NOTE", note.clone()));
        }
        if rebuild {
            env.push(("MOZAIC_CONTAINER_REBUILD", "1".into()));
        }
        env
    }

    pub fn shell(&self) -> String {
        let prefix = match self.runtime {
            Runtime::Docker => "docker",
            Runtime::Apple => "apple",
        };
        format!("{prefix}:{}", self.name)
    }

    pub fn launch(&self, rebuild: bool) -> Launch {
        let enter = match self.runtime {
            Runtime::Docker => ENTER_DOCKER,
            Runtime::Apple => ENTER_APPLE,
        };
        Launch {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), enter.into(), "enter".into()],
            env: self
                .env(rebuild)
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
            shell: self.shell(),
        }
    }
}

pub fn within(folder: &str, path: &str) -> bool {
    Path::new(path).starts_with(folder)
}

fn name_of(folder: &Path) -> String {
    let base: String = folder
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let hash = folder
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    format!(
        "mozaic-{}-{:08x}",
        base.trim_matches('-'),
        hash & 0xffff_ffff
    )
}

fn devcontainer(folder: &Path) -> Devcontainer {
    [
        folder.join(".devcontainer/devcontainer.json"),
        folder.join(".devcontainer.json"),
    ]
    .into_iter()
    .find_map(|path| {
        let text = std::fs::read_to_string(&path).ok()?;
        let value = serde_json::from_str::<Value>(&without_comments(&text)).ok()?;
        Some(described(&value, path.parent().unwrap_or(folder)))
    })
    .unwrap_or_default()
}

fn described(value: &Value, dir: &Path) -> Devcontainer {
    let dockerfile = value["build"]["dockerfile"]
        .as_str()
        .or_else(|| value["dockerFile"].as_str())
        .map(|dockerfile| {
            let context = value["build"]["context"].as_str().unwrap_or(".");
            (dir.join(dockerfile), dir.join(context))
        });
    Devcontainer {
        image: value["image"].as_str().map(str::to_owned),
        dockerfile,
        ports: value["forwardPorts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|port| match port {
                Value::Number(number) => Some(number.to_string()),
                Value::String(text) if text.parse::<u16>().is_ok() => Some(text.clone()),
                _ => None,
            })
            .collect(),
        user: value["remoteUser"]
            .as_str()
            .or_else(|| value["containerUser"].as_str())
            .map(str::to_owned),
        compose: value.get("dockerComposeFile").is_some(),
    }
}

fn without_comments(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            kept.push(c);
            if c == '\\' {
                kept.extend(chars.next());
            } else if c == '"' {
                quoted = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('/', Some('/')) => while chars.next_if(|next| *next != '\n').is_some() {},
            ('/', Some('*')) => {
                chars.next();
                let mut last = ' ';
                for next in chars.by_ref() {
                    if last == '*' && next == '/' {
                        break;
                    }
                    last = next;
                }
            }
            _ => {
                quoted = c == '"';
                kept.push(c);
            }
        }
    }
    without_trailing_commas(&kept)
}

fn without_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut kept = String::with_capacity(text.len());
    let mut quoted = false;
    let mut escaped = false;
    for (at, &c) in chars.iter().enumerate() {
        if quoted {
            quoted = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else if c == '"' {
            quoted = true;
        } else if c == ','
            && matches!(
                chars[at + 1..].iter().find(|next| !next.is_whitespace()),
                Some('}' | ']')
            )
        {
            continue;
        }
        kept.push(c);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn docker(folders: &[&str]) -> Settings {
        Settings {
            folders: folders.iter().map(|folder| (*folder).to_owned()).collect(),
            apple_folders: Vec::new(),
            image: "base:zsh".into(),
            ports: vec!["3000".into()],
            show_chip: true,
            show_servers: true,
            stop_after: 0,
        }
    }

    #[test]
    fn a_terminal_runs_in_the_container_of_the_deepest_folder_it_is_in() {
        let settings = docker(&["/work", "/work/app", "/elsewhere"]);
        let container = for_cwd(&settings, Path::new("/work/app/src")).unwrap();
        assert_eq!(container.folder, Path::new("/work/app"));
        assert_eq!(container.cwd, Path::new("/work/app/src"));
        assert_eq!(container.image, "base:zsh");
        assert_eq!(container.ports, ["3000"]);
        assert!(
            container.name.starts_with("mozaic-app-"),
            "{}",
            container.name
        );
        assert_eq!(container.shell(), format!("docker:{}", container.name));
        let launch = container.launch(true);
        assert_eq!(launch.program, "/bin/sh");
        assert_eq!(launch.args[0], "-c");
        assert_eq!(launch.shell, container.shell());
        assert!(
            launch
                .env
                .contains(&("MOZAIC_CONTAINER_REBUILD".to_owned(), "1".to_owned()))
        );
        assert_eq!(for_cwd(&settings, Path::new("/workshop")), None);
        assert_eq!(for_cwd(&docker(&[]), Path::new("/work")), None);
    }

    #[test]
    fn a_folder_in_the_apple_list_runs_in_apples_container_and_the_deepest_folder_wins() {
        let settings = Settings {
            apple_folders: vec!["/work/app".into()],
            ..docker(&["/work", "/other"])
        };
        let apple = for_cwd(&settings, Path::new("/work/app/src")).unwrap();
        assert_eq!(apple.runtime, Runtime::Apple);
        assert_eq!(apple.shell(), format!("apple:{}", apple.name));
        assert!(apple.launch(false).args[1].contains("container system"));
        let docker = for_cwd(&settings, Path::new("/work/lib")).unwrap();
        assert_eq!(docker.runtime, Runtime::Docker);
        assert_eq!(docker.shell(), format!("docker:{}", docker.name));
        assert_eq!(for_cwd(&settings, Path::new("/nowhere")), None);
    }

    #[test]
    fn each_folder_gets_its_own_container_name() {
        assert_ne!(
            name_of(Path::new("/a/My App")),
            name_of(Path::new("/b/My App"))
        );
        assert!(name_of(Path::new("/a/My App")).starts_with("mozaic-my-app-"));
    }

    #[test]
    fn a_devcontainer_with_comments_chooses_the_image_ports_and_user() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::create_dir(folder.path().join(".devcontainer")).unwrap();
        std::fs::write(
            folder.path().join(".devcontainer/devcontainer.json"),
            r#"{
              // The dev image
              "image": "node:22", /* not "this" */
              "forwardPorts": [5173, "8080", "db:5432",],
              "remoteUser": "node",
              "name": "a // b",
            }"#,
        )
        .unwrap();
        let container =
            for_cwd(&docker(&[folder.path().to_str().unwrap()]), folder.path()).unwrap();
        assert_eq!(container.image, "node:22");
        assert_eq!(container.ports, ["3000", "5173", "8080"]);
        assert_eq!(container.user.as_deref(), Some("node"));
        assert_eq!(container.note, None);
    }

    #[test]
    fn a_devcontainer_can_build_from_a_dockerfile_or_name_compose_which_falls_back() {
        let dir = Path::new("/p/.devcontainer");
        let built = described(
            &serde_json::json!({"build": {"dockerfile": "Dockerfile", "context": ".."}}),
            dir,
        );
        assert_eq!(
            built.dockerfile,
            Some((dir.join("Dockerfile"), dir.join("..")))
        );
        let composed = described(
            &serde_json::json!({"dockerComposeFile": "compose.yml"}),
            dir,
        );
        assert!(composed.compose);
        assert_eq!(composed.image, None);
    }

    #[test]
    fn comments_and_trailing_commas_go_but_strings_keep_theirs() {
        assert_eq!(
            without_comments("{\"a\": \"//x\", // y\n \"b\": [1, 2,], /* z */ }"),
            "{\"a\": \"//x\", \n \"b\": [1, 2]  }"
        );
    }
}
