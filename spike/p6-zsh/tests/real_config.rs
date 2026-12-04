use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use p1_vt::keys::{Key, Mods};
use p1_vt::osc::Signal;
use p1_vt::session::Session;
use portable_pty::CommandBuilder;

const STARTUP: Duration = Duration::from_secs(40);
const ANSWER: Duration = Duration::from_secs(15);

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap())
}

fn integration_dir() -> String {
    concat!(env!("CARGO_MANIFEST_DIR"), "/shell/zsh").to_owned()
}

const PRIVATE_STATE: &[&str] = &[".zsh_history", ".z", ".zsh_sessions", ".bash_history", ".lesshst", ".viminfo", ".python_history", ".node_repl_history"];

fn throwaway_home(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/homes").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for entry in std::fs::read_dir(home()).unwrap().flatten() {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if PRIVATE_STATE.contains(&name.as_ref()) || name.starts_with(".zcompdump") {
            continue;
        }
        std::os::unix::fs::symlink(entry.path(), dir.join(&file_name)).unwrap();
    }
    dir
}

fn launchd_like_zsh(mozaic: bool, login: bool, fake_home: &Path) -> CommandBuilder {
    let mut command = CommandBuilder::new("/bin/zsh");
    command.env_clear();
    command.arg(if login { "-il" } else { "-i" });
    for key in ["USER", "LOGNAME", "TMPDIR"] {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }
    command.env("LANG", std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into()));
    command.env("SHELL", "/bin/zsh");
    command.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("HOME", fake_home);
    if mozaic {
        command.env("ZDOTDIR", integration_dir());
    }
    command.cwd(fake_home);
    command
}

fn wait_stable(session: &Session, quiet: Duration, timeout: Duration) {
    let deadline = Instant::now() + timeout;
    let mut last = session.screen();
    let mut since = Instant::now();
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
        let now = session.screen();
        if now != last {
            last = now;
            since = Instant::now();
        } else if since.elapsed() >= quiet && last.iter().any(|line| !line.is_empty()) {
            return;
        }
    }
    panic!("screen never settled:\n{}", session.screen().join("\n"));
}

struct Shell {
    session: Session,
    startup: Duration,
}

fn start(mozaic: bool, login: bool, fake_home: &Path) -> Shell {
    let started = Instant::now();
    let session = Session::spawn(launchd_like_zsh(mozaic, login, fake_home), 120, 40).unwrap();
    if mozaic {
        session.wait_until("first prompt", STARTUP, |s| s.count(&Signal::InputStart) > 0).unwrap();
    }
    wait_stable(&session, Duration::from_millis(800), STARTUP);
    let startup = started.elapsed() - Duration::from_millis(800);
    Shell { session, startup }
}

fn answer(session: &Session, key: &str, expression: &str) -> String {
    let marker = format!("{key}=");
    session.type_text(&format!("print -r -- \"{marker}{expression}\"")).unwrap();
    session.key(Key::Enter, Mods::NONE).unwrap();
    session
        .wait_until(key, ANSWER, |s| s.screen().iter().any(|line| line.starts_with(&marker)))
        .unwrap();
    wait_stable(session, Duration::from_millis(300), ANSWER);
    let screen = session.screen();
    let line = screen.iter().rev().find(|line| line.starts_with(&marker)).unwrap();
    session.type_text("clear").unwrap();
    session.key(Key::Enter, Mods::NONE).unwrap();
    wait_stable(session, Duration::from_millis(300), ANSWER);
    line[marker.len()..].trim().to_owned()
}

fn prompt_after_marker(session: &Session) -> Vec<String> {
    session.type_text("print -r -- MZQ_READY").unwrap();
    session.key(Key::Enter, Mods::NONE).unwrap();
    session.wait_until("ready marker", ANSWER, |s| s.screen().iter().any(|line| line == "MZQ_READY")).unwrap();
    wait_stable(session, Duration::from_millis(300), ANSWER);
    let screen = session.screen();
    let at = screen.iter().position(|line| line == "MZQ_READY").unwrap();
    screen[at + 1..].iter().filter(|line| !line.is_empty()).cloned().collect()
}

