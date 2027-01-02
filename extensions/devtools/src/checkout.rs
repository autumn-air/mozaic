use std::path::Path;

use crate::mozaic_devtools::{CoreChanges, Settings};
use crate::names::NOT_THE_WINDOW;

const NO_CHECKOUT: &str = "Set Checkout in devtools' Settings to your Mozaic checkout: Core changes says to change {name} there, and Mozaic isn't running from one";
const CHANGING: &str = "I'd like a change to Mozaic's {name} extension{why}\n\n{check} Make it in Mozaic's checkout at `{checkout}`, in `{folder}`, working in that folder, on a new branch of the checkout named `{branch}`, and keep the change about this one thing. Run tests only with `MOZAIC_BUILT` set to a folder outside the checkout, as in `MOZAIC_BUILT=/tmp/mozaic-built mozaic test {folder}`, since building into the checkout's own `target` reloads the Mozaic you're running in. Commit with a message that says what changed. Then tell me how to try it, in these words: {try} {ready} Ask me when you can't tell what I mean.";
const CHANGING_WINDOW: &str = "I'd like a change to Mozaic's window{why}\n\n{check} Make it in Mozaic's checkout at `{checkout}`, working in the window's code under `app/`, on a new branch of the checkout named `{branch}`, and keep the change about this one thing. Read `CLAUDE.md` there first and follow it, including building and testing in a worktree when Mozaic runs from that checkout. The window and the `mozaic` command line are yours to change; ask me before changing the daemon (`crates/mozaicd/src` outside `src/bin/mozaic/`), the host (`crates/mozaic-host/src`), or `wit/reactor.wit`, saying why, the smallest change, and the alternatives. Commit with a message that says what changed. Then tell me how to try it, the way the README and `CLAUDE.md` run the window. {ready} Ask me when you can't tell what I mean.";
pub const CHECK_FIRST: &str = "Before you change anything, check whether a setting, preset, or command already does this: `mozaic setting` lists every setting with what it takes, and you have `mozaic_settings` and `mozaic_change_setting`. If one does, tell me which setting and the value you'd set, recommend that, and ask me before you change it. If it's code, tell me when another installed extension is the better place for the change, recommend that, and ask me before you go on. If an extension in a store (`mozaic guide` lists them) already does the job, tell me and offer to add it with `mozaic ext add <repo>` instead. If you find nothing, say so and go ahead. When it's a new extension, or something new I'd see, such as a panel, an app, an Inbox line or a setting, ask me your questions first, then show an extension prototype before you write any code: a sketch whose `kind` is `extension-prototype`, which opens its real places on stand-in data (`mozaic guide recipes extension-prototype` has its shape). I'll comment on the places with threads; revise it from my comments, and build only when I press Build it.";
const ASKING_FIRST: &str = ". Ask me what it should do before you start.";
const READY: &str = "When I say the branch is ready, and not before: rebase it on `main`, run `/review-pr` (it's in the checkout), push the branch to my fork, never to `autumn-air/mozaic` (make the fork with `gh repo fork autumn-air/mozaic` if I have none), and open the pull request with `gh pr create --repo autumn-air/mozaic`, with the review in its description, as the Pull requests section of `CLAUDE.md` says (its Maintainer section wins if I'm the maintainer).";
const REBUILD: &str = "In Extensions, click Rebuild beside Mozaic's own extensions, under This checkout: Mozaic loads what changed a few seconds after the build finishes.";
const BUILD: &str = "Run `{build}` in `{checkout}`, or set Checkout in devtools' Settings to `{checkout}` and click Rebuild beside Mozaic's own extensions, under This checkout in Extensions: Mozaic loads what changed a few seconds after the build finishes.";

pub struct Checkout {
    pub root: String,
    pub folder: String,
    rebuilds: bool,
    window: bool,
}

fn expanded(folder: &str, home: &str) -> String {
    match folder.strip_prefix("~/") {
        Some(rest) if !home.is_empty() => format!("{home}/{rest}"),
        _ => folder.to_owned(),
    }
}

fn is_checkout(folder: &str) -> bool {
    !folder.is_empty() && Path::new(folder).join(".git").exists()
}

fn checkout_root(settings: &Settings, sdk: &str, home: &str) -> Option<(String, bool)> {
    let set = expanded(settings.checkout.trim(), home);
    [(set.as_str(), true), (sdk, false)]
        .into_iter()
        .find(|(folder, _)| is_checkout(folder))
        .map(|(root, rebuilds)| (root.to_owned(), rebuilds))
}

