use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::mozaic_scratch::{
    Fold, OpenReply, RecentScratch, Scratch, ScratchChosen, ScratchClosed, ScratchDismissed,
    ScratchKept, ScratchOpened, ScratchRan, ScratchRestored, Upcasters, v0_2_0,
};

#[derive(Default, Serialize, Deserialize)]
pub struct Scratches {
    open: Vec<Scratch>,
}

impl Scratches {
    fn scratch(&mut self, panel: &str) -> Result<&mut Scratch, String> {
        self.open
            .iter_mut()
            .find(|scratch| scratch.panel == panel)
            .ok_or_else(|| format!("there's no open scratch `{panel}`"))
    }

    fn ended(&mut self, panel: &str) -> Result<(), String> {
        self.scratch(panel)?;
        self.open.retain(|scratch| scratch.panel != panel);
        Ok(())
    }
}

impl Fold for Scratches {
    fn scratch_opened(&mut self, event: Event<ScratchOpened>) -> Result<(), String> {
        let opened = event.payload;
        if self
            .open
            .iter()
            .any(|scratch| scratch.panel == opened.panel)
        {
            return Err(format!("`{}` is already a scratch", opened.panel));
        }
        self.open.push(Scratch {
            panel: opened.panel,
            kind: opened.kind,
            cwd: opened.cwd,
            used: false,
            text: String::new(),
            dismissed: None,
        });
        Ok(())
    }

    fn scratch_chosen(&mut self, event: Event<ScratchChosen>) -> Result<(), String> {
        let chosen = event.payload;
        let scratch = self.scratch(&chosen.panel)?;
        scratch.used = true;
        scratch.kind = chosen.kind;
        Ok(())
    }

    fn scratch_ran(&mut self, event: Event<ScratchRan>) -> Result<(), String> {
        let ScratchRan {
            panel,
            scratch: ran,
        } = event.payload;
        let scratch = self.scratch(&panel)?;
        scratch.used = true;
        scratch.text = ran.text;
        Ok(())
    }

    fn scratch_dismissed(&mut self, event: Event<ScratchDismissed>) -> Result<(), String> {
        let ScratchDismissed { panel, at } = event.payload;
        self.scratch(&panel)?.dismissed = Some(at);
        Ok(())
    }

    fn scratch_restored(&mut self, event: Event<ScratchRestored>) -> Result<(), String> {
        self.scratch(&event.payload.panel)?.dismissed = None;
        Ok(())
    }

    fn scratch_kept(&mut self, event: Event<ScratchKept>) -> Result<(), String> {
        self.ended(&event.payload.panel)
    }

    fn scratch_closed(&mut self, event: Event<ScratchClosed>) -> Result<(), String> {
        self.ended(&event.payload.panel)
    }

    fn open(&self) -> OpenReply {
        self.open.clone()
    }
}

impl Upcasters for Scratches {
    fn scratch_ran_0_2_0(old: v0_2_0::ScratchRan) -> ScratchRan {
        ScratchRan {
            panel: old.panel,
            scratch: RecentScratch {
                kind: old.kind,
                text: old.text,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::json;

    use super::*;

    const SPARE: &str = mozaic_terminal::PACKAGE;
    const SHELL: &str = "mozaic:terminal/shell";

    fn folded() -> Folded<Scratches> {
        mozaic_fold::folded!(Scratches, crate::mozaic_scratch)
    }

    trait Scratching {
        fn open(&mut self, panel: &str);
        fn choose(&mut self, panel: &str, kind: &str);
        fn run(&mut self, panel: &str, kind: &str, text: &str);
    }

    impl Scratching for Folded<Scratches> {
        fn open(&mut self, panel: &str) {
            self.fold(
                "scratch-opened",
                json!({"panel": panel, "kind": SPARE, "cwd": "/tmp"}),
            );
        }

        fn choose(&mut self, panel: &str, kind: &str) {
            self.fold("scratch-chosen", json!({"panel": panel, "kind": kind}));
        }

        fn run(&mut self, panel: &str, kind: &str, text: &str) {
            self.fold(
                "scratch-ran",
                json!({"panel": panel, "scratch": {"kind": kind, "text": text}}),
            );
        }
    }

    #[test]
    fn a_scratch_is_open_until_it_is_kept_or_closed_and_used_once_chosen() {
        let mut folded = folded();
        for panel in ["terminal:1", "terminal:2", "terminal:3"] {
            folded.open(panel);
        }
        folded.choose("terminal:1", SHELL);
        folded.choose("terminal:3", "mozaic:agent/ask");
        assert_eq!(
            folded.ask("open", json!({})),
            json!([
                {"panel": "terminal:1", "kind": SHELL, "cwd": "/tmp", "used": true, "text": "", "dismissed": null},
                {"panel": "terminal:2", "kind": SPARE, "cwd": "/tmp", "used": false, "text": "", "dismissed": null},
                {"panel": "terminal:3", "kind": "mozaic:agent/ask", "cwd": "/tmp", "used": true, "text": "", "dismissed": null},
            ])
        );
        folded.fold("scratch-kept", json!({"panel": "terminal:1"}));
        folded.fold("scratch-closed", json!({"panel": "terminal:3"}));
        assert_eq!(folded.ask("open", json!({})).as_array().unwrap().len(), 1);
        assert!(
            folded
                .try_fold("scratch-closed", json!({"panel": "terminal:3"}))
                .is_err()
        );
        assert!(
            folded
                .try_fold(
                    "scratch-chosen",
                    json!({"panel": "terminal:9", "kind": SHELL})
                )
                .is_err()
        );
    }

    #[test]
    fn a_scratch_holds_the_last_thing_run_in_it() {
        let mut folded = folded();
        folded.open("terminal:1");
        folded.choose("terminal:1", SHELL);
        folded.run("terminal:1", SHELL, "lsof -i :4201");
        folded.run("terminal:1", SHELL, "git worktree list");
        let open = folded.ask("open", json!({}));
        assert_eq!(open[0]["text"], "git worktree list");
        assert_eq!(open[0]["used"], true);
    }

    #[test]
    fn a_dismissed_scratch_stays_open_until_it_is_brought_back_kept_or_closed() {
        let mut folded = folded();
        folded.open("terminal:1");
        folded.choose("terminal:1", "mozaic:agent/ask");
        folded.run("terminal:1", "mozaic:agent/ask", "why?");
        folded.fold(
            "scratch-dismissed",
            json!({"panel": "terminal:1", "at": "1000"}),
        );
        assert_eq!(folded.ask("open", json!({}))[0]["dismissed"], "1000");
        folded.fold("scratch-restored", json!({"panel": "terminal:1"}));
        assert_eq!(folded.ask("open", json!({}))[0]["dismissed"], json!(null));
        assert!(
            folded
                .try_fold(
                    "scratch-dismissed",
                    json!({"panel": "terminal:9", "at": "1"})
                )
                .is_err()
        );
        assert!(
            folded
                .try_fold("scratch-restored", json!({"panel": "terminal:9"}))
                .is_err()
        );
    }
}
