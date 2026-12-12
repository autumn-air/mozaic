use mozaic_reactor::{Command, Process};

use crate::mozaic_containers::Runtime;

const MODULES: &str = "node_modules/";
const HOME: &str = "/opt/mozaic";
const APPLE_HOME: &str = "$HOME/Library/Application Support/Mozaic/containers";
const VOLUME: &str = "mozaic-agents:/opt/mozaic";
const IMAGE: &str = "node:22-slim";

const INSTALL: &str = r#"exec 2>&1
set -e
dir="/opt/mozaic/adapters/$1@$2"
if [ ! -f "$dir/$3" ]; then
  mkdir -p "$dir"
  echo '{"private":true}' > "$dir/package.json"
  npm install --silent --no-audit --no-fund --prefix "$dir" "$1@$2"
fi
mkdir -p /opt/mozaic/bin
[ -x /opt/mozaic/node ] || cp /usr/local/bin/node /opt/mozaic/node
for bin in "$dir"/node_modules/.bin/* "$dir"/node_modules/@*/*-linux-*/* "$dir"/node_modules/*-linux-*/*; do
  if [ -f "$bin" ] && [ -x "$bin" ]; then
    ln -sf "$(readlink -f "$bin")" "/opt/mozaic/bin/$(basename "$bin")"
  fi
done
"#;

pub fn program(runtime: Runtime) -> &'static str {
    match runtime {
        Runtime::Docker => "docker",
        Runtime::Apple => "container",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub package: String,
    pub version: String,
    pub entry: String,
}

pub fn adapter(args: &[String], version: Option<&str>) -> Option<Adapter> {
    let path = args.iter().find(|arg| arg.contains(MODULES))?;
    let entry = &path[path.find(MODULES)?..];
    let mut names = entry[MODULES.len()..].split('/');
    let first = names.next()?;
    let package = if first.starts_with('@') {
        format!("{first}/{}", names.next()?)
    } else {
        first.to_owned()
    };
    Some(Adapter {
        package,
        version: version?.to_owned(),
        entry: entry.to_owned(),
    })
}

fn installing(adapter: &Adapter, volume: &str, image: &str) -> Vec<String> {
    [
        "run",
        "--rm",
        "-v",
        volume,
        image,
        "sh",
        "-c",
        INSTALL,
        "sh",
        &adapter.package,
        &adapter.version,
        &adapter.entry,
    ]
    .map(str::to_owned)
    .to_vec()
}

pub fn running(adapter: &Adapter, container: &str, cwd: &str) -> Vec<String> {
    vec![
        "exec".into(),
        "-i".into(),
        "-w".into(),
        cwd.into(),
        container.into(),
        format!("{HOME}/node"),
        format!(
            "{HOME}/adapters/{}@{}/{}",
            adapter.package, adapter.version, adapter.entry
        ),
    ]
}

fn installing_in_apple(adapter: &Adapter) -> Vec<String> {
    let script = format!(
        "home=\"{APPLE_HOME}\"; mkdir -p \"$home\"; exec container run --rm -v \"$home:{HOME}\" \"$@\""
    );
    let mut args = vec!["-c".to_owned(), script, "sh".to_owned()];
    args.extend(installing(adapter, VOLUME, IMAGE).split_off(4));
    args
}

pub async fn install(runtime: Runtime, adapter: &Adapter, cwd: &str) -> Result<(), String> {
    let (program, args) = match runtime {
        Runtime::Docker => (program(runtime), installing(adapter, VOLUME, IMAGE)),
        Runtime::Apple => ("/bin/sh", installing_in_apple(adapter)),
    };
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = Process::run(&Command::new(program, &args, cwd)).await;
    if output.succeeded() {
        return Ok(());
    }
    Err(format!(
        "installing {}@{} for the container failed: {}",
        adapter.package,
        adapter.version,
        output.tail(3)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claude() -> Adapter {
        adapter(
            &["/cache/adapters/0.98.0-bundled/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js".to_owned()],
            Some("0.98.0"),
        )
        .unwrap()
    }

    #[test]
    fn a_node_adapter_is_the_package_and_entry_its_path_names() {
        assert_eq!(
            claude(),
            Adapter {
                package: "@agentclientprotocol/claude-agent-acp".into(),
                version: "0.98.0".into(),
                entry: "node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js".into(),
            }
        );
        assert_eq!(
            adapter(
                &["/x/node_modules/plain-acp/index.js".to_owned()],
                Some("1.0.0")
            )
            .map(|adapter| adapter.package),
            Some("plain-acp".into())
        );
        assert_eq!(adapter(&["/usr/bin/agent".to_owned()], Some("1")), None);
        assert_eq!(adapter(&[claude().entry], None), None);
    }

    #[test]
    fn in_apples_container_it_installs_into_a_mac_folder_mounted_at_the_shared_path() {
        let args = installing_in_apple(&claude());
        assert_eq!(args[0], "-c");
        assert!(args[1].contains("exec container run --rm -v \"$home:/opt/mozaic\" \"$@\""));
        assert!(args[1].contains("Library/Application Support/Mozaic/containers"));
        assert_eq!(args[2..5], ["sh", "node:22-slim", "sh"]);
        assert_eq!(args[args.len() - 1], claude().entry);
        assert_eq!(program(Runtime::Apple), "container");
    }

    #[test]
    fn it_installs_into_the_shared_volume_and_runs_in_the_terminal_container() {
        let installed = installing(&claude(), "mozaic-agents:/opt/mozaic", "node:22-slim");
        assert_eq!(
            installed[..5],
            [
                "run",
                "--rm",
                "-v",
                "mozaic-agents:/opt/mozaic",
                "node:22-slim"
            ]
        );
        assert_eq!(
            installed[9..],
            [
                "@agentclientprotocol/claude-agent-acp",
                "0.98.0",
                "node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"
            ]
        );
        assert_eq!(
            running(&claude(), "mozaic-app-1a2b3c4d", "/work/app"),
            [
                "exec",
                "-i",
                "-w",
                "/work/app",
                "mozaic-app-1a2b3c4d",
                "/opt/mozaic/node",
                "/opt/mozaic/adapters/@agentclientprotocol/claude-agent-acp@0.98.0/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js"
            ]
        );
    }
}