pub fn core_root(settings: &Settings, sdk: &str, home: &str) -> Option<String> {
    match settings.core_changes {
        CoreChanges::Copy => None,
        CoreChanges::Checkout => Some(
            checkout_root(settings, sdk, home)
                .map(|(root, _)| root)
                .unwrap_or_default(),
        ),
    }
}

pub fn core_checkout(
    settings: &Settings,
    sdk: &str,
    home: &str,
    name: &str,
) -> Result<Option<Checkout>, String> {
    if settings.core_changes == CoreChanges::Copy {
        return Ok(None);
    }
    let Some((root, rebuilds)) = checkout_root(settings, sdk, home) else {
        let core = Path::new(sdk).join("extensions").join(name).is_dir();
        return if core {
            Err(NO_CHECKOUT.replace("{name}", name))
        } else {
            Ok(None)
        };
    };
    let folder = format!("{root}/extensions/{name}");
    Ok(Path::new(&folder).is_dir().then_some(Checkout {
        root,
        folder,
        rebuilds,
        window: false,
    }))
}

pub fn window_checkout(settings: &Settings, sdk: &str, home: &str) -> Result<Checkout, String> {
    let found = match settings.core_changes {
        CoreChanges::Copy => None,
        CoreChanges::Checkout => checkout_root(settings, sdk, home),
    };
    let (root, rebuilds) = found.ok_or_else(|| NOT_THE_WINDOW.to_owned())?;
    Ok(Checkout {
        folder: root.clone(),
        root,
        rebuilds,
        window: true,
    })
}

fn branch_of(name: &str) -> String {
    format!("change-{name}")
}

pub fn changing(name: &str, asked: &str, checkout: &Checkout, build: &str) -> String {
    let why = format!(":\n\n{asked}");
    filled(name, &why, checkout, build)
}

pub fn changing_from_page(name: &str, checkout: &Checkout, build: &str) -> String {
    filled(name, ASKING_FIRST, checkout, build)
}

