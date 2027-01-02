#[allow(dead_code)]
mod mozaic_tune {
    include!(concat!(env!("OUT_DIR"), "/package.rs"));
}

use mozaic_agent::ClaudeWanted;
use mozaic_test::{Rig, until};
use mozaic_tune::{
    Accept, Change, FixKind, Moment, MomentKind, MomentNoted, Proposal, ProposalKind,
    ReviewFinished, Task, TerminalClosed,
};
use mozaic_wit_json::{U64, WitResult};
use mozaic_workspace::{AddPanel, CreateWorkspace, OpenWorkspace};

const STREAM: &str = "mozaic:tune";
const PAGE: &str = "app:mozaic:tune/tune-ups";

fn task() -> Proposal {
    Proposal {
        id: "t1".to_owned(),
        review: 1,
        title: "Make a command".to_owned(),
        why: "You type it often".to_owned(),
        kind: ProposalKind::Task,
        scope: "a command".to_owned(),
        quotes: Vec::new(),
        days: 3,
        change: Change::Task(Task {
            fix: FixKind::Command,
            prompt: "Make a command for build then test".to_owned(),
        }),
        target_hash: String::new(),
        size: None,
        budget: None,
        evidence: None,
        observations: None,
        row: None,
        usage: None,
        research: None,
        idea: None,
        tidy: None,
        revises: None,
        impact: None,
    }
}

#[test]
#[ignore = "loads built extensions, which the real tier builds"]
fn a_task_accepted_with_its_claude_closed_starts_a_new_one_beside_a_panel_in_front() {
    let rig = Rig::new(&[
        "extensions/terminal",
        "extensions/workspace",
        "extensions/agent",
        "extensions/tune",
    ]);
    let WitResult::Ok { value: workspace } = rig.request(
        "mozaic:workspace",
        &CreateWorkspace {
            name: "Acme".to_owned(),
            glyph: None,
            color: None,
        },
    ) else {
        panic!("a workspace is made");
    };
    rig.request(
        "mozaic:workspace",
        &AddPanel {
            workspace: workspace.clone(),
            panel: "panel:notes".to_owned(),
            kind: "mozaic:file".to_owned(),
        },
    );
    rig.request("mozaic:workspace", &OpenWorkspace { workspace });
    rig.log(
        STREAM,
        &MomentNoted {
            moment: Moment {
                kind: MomentKind::Prompt,
                terminal: "terminal:gone".to_owned(),
                folder: Some("/tmp".to_owned()),
                turn: 1,
                at: U64(1),
                words: "build then test".to_owned(),
                before: None,
                marks: Vec::new(),
            },
        },
    );
    rig.log(
        STREAM,
        &TerminalClosed {
            terminal: "terminal:gone".to_owned(),
        },
    );
    let nothing = mozaic_common::ContentRef {
        hash: String::new(),
        bytes: U64(0),
    };
    rig.log(
        STREAM,
        &ReviewFinished {
            review: 1,
            read: 1,
            proposals: vec![task()],
            note: String::new(),
            dropped: Vec::new(),
            prompt: nothing.clone(),
            answer: nothing,
            observations: None,
            model_verdicts: None,
            usage_verdicts: None,
            kind: None,
            outcomes: None,
            rules: None,
        },
    );
    let accepted = rig.request(
        PAGE,
        &Accept {
            id: "t1".to_owned(),
        },
    );
    assert!(matches!(accepted, WitResult::Ok { .. }), "{accepted:?}");
    let wanted = until("a new Claude is asked for", || {
        rig.live::<ClaudeWanted>("panel:notes").pop()
    });
    assert_eq!(wanted.beside, "panel:notes");
}