const QUERIES: &[(&str, &str)] = &[
    ("MZQ_ALIASES", "$(alias | wc -l | tr -d ' ') $(alias | shasum | cut -c1-12)"),
    ("MZQ_FUNCTIONS", "$(print -l ${(k)functions:#__mz*} | sort | shasum | cut -c1-12)"),
    ("MZQ_PATH", "$(print -r -- $PATH | shasum | cut -c1-12)"),
    ("MZQ_OPTIONS", "$(setopt | shasum | cut -c1-12)"),
    ("MZQ_BINDKEYS", "$(bindkey | wc -l | tr -d ' ')"),
    ("MZQ_THEME", "$ZSH_THEME plugins=${#plugins}"),
    ("MZQ_ZDOTDIR", "${ZDOTDIR-unset}"),
    ("MZQ_HISTFILE", "$HISTFILE"),
    ("MZQ_USER_HOOKS", "${#${(@)precmd_functions:#__mz*}} $(print -l -- ${(@)precmd_functions:#__mz*} | shasum | cut -c1-8) / ${#${(@)preexec_functions:#__mz*}} $(print -l -- ${(@)preexec_functions:#__mz*} | shasum | cut -c1-8)"),
    ("MZQ_ENV", "$(env | grep -v '^_=' | grep -vi '^OLDPWD=' | sort | shasum | cut -c1-12)"),
];

fn compare_with_control(login: bool) {
    let kind = if login { "login" } else { "interactive" };
    let fake_home = throwaway_home(kind);
    let control = start(false, login, &fake_home);
    let mozaic = start(true, login, &fake_home);
    println!("{kind}: startup {:?} plain, {:?} with Mozaic", control.startup, mozaic.startup);

    let control_prompt = prompt_after_marker(&control.session);
    let mozaic_prompt = prompt_after_marker(&mozaic.session);
    assert_eq!(mozaic_prompt, control_prompt, "the prompt should look exactly like the plain shell's");
    println!("{kind}: prompt {control_prompt:?}");

    let mut differences = Vec::new();
    for (key, expression) in QUERIES {
        let plain = answer(&control.session, key, expression);
        let with_mozaic = answer(&mozaic.session, key, expression);
        let same = plain == with_mozaic;
        println!("{kind}: {} {key}: {plain} | {with_mozaic}", if same { "same" } else { "DIFF" });
        if !same {
            differences.push(*key);
        }
    }
    assert!(differences.is_empty(), "{kind}: Mozaic changed {differences:?}");
}

#[test]
fn a_login_shell_with_mozaic_matches_the_plain_login_shell() {
    compare_with_control(true);
}

#[test]
fn an_interactive_shell_with_mozaic_matches_the_plain_interactive_shell() {
    compare_with_control(false);
}

#[test]
fn marks_work_on_top_of_the_real_config() {
    let shell = start(true, true, &throwaway_home("marks"));
    let s = &shell.session;

    let echo = s.run("echo hi").unwrap();
    assert_eq!((echo.command.as_deref(), echo.exit), (Some("echo hi"), Some(0)));
    assert_eq!(s.output(&echo), vec!["hi"]);

    assert_eq!(s.run("false").unwrap().exit, Some(1));
    assert_eq!(s.run("sh -c 'exit 7'").unwrap().exit, Some(7));

    s.run("cd /usr").unwrap();
    assert_eq!(s.run("pwd").unwrap().cwd.as_deref(), Some("/usr"));

    let seq = s.run("seq 1 60").unwrap();
    assert_eq!(s.output(&seq).len(), 60);

    let prompt_lines: Vec<String> = s.marks().iter().filter(|m| m.signal == Signal::PromptStart).map(|m| s.line_text(m.line)).collect();
    let first = &prompt_lines[0];
    assert!(prompt_lines.iter().all(|line| line == first), "prompt marks should all sit on the prompt's first line: {prompt_lines:?}");
    println!("marks: {} prompts, all marked on {:?}", prompt_lines.len(), first.chars().take(40).collect::<String>());

    let nested = answer(s, "MZQ_NESTED", "$(zsh -ic 'print -r -- ${ZDOTDIR-unset}' 2>/dev/null | tail -1)");
    assert_eq!(nested, "unset", "a nested zsh should load the user's own config, not Mozaic's");
}

#[test]
fn tests_never_touch_the_real_history_or_z_files() {
    let modified = |name: &str| std::fs::metadata(home().join(name)).and_then(|m| m.modified()).ok();
    let before = (modified(".zsh_history"), modified(".z"));
    let fake_home = throwaway_home("history");
    let shell = start(true, true, &fake_home);
    shell.session.run("echo mozaic-history-probe").unwrap();
    shell.session.run("cd /usr").unwrap();
    shell.session.run("pwd").unwrap();
    wait_stable(&shell.session, Duration::from_millis(500), ANSWER);
    drop(shell);
    assert_eq!(before, (modified(".zsh_history"), modified(".z")), "the real ~/.zsh_history or ~/.z changed");
    let history = std::fs::read_to_string(fake_home.join(".zsh_history")).unwrap_or_default();
    assert!(history.contains("mozaic-history-probe"), "the throwaway HOME should have received the history");
}