fn filled(name: &str, why: &str, checkout: &Checkout, build: &str) -> String {
    let tried = if checkout.rebuilds {
        REBUILD.to_owned()
    } else {
        BUILD.replace("{build}", build)
    };
    let template = if checkout.window {
        CHANGING_WINDOW
    } else {
        CHANGING
    };
    template
        .replace("{check}", CHECK_FIRST)
        .replace("{ready}", READY)
        .replace("{try}", &tried)
        .replace("{checkout}", &checkout.root)
        .replace("{folder}", &checkout.folder)
        .replace("{branch}", &branch_of(name))
        .replace("{name}", name)
        .replace("{why}", why)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::mozaic_devtools::DaemonBuild;

    #[test]
    fn the_check_first_paragraph_offers_a_store_extension_before_building() {
        assert!(CHECK_FIRST.contains("an extension in a store"));
        assert!(CHECK_FIRST.contains("`mozaic ext add <repo>`"));
    }

    fn settings(core_changes: CoreChanges, checkout: &str) -> Settings {
        Settings {
            checkout: checkout.to_owned(),
            build: "scripts/build-wasm".to_owned(),
            upstream: String::new(),
            core_changes,
            warm_builds: true,
            days_before_a_nudge: 7,
            check_for_updates: true,
            catch_up: true,
            catch_up_model: "sonnet".to_owned(),
            repair: true,
            daemon_build: DaemonBuild::Debug,
        }
    }

    fn folder(name: &str, git: bool, extensions: &[&str]) -> String {
        let root: PathBuf = std::env::temp_dir().join(format!("mozaic-core-changes-{name}"));
        drop(std::fs::remove_dir_all(&root));
        std::fs::create_dir_all(&root).unwrap();
        if git {
            std::fs::create_dir(root.join(".git")).unwrap();
        }
        for extension in extensions {
            std::fs::create_dir_all(root.join("extensions").join(extension)).unwrap();
        }
        root.to_str().unwrap().to_owned()
    }

    fn found(settings: &Settings, sdk: &str, name: &str) -> Option<(String, String, bool)> {
        core_checkout(settings, sdk, "/Users/me", name)
            .unwrap()
            .map(|checkout| (checkout.root, checkout.folder, checkout.rebuilds))
    }

    #[test]
    fn a_core_extension_is_changed_in_your_copy_unless_core_changes_says_the_checkout() {
        let checkout = folder("copy", true, &["git"]);
        assert!(found(&settings(CoreChanges::Copy, &checkout), &checkout, "git").is_none());
    }

    #[test]
    fn the_catalog_is_told_the_checkout_only_when_core_changes_says_the_checkout() {
        let set = folder("noted-set", true, &["git"]);
        let sdk = folder("noted-sdk", true, &["git"]);
        let shipped = folder("noted-shipped", false, &["git"]);
        let noted = |core_changes, checkout: &str, sdk: &str| {
            core_root(&settings(core_changes, checkout), sdk, "/Users/me")
        };
        assert_eq!(noted(CoreChanges::Copy, &set, &sdk), None);
        assert_eq!(noted(CoreChanges::Checkout, &set, &sdk), Some(set.clone()));
        assert_eq!(noted(CoreChanges::Checkout, "", &sdk), Some(sdk.clone()));
        assert_eq!(
            noted(CoreChanges::Checkout, "", &shipped),
            Some(String::new())
        );
    }

    #[test]
    fn the_checkout_is_your_checkout_setting_and_then_the_one_mozaic_runs_from() {
        let set = folder("set", true, &["git"]);
        let sdk = folder("sdk", true, &["git"]);
        assert_eq!(
            found(&settings(CoreChanges::Checkout, &set), &sdk, "git"),
            Some((set.clone(), format!("{set}/extensions/git"), true))
        );
        assert_eq!(
            found(&settings(CoreChanges::Checkout, ""), &sdk, "git"),
            Some((sdk.clone(), format!("{sdk}/extensions/git"), false))
        );
        let shipped = folder("shipped", false, &["git"]);
        assert_eq!(
            found(&settings(CoreChanges::Checkout, &shipped), &sdk, "git"),
            Some((sdk.clone(), format!("{sdk}/extensions/git"), false))
        );
    }

    #[test]
    fn with_no_checkout_a_core_extension_is_refused_and_your_own_goes_to_its_copy() {
        let shipped = folder("no-checkout", false, &["git"]);
        let refused = core_checkout(&settings(CoreChanges::Checkout, ""), &shipped, "", "git");
        assert_eq!(
            refused.err().as_deref(),
            Some(
                "Set Checkout in devtools' Settings to your Mozaic checkout: Core changes says to change git there, and Mozaic isn't running from one"
            )
        );
        assert!(found(&settings(CoreChanges::Checkout, ""), &shipped, "pr-watch").is_none());
        let checkout = folder("yours", true, &["git"]);
        assert!(
            found(
                &settings(CoreChanges::Checkout, &checkout),
                &checkout,
                "pr-watch"
            )
            .is_none()
        );
    }

    #[test]
    fn claude_is_asked_to_branch_in_the_checkout_test_outside_it_and_say_how_to_rebuild() {
        let checkout = Checkout {
            root: "/Users/me/source/mozaic".to_owned(),
            folder: "/Users/me/source/mozaic/extensions/git".to_owned(),
            rebuilds: true,
            window: false,
        };
        let asked = changing(
            "git",
            "> Show ahead counts",
            &checkout,
            "scripts/build-wasm",
        );
        assert_eq!(
            asked.replace(CHECK_FIRST, "{check}"),
            "I'd like a change to Mozaic's git extension:\n\n> Show ahead counts\n\n{check} Make it in Mozaic's checkout at `/Users/me/source/mozaic`, in `/Users/me/source/mozaic/extensions/git`, working in that folder, on a new branch of the checkout named `change-git`, and keep the change about this one thing. Run tests only with `MOZAIC_BUILT` set to a folder outside the checkout, as in `MOZAIC_BUILT=/tmp/mozaic-built mozaic test /Users/me/source/mozaic/extensions/git`, since building into the checkout's own `target` reloads the Mozaic you're running in. Commit with a message that says what changed. Then tell me how to try it, in these words: In Extensions, click Rebuild beside Mozaic's own extensions, under This checkout: Mozaic loads what changed a few seconds after the build finishes. When I say the branch is ready, and not before: rebase it on `main`, run `/review-pr` (it's in the checkout), push the branch to my fork, never to `autumn-air/mozaic` (make the fork with `gh repo fork autumn-air/mozaic` if I have none), and open the pull request with `gh pr create --repo autumn-air/mozaic`, with the review in its description, as the Pull requests section of `CLAUDE.md` says (its Maintainer section wins if I'm the maintainer). Ask me when you can't tell what I mean."
        );
        let from_mozaic = Checkout {
            rebuilds: false,
            ..checkout
        };
        assert!(
            changing("git", "> Show ahead counts", &from_mozaic, "scripts/build-wasm")
                .contains("in these words: Run `scripts/build-wasm` in `/Users/me/source/mozaic`, or set Checkout in devtools' Settings to `/Users/me/source/mozaic` and click Rebuild")
        );
    }

    #[test]
    fn every_prompt_checks_for_a_setting_first_and_asks_before_changing_anything() {
        let checkout = Checkout {
            root: "/Users/me/source/mozaic".to_owned(),
            folder: "/Users/me/source/mozaic/extensions/git".to_owned(),
            rebuilds: true,
            window: false,
        };
        let window = Checkout {
            root: checkout.root.clone(),
            folder: checkout.folder.clone(),
            rebuilds: true,
            window: true,
        };
        let copy = crate::feedback::changing("git", "> Show ahead counts");
        let prompts = [
            changing("git", "> x", &checkout, "scripts/build-wasm"),
            changing_from_page("git", &checkout, "scripts/build-wasm"),
            changing("window", "> x", &window, "scripts/build-wasm"),
            copy,
        ];
        for prompt in prompts {
            let check = prompt.find("`mozaic setting` lists every setting").unwrap();
            let make = prompt.find("Make it in").unwrap();
            assert!(check < make);
            assert!(prompt.contains("recommend that, and ask me before you change it"));
            assert!(prompt.contains("another installed extension is the better place"));
            assert!(prompt.contains("show an extension prototype before you write any code"));
            assert!(prompt.contains("build only when I press Build it"));
        }
    }

    #[test]
    fn the_page_asks_your_agent_what_to_change_then_to_branch_in_the_checkout() {
        let checkout = Checkout {
            root: "/Users/me/source/mozaic".to_owned(),
            folder: "/Users/me/source/mozaic/extensions/git".to_owned(),
            rebuilds: true,
            window: false,
        };
        let asked = changing_from_page("git", &checkout, "scripts/build-wasm");
        assert!(asked.replace(CHECK_FIRST, "{check}").starts_with(
            "I'd like a change to Mozaic's git extension. Ask me what it should do before you start.\n\n{check} Make it in Mozaic's checkout at `/Users/me/source/mozaic`, in `/Users/me/source/mozaic/extensions/git`"
        ));
        assert!(asked.contains("on a new branch of the checkout named `change-git`"));
        assert!(asked.contains("Commit with a message that says what changed. Then tell me"));
        assert!(asked.contains("`gh pr create --repo autumn-air/mozaic`, with the review"));
        assert!(!asked.contains("issues/"));
    }

    #[test]
    fn the_window_is_changed_at_the_checkouts_root_and_only_when_core_changes_says_the_checkout() {
        let root = folder("window", true, &["git"]);
        let at = |core_changes, set: &str| {
            window_checkout(&settings(core_changes, set), &root, "/Users/me")
        };
        let found = at(CoreChanges::Checkout, "").unwrap();
        assert_eq!(
            (found.root.as_str(), found.folder.as_str()),
            (root.as_str(), root.as_str())
        );
        assert_eq!(at(CoreChanges::Checkout, "/nowhere").unwrap().root, root);
        assert_eq!(
            at(CoreChanges::Copy, "").err().as_deref(),
            Some(NOT_THE_WINDOW)
        );
        let shipped = folder("window-shipped", false, &[]);
        let none = window_checkout(&settings(CoreChanges::Checkout, ""), &shipped, "");
        assert_eq!(none.err().as_deref(), Some(NOT_THE_WINDOW));
    }

    #[test]
    fn claude_changes_the_window_in_the_checkout_asks_before_the_daemon_and_ends_with_how_to_offer_it()
     {
        let checkout = Checkout {
            root: "/Users/me/source/mozaic".to_owned(),
            folder: "/Users/me/source/mozaic".to_owned(),
            rebuilds: true,
            window: true,
        };
        let asked = changing(
            "window",
            "> Make the rail narrower",
            &checkout,
            "scripts/build-wasm",
        );
        assert!(asked.replace(CHECK_FIRST, "{check}").starts_with(
            "I'd like a change to Mozaic's window:\n\n> Make the rail narrower\n\n{check} Make it in Mozaic's checkout at `/Users/me/source/mozaic`, working in the window's code under `app/`, on a new branch of the checkout named `change-window`"
        ));
        assert!(asked.contains("ask me before changing the daemon (`crates/mozaicd/src` outside `src/bin/mozaic/`), the host (`crates/mozaic-host/src`), or `wit/reactor.wit`"));
        assert!(asked.contains("run `/review-pr` (it's in the checkout), push the branch to my fork, never to `autumn-air/mozaic`"));
        assert!(asked.contains("`gh pr create --repo autumn-air/mozaic`, with the review"));
        assert!(!asked.contains("MOZAIC_BUILT"));
    }

    #[test]
    fn a_checkout_setting_under_your_home_is_found() {
        assert_eq!(
            expanded("~/source/mozaic", "/Users/me"),
            "/Users/me/source/mozaic"
        );
        assert_eq!(expanded("/opt/mozaic", "/Users/me"), "/opt/mozaic");
    }
}
