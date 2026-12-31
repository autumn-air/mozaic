use std::borrow::Cow;
use std::collections::HashMap;
use std::time::Duration;

use crate::mozaic_agent::{
    Answer, Ask, AskOption, Attachment, ContentRef, Outgoing, PACKAGE, Part, Question,
    QuestionAnswer, SentPart, Subagent, SubagentState, Tool, Turn, TurnLayout, TurnQuestion,
    TurnStatus,
};

use crate::change_card::{self, Lists};
use crate::changes::CHANGING_ASK;
use crate::excerpt::excerpt_label;
use crate::marks::{Failure, Mark, Restarts};
use crate::names;
use crate::opened::Notes;
use crate::pictures;
use crate::questions;
use crate::restart;
use crate::runs::{Counts, Kept, Run};
use crate::save_card;
use crate::saving::SAVING_ASK;
use crate::taint::SENDING_ASK;
use mozaic_ui::{
    Action, Banner, Block, Card, Check, Checklist, Diff, Does, Emphasis, Entry, Fact, Facts,
    FoldedRun, FoldedText, Form, FormField, FormInput, Image, Opening, Pages, PickOption, Picks,
    Prose, Sent, Step, StepButton, StepText, StepTuning, Steps, StreamDivider, StreamEntry,
    StreamItem, Streaming, TimelineEvent, Tone,
};
use mozaic_wit_json::U64;
use serde_json::{Value, json};

const SIGN: &str = "@";
const YOU: &str = "You";
const ANSWERED_THERE: &str = "Claude answered there";
const WAITS: &str = "waits for this turn to end";
const ON_ITS_OWN: &str = "On its own";
const TEXT_STREAMED: &str = "text-streamed";
const ANSWER_QUESTION: &str = "answer-question";
const CHANGE_ANSWER: &str = "change-answer";
const QUESTION: &str = "Question";
const SUBAGENT_TEXT: &str = "subagent-text";
const RUN_STEPS: &str = "run-steps";
const RESOLVE_PATH: &str = "resolve-path";
const SHOWN_STEPS: usize = 100;
const MOZAIC_SIGN: &str = "Mozaic";
const CARRY_TITLE: &str = "Carry on where you left off";
const TOLD_ABOUT: &str = "told the agent why it stopped and what didn't finish";
const CARRY_ON_NOW: &str = "carry-on-now";
const CANCEL_CARRY_ON: &str = "cancel-carry-on";
const START_FRESH: &str = "start-fresh";

pub type Changed = HashMap<String, QuestionAnswer>;

enum Section<'a> {
    Text(&'a str),
    Steered(&'a str),
    Run(usize, &'a Run),
    Subagent(&'a str),
}

fn sent(request: &str, payload: &Value) -> Sent {
    Sent {
        request: request.to_owned(),
        payload: payload.to_string(),
    }
}

fn sections<'a>(parts: &'a [Part], runs: &'a [Run]) -> Vec<Section<'a>> {
    let mut out: Vec<Section<'a>> = Vec::new();
    let mut runs = runs.iter().enumerate().peekable();
    let mut at = 0;
    while let Some(part) = parts.get(at) {
        if let Some((index, run)) = runs.next_if(|(_, run)| run.start == at) {
            out.push(Section::Run(index, run));
            at = run.end.max(at + 1);
            continue;
        }
        match part {
            Part::Steered { value } => out.push(Section::Steered(value)),
            Part::Subagent { value } => out.push(Section::Subagent(value)),
            Part::Text { value } if !value.trim().is_empty() => out.push(Section::Text(value)),
            Part::Text { .. } | Part::Tool { .. } => {}
        }
        at += 1;
    }
    out
}

fn asking<'a>(turn: &'a Turn, id: &str) -> Option<&'a Ask> {
    turn.asking.iter().find(|ask| ask.tool == id)
}

const PARKED_LINE: &str = "Claude carried on; your answer goes to it as a message.";
const PARKED_TOGETHER_LINE: &str = "Claude carried on; your answers go to it as one message once you have answered or skipped each question.";
const SEND_ANSWERS: &str = "send-answers";
const SEND_WHAT_I_HAVE: &str = "Send what I have";

fn holds_parked(asked: &TurnQuestion) -> bool {
    asked.parked && asked.answer.is_none()
}

pub fn waiting_anchors(turns: &[Turn]) -> Vec<String> {
    let mut anchors: Vec<String> = Vec::new();
    for asked in turns
        .iter()
        .flat_map(|turn| &turn.questions)
        .filter(|asked| holds_parked(asked))
    {
        let group = asked
            .question
            .question
            .rsplit_once('-')
            .map_or(asked.question.question.as_str(), |(ask, _)| ask);
        let anchor = format!("{group}-");
        if !anchors.contains(&anchor) {
            anchors.push(anchor);
        }
    }
    anchors
}

fn holds(asked: &TurnQuestion) -> bool {
    asked.answer.is_none() && !asked.parked
}

fn questioning(turn: &Turn, tool: &str) -> bool {
    turn.questions
        .iter()
        .any(|asked| holds(asked) && asked.question.tool == tool)
}

pub fn waits(turn: &Turn) -> bool {
    !turn.asking.is_empty() || turn.questions.iter().any(holds)
}

fn status(turn: &Turn) -> (Tone, String) {
    match turn.status {
        TurnStatus::Running if !waits(turn) => (Tone::Idle, "working".to_owned()),
        TurnStatus::Running => (Tone::Idle, "waiting".to_owned()),
        TurnStatus::Interrupted => (Tone::Warn, "stopped".to_owned()),
        TurnStatus::Finished => match turn.stop_reason.as_deref() {
            Some("end_turn") => (Tone::Ok, "✓".to_owned()),
            reason => (Tone::Warn, reason.unwrap_or("stopped").replace('_', " ")),
        },
    }
}

fn note(turn: &Turn) -> Option<String> {
    match turn.status {
        TurnStatus::Interrupted => Some(
            turn.stop_reason
                .clone()
                .unwrap_or_else(|| "stopped".to_owned()),
        ),
        TurnStatus::Running | TurnStatus::Finished => None,
    }
}

fn grouped(count: u32) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn counted(count: u32, one: &str, many: &str) -> String {
    format!("{} {}", grouped(count), if count == 1 { one } else { many })
}

fn attachment_note(attachment: &Attachment) -> String {
    let exit = attachment
        .exit_code
        .map_or_else(|| "no exit code".to_owned(), |code| format!("exit {code}"));
    let cut = if attachment.cut > 0 {
        format!(", {} cut", grouped(attachment.cut))
    } else {
        String::new()
    };
    format!(
        "the output of `{}` ({exit}, {}{cut})",
        attachment.command,
        counted(attachment.lines, "line", "lines")
    )
}

fn about(turn: &Turn) -> Vec<String> {
    let mut about = Vec::new();
    if let Some(note) = &turn.context_note {
        about.push(format!("told the agent: {note}"));
    }
    if let Some(attachment) = &turn.attachment {
        about.push(format!("told the agent: {}", attachment_note(attachment)));
    }
    let shown: Vec<String> = turn
        .excerpts
        .iter()
        .map(excerpt_label)
        .chain(pictures::phrases(&turn.pictures))
        .collect();
    if !shown.is_empty() {
        about.push(format!("showed the agent: {}", shown.join(", ")));
    }
    about
}

fn picture_blocks(turn: &Turn) -> Vec<Block> {
    turn.pictures
        .iter()
        .map(|picture| {
            Block::Image(Image {
                alt: picture.name.clone(),
                caption: None,
                width: Some(pictures::THUMBNAIL_WIDTH),
                content: Some(picture.image.hash.clone()),
                format: pictures::format_of(&picture.mime),
                path: None,
                load: None,
            })
        })
        .collect()
}

fn most_common(names: impl Iterator<Item = String>) -> Option<String> {
    let mut order: Vec<String> = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for name in names {
        let count = counts.entry(name.clone()).or_insert(0);
        if *count == 0 {
            order.push(name);
        }
        *count += 1;
    }
    let most = order.iter().map(|name| counts[name]).max()?;
    order.into_iter().find(|name| counts[name] == most)
}

fn fenced(text: &str) -> impl Iterator<Item = &str> {
    text.split("```").skip(1).filter_map(|after| {
        let end = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '+' || c == '-'))
            .unwrap_or(after.len());
        (end > 0).then(|| &after[..end])
    })
}

fn language(turn: &Turn, kept: &Kept) -> Option<String> {
    kept.language().map(ToOwned::to_owned).or_else(|| {
        most_common(sections(&turn.parts, &kept.runs).into_iter().flat_map(
            |section| match section {
                Section::Text(text) => fenced(text).map(str::to_lowercase).collect(),
                _ => Vec::new(),
            },
        ))
    })
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn summary(counts: Counts, layout: TurnLayout) -> String {
    let others = match layout {
        TurnLayout::Cards => counts.other.saturating_add(counts.delegated),
        TurnLayout::Chat => counts.other,
    };
    let mut said: Vec<String> = [
        ("read", counts.read, "file", "files"),
        ("ran", counts.ran, "command", "commands"),
        ("edited", counts.edited, "file", "files"),
        ("searched", counts.searched, "time", "times"),
        ("fetched", counts.fetched, "page", "pages"),
    ]
    .into_iter()
    .filter(|(_, count, ..)| *count > 0)
    .map(|(did, count, one, many)| format!("{did} {}", counted(count, one, many)))
    .collect();
    if others > 0 {
        said.push(if said.is_empty() {
            counted(others, "tool call", "tool calls")
        } else {
            counted(others, "other tool call", "other tool calls")
        });
    }
    if counts.failed > 0 {
        said.push(format!("{} failed", grouped(counts.failed)));
    }
    capitalized(&said.join(" · "))
}

fn tool_status(tool: &Tool, asking: bool, questioning: bool, running: bool) -> (Tone, String) {
    if asking {
        return (Tone::Warn, "needs approval".to_owned());
    }
    if questioning {
        return (Tone::Warn, "needs your answer".to_owned());
    }
    match tool.status.as_str() {
        "failed" => (Tone::Bad, "failed".to_owned()),
        "completed" => (Tone::Ok, "✓".to_owned()),
        _ if !running => (Tone::Idle, "stopped".to_owned()),
        status => (Tone::Idle, status.replacen('_', " ", 1)),
    }
}

fn answer_note(answer: Answer) -> String {
    match answer {
        Answer::Allowed => "Allowed",
        Answer::Rejected => "Rejected",
        Answer::Cancelled => "Cancelled",
    }
    .to_owned()
}

fn tool_text(label: &str, text: &ContentRef, part: &str) -> StepText {
    StepText {
        label: label.to_owned(),
        sent: sent("tool-text", &json!({ "text": text, "part": part })),
    }
}

fn texts(tool: &Tool) -> Vec<StepText> {
    let input = if tool.changes.is_empty() {
        let label = if tool.kind == "execute" {
            "Command"
        } else {
            "Input"
        };
        tool.input
            .as_ref()
            .map(|input| tool_text(label, input, "input"))
    } else {
        None
    };
    let output = tool
        .output
        .as_ref()
        .map(|output| tool_text("Output", output, "output"));
    input.into_iter().chain(output).collect()
}

fn answers(ask: &Ask) -> Vec<StepButton> {
    ask.options
        .iter()
        .map(|option| StepButton {
            label: option.name.clone(),
            tone: if option.kind == "allow_once" {
                Tone::Ok
            } else if option.kind.starts_with("allow") {
                Tone::Idle
            } else {
                Tone::Bad
            },
            sent: sent(
                "answer-ask",
                &json!({ "ask": ask.ask, "chosen": option.id }),
            ),
        })
        .collect()
}

const WANTS_TO_SEND: &str = "wants to send something out";
const SHOWN_VALUE: usize = 120;

fn sent_fact(part: &SentPart) -> Fact {
    let line = part.value.lines().next().unwrap_or_default();
    let shown: String = line.chars().take(SHOWN_VALUE).collect();
    let whole = shown == part.value;
    Fact {
        label: part.label.clone(),
        value: if whole { shown } else { format!("{shown}…") },
        tone: None,
        quoted: None,
        detail: (!whole).then(|| FoldedText {
            label: "All of it".to_owned(),
            text: part.value.clone(),
        }),
        was: None,
        change: None,
        aside: None,
    }
}

fn read_check(label: &str, read: &str) -> Check {
    Check {
        tone: Tone::Warn,
        label: label.to_owned(),
        detail: Some(read.to_owned()),
        chips: Vec::new(),
    }
}

fn send_button(ask: &Ask, option: &AskOption) -> Block {
    let chosen = json!({ "ask": ask.ask, "chosen": option.id });
    Block::Action(Action {
        emphasis: (option.kind == "allow_once").then_some(Emphasis::Primary),
        ..question_button(&option.name, "answer-ask", &chosen)
    })
}

pub type Sends = HashMap<String, Outgoing>;

fn mozaics(ask: &Ask) -> bool {
    [SENDING_ASK, CHANGING_ASK, SAVING_ASK]
        .iter()
        .any(|kind| ask.ask.contains(kind))
}

fn change_lists<'a>(turn: &'a Turn, lists: &'a Lists) -> impl Iterator<Item = Block> + 'a {
    let asked = turn
        .asking
        .iter()
        .filter_map(|ask| Some((ask, lists.asked.get(&ask.ask)?)))
        .flat_map(|(ask, listed)| change_card::asking(ask, listed));
    let ran = lists.ran.get(&turn.turn).into_iter().flatten();
    let saving = turn
        .asking
        .iter()
        .filter_map(|ask| Some((ask, lists.saving.get(&ask.ask)?)))
        .flat_map(|(ask, offer)| save_card::asking(ask, offer));
    asked.chain(saving).chain(ran.flat_map(change_card::ran))
}

fn send_asks<'a>(turn: &'a Turn, sends: &'a Sends) -> impl Iterator<Item = Block> + 'a {
    turn.asking
        .iter()
        .filter_map(|ask| Some((ask, sends.get(&ask.ask)?)))
        .flat_map(|(ask, outgoing)| send_ask(ask, outgoing))
}

fn send_ask(ask: &Ask, outgoing: &Outgoing) -> Vec<Block> {
    let held: Vec<Block> = [
        Block::Facts(Facts {
            title: ask.title.clone(),
            facts: outgoing
                .parts
                .iter()
                .enumerate()
                .map(|(at, part)| Fact {
                    quoted: (at > 0).then_some(true),
                    ..sent_fact(part)
                })
                .collect(),
            rows: Some(true),
        }),
        Block::Checklist(Checklist {
            checks: vec![
                read_check("It read text someone else wrote", &outgoing.read_untrusted),
                read_check("It read something private", &outgoing.read_private),
            ],
            numbered: None,
        }),
    ]
    .into_iter()
    .chain(ask.options.iter().map(|option| send_button(ask, option)))
    .collect();
    let card = Block::Card(Card {
        holds: u32::try_from(held.len()).unwrap_or(u32::MAX),
        person: Some(outgoing.by.clone()),
        title: None,
        path: None,
        said: Some(WANTS_TO_SEND.to_owned()),
        badges: Vec::new(),
        label: None,
        color: Some("purple".to_owned()),
        actions: Vec::new(),
        rail: false,
        priority: None,
    });
    std::iter::once(card).chain(held).collect()
}

pub fn tool_line(tool: &Tool) -> String {
    let mark = match tool.status.as_str() {
        "completed" => "✓",
        "failed" => "✕",
        _ => "·",
    };
    format!(
        "{mark} {}",
        tool.title.split('\n').next().unwrap_or_default()
    )
}

fn subagent_status(subagent: &Subagent, asking: bool, questioning: bool) -> (Tone, String) {
    if asking {
        return (Tone::Warn, "needs approval".to_owned());
    }
    if questioning {
        return (Tone::Warn, "needs your answer".to_owned());
    }
    let (tone, chip) = match subagent.state {
        SubagentState::Running => (Tone::Idle, "working"),
        SubagentState::Waiting => (Tone::Warn, "waiting"),
        SubagentState::Done => (Tone::Ok, "✓"),
        SubagentState::Failed => (Tone::Bad, "failed"),
        SubagentState::Stopped => (Tone::Warn, "stopped"),
        SubagentState::Unknown => (Tone::Idle, "ended"),
    };
    (tone, chip.to_owned())
}

const GENERAL_PURPOSE: &str = "general-purpose";

fn subagent_named(subagent: &Subagent) -> String {
    match subagent.role.as_deref() {
        Some(role) if role != GENERAL_PURPOSE => format!("{} · {role}", subagent.title),
        _ => subagent.title.clone(),
    }
}

pub fn subagent_note(subagent: &Subagent) -> Option<String> {
    let until = subagent.ended_at.unwrap_or(subagent.active_at).0;
    let ran = Duration::from_millis(until.saturating_sub(subagent.started_at.0));
    let doing = subagent
        .reason
        .clone()
        .or_else(|| subagent.last_tool.clone());
    let said: Vec<String> = [
        doing,
        (subagent.tools > 0).then(|| counted(subagent.tools, "tool call", "tool calls")),
        (ran.as_secs() > 0).then(|| mozaic_quote::took(ran)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!said.is_empty()).then(|| said.join(" · "))
}

fn subagent_texts(subagent: &Subagent) -> Vec<StepText> {
    let text = |label: &str, part: &str| StepText {
        label: label.to_owned(),
        sent: sent(
            SUBAGENT_TEXT,
            &json!({ "strm": subagent.strm, "part": part }),
        ),
    };
    let mut texts = vec![text("Prompt", "prompt"), text("Reply", "reply")];
    if subagent.tools > 0 {
        texts.push(text("Tool calls", "tools"));
    }
    texts
}

fn subagent_step(turn: &Turn, subagent: &Subagent, ask: Option<&Ask>) -> Step {
    let (tone, chip) = subagent_status(
        subagent,
        ask.is_some(),
        questioning(turn, &subagent.session_id),
    );
    Step {
        id: subagent.session_id.clone(),
        tone,
        chip,
        title: subagent.title.clone(),
        explained: Some(subagent_named(subagent)),
        note: subagent_note(subagent),
        files: Vec::new(),
        diffs: Vec::new(),
        texts: subagent_texts(subagent),
        answers: ask
            .filter(|ask| !mozaics(ask))
            .map(answers)
            .unwrap_or_default(),
        open: false,
        opened: None,
        running_since: None,
    }
}

fn step(turn: &Turn, tool: &Tool, ask: Option<&Ask>) -> Step {
    let running = turn.status == TurnStatus::Running;
    let (tone, chip) = tool_status(tool, ask.is_some(), questioning(turn, &tool.id), running);
    let mut files: Vec<String> = Vec::new();
    for path in tool
        .locations
        .iter()
        .chain(tool.changes.iter().map(|change| &change.path))
    {
        if !files.contains(path) {
            files.push(path.clone());
        }
    }
    Step {
        id: tool.id.clone(),
        tone,
        chip,
        title: tool.title.split('\n').next().unwrap_or_default().to_owned(),
        explained: tool.explanation.clone(),
        note: tool.answered.filter(|_| ask.is_none()).map(answer_note),
        files,
        diffs: tool
            .changes
            .iter()
            .map(|change| Diff {
                path: change.path.clone(),
                patch: change.patch.hash.clone(),
                added: change.added,
                removed: change.removed,
                exact: change.exact,
                folder: Some(turn.cwd.clone()),
            })
            .collect(),
        texts: texts(tool),
        answers: ask
            .filter(|ask| !mozaics(ask))
            .map(answers)
            .unwrap_or_default(),
        open: false,
        opened: None,
        running_since: None,
    }
}

fn asked(ask: &Ask) -> Step {
    Step {
        id: ask.ask.clone(),
        tone: Tone::Warn,
        chip: "needs approval".to_owned(),
        title: ask.title.clone(),
        explained: None,
        note: None,
        files: Vec::new(),
        diffs: Vec::new(),
        texts: Vec::new(),
        answers: answers(ask),
        open: false,
        opened: None,
        running_since: None,
    }
}

fn settled(answer: &QuestionAnswer) -> String {
    match answer {
        QuestionAnswer::Answered(reply) => questions::said(reply),
        QuestionAnswer::Skipped => "Skipped".to_owned(),
        QuestionAnswer::Cancelled => "Not answered".to_owned(),
    }
}

fn answered(label: String, answer: &QuestionAnswer) -> Fact {
    let (tone, quoted) = match answer {
        QuestionAnswer::Answered(reply) => {
            let own = reply.picked.is_empty() && reply.other.is_some();
            (None, own.then_some(true))
        }
        QuestionAnswer::Skipped => (Some(Tone::Idle), None),
        QuestionAnswer::Cancelled => (Some(Tone::Warn), None),
    };
    Fact {
        label,
        value: settled(answer),
        tone,
        quoted,
        detail: None,
        was: None,
        change: None,
        aside: None,
    }
}

fn question_button(label: &str, request: &str, payload: &Value) -> Action {
    Action {
        label: label.to_owned(),
        request: format!("{PACKAGE}/{request}"),
        payload: payload.to_string(),
        strm: None,
        confirm: None,
        emphasis: None,
        icon: None,
        hint: None,
    }
}

fn answer_button(label: &str, question: &Question, skip: bool) -> Action {
    question_button(
        label,
        ANSWER_QUESTION,
        &json!({ "question": question.question, "skip": skip }),
    )
}

fn header(question: &Question, at: usize, of: usize) -> String {
    if !question.header.is_empty() {
        question.header.clone()
    } else if of == 1 {
        QUESTION.to_owned()
    } else {
        format!("{QUESTION} {}", at + 1)
    }
}

fn answer_fields(question: &Question, answer: Option<&QuestionAnswer>) -> Vec<FormField> {
    let reply = match answer {
        Some(QuestionAnswer::Answered(reply)) => Some(reply),
        _ => None,
    };
    let picked: &[String] = reply.map_or(&[], |reply| &reply.picked);
    let picks = FormField {
        name: "picked".to_owned(),
        label: question.text.clone(),
        input: FormInput::Picks(Picks {
            options: question
                .options
                .iter()
                .map(|option| PickOption {
                    value: option.label.clone(),
                    label: option.label.clone(),
                    description: option.description.clone(),
                })
                .collect(),
            many: question.many,
        }),
        value: json!(picked).to_string(),
        segmented: None,
    };
    let placeholder = if question.many {
        "Your own answer, added to what you picked"
    } else {
        "Your own answer, or a note on what you picked"
    };
    let other = FormField {
        name: "other".to_owned(),
        label: "Other".to_owned(),
        input: FormInput::Line {
            value: placeholder.to_owned(),
        },
        value: reply
            .and_then(|reply| reply.other.clone())
            .unwrap_or_default(),
        segmented: None,
    };
    vec![picks, other]
}

fn change_form(question: &Question, answer: &QuestionAnswer) -> Form {
    Form {
        fields: answer_fields(question, Some(answer)),
        buttons: vec![question_button(
            "Change",
            CHANGE_ANSWER,
            &json!({ "question": question.question }),
        )],
        off: None,
        preview: None,
        anchor: None,
    }
}

fn answered_card(together: &[&TurnQuestion], changed: &Changed) -> Block {
    let of = together.len();
    let facts = together
        .iter()
        .enumerate()
        .filter_map(|(at, asked)| {
            let answer = asked.answer.as_ref()?;
            Some(Fact {
                detail: Some(FoldedText {
                    label: QUESTION.to_owned(),
                    text: asked.question.text.clone(),
                }),
                was: changed.get(&asked.question.question).map(settled),
                change: Some(change_form(&asked.question, answer)),
                ..answered(header(&asked.question, at, of), answer)
            })
        })
        .collect();
    let count = u32::try_from(of).unwrap_or(u32::MAX);
    Block::Facts(Facts {
        title: format!("Answered · {}", counted(count, "question", "questions")),
        facts,
        rows: Some(true),
    })
}

fn parked_line(asked: &TurnQuestion, together: bool) -> Option<Block> {
    holds_parked(asked).then(|| Block::Text {
        value: if together {
            PARKED_TOGETHER_LINE
        } else {
            PARKED_LINE
        }
        .to_owned(),
    })
}

fn question_card(asked: &TurnQuestion, sendable: bool) -> Block {
    let send = sendable.then(|| Action {
        emphasis: Some(Emphasis::Quiet),
        ..question_button(
            SEND_WHAT_I_HAVE,
            SEND_ANSWERS,
            &json!({ "question": asked.question.question }),
        )
    });
    Block::Form(Form {
        fields: answer_fields(&asked.question, asked.answer.as_ref()),
        buttons: [
            Action {
                emphasis: Some(Emphasis::Primary),
                icon: Some("send".to_owned()),
                ..answer_button("Answer", &asked.question, false)
            },
            Action {
                emphasis: Some(Emphasis::Quiet),
                ..answer_button("Skip", &asked.question, true)
            },
        ]
        .into_iter()
        .chain(send)
        .collect(),
        off: None,
        preview: None,
        anchor: holds_parked(asked).then(|| asked.question.question.clone()),
    })
}

fn steps(items: Vec<Step>, cwd: &str) -> Block {
    run(items, cwd, "tool call", "tool calls", None)
}

fn run(items: Vec<Step>, cwd: &str, one: &str, many: &str, folded: Option<FoldedRun>) -> Block {
    Block::Steps(Steps {
        items,
        folder: Some(cwd.to_owned()),
        one: one.to_owned(),
        many: many.to_owned(),
        tuning: StepTuning {
            shown: Some("tool-calls".to_owned()),
            explain: Some("explain-tools".to_owned()),
            expand: Some("expand-edits".to_owned()),
            files: Some("tool-files".to_owned()),
        },
        folded,
    })
}

fn held(turn: &Turn, found: &Run, tools: &[Tool]) -> Vec<usize> {
    let waiting = turn.asking.iter().map(|ask| ask.tool.as_str()).chain(
        turn.questions
            .iter()
            .filter(|asked| holds(asked))
            .map(|asked| asked.question.tool.as_str()),
    );
    let mut held: Vec<usize> = waiting
        .filter_map(|id| tools.iter().position(|tool| tool.id == id))
        .collect();
    if turn.status == TurnStatus::Running {
        held.extend(
            found
                .running
                .iter()
                .filter_map(|at| at.checked_sub(found.first)),
        );
    }
    held.sort_unstable();
    held.dedup();
    held
}

const DELEGATING: &str = "think";

fn delegating(tool: &Tool) -> bool {
    tool.kind == DELEGATING
}

fn left_out(layout: TurnLayout) -> impl Fn(&Tool) -> bool {
    move |tool| layout == TurnLayout::Chat && delegating(tool)
}

fn seen_as_one(turn: &Turn, tool: &Tool, notes: &Notes) -> Block {
    let mut shown = vec![step(turn, tool, asking(turn, &tool.id))];
    notes.mark(&mut shown);
    steps(shown, &turn.cwd)
}

fn tool_run(
    turn: &Turn,
    index: usize,
    found: &Run,
    notes: &Notes,
    layout: TurnLayout,
) -> Vec<Block> {
    let tools = found.tools(turn);
    let apart = left_out(layout);
    let aside = match layout {
        TurnLayout::Chat => found.counts().delegated as usize,
        TurnLayout::Cards => 0,
    };
    let calls = found.calls.saturating_sub(aside);
    let visible =
        |tool: &&Tool| !apart(tool) && !(layout == TurnLayout::Chat && questioning(turn, &tool.id));
    match calls {
        0 => return Vec::new(),
        1 => {
            return tools
                .iter()
                .find(visible)
                .map(|only| vec![seen_as_one(turn, only, notes)])
                .unwrap_or_default();
        }
        _ => {}
    }
    let held: Vec<&Tool> = held(turn, found, tools)
        .into_iter()
        .filter_map(|at| tools.get(at))
        .filter(visible)
        .collect();
    let (waiting, working): (Vec<&Tool>, Vec<&Tool>) = held.into_iter().partition(|tool| {
        layout == TurnLayout::Chat
            && (asking(turn, &tool.id).is_some() || questioning(turn, &tool.id))
    });
    let shown_of = |tools: &[&Tool]| {
        let mut shown: Vec<Step> = tools
            .iter()
            .map(|tool| step(turn, tool, asking(turn, &tool.id)))
            .collect();
        notes.mark(&mut shown);
        shown
    };
    let mut args = json!({ "seq": turn.seq, "run": index });
    if layout == TurnLayout::Chat {
        args["layout"] = json!(layout);
    }
    let folded = FoldedRun {
        summary: summary(found.counts(), layout),
        count: u32::try_from(calls).unwrap_or(u32::MAX),
        query: RUN_STEPS.to_owned(),
        args: args.to_string(),
    };
    let mut blocks = vec![run(
        shown_of(&working),
        &turn.cwd,
        "tool call",
        "tool calls",
        Some(folded),
    )];
    if !waiting.is_empty() {
        blocks.push(steps(shown_of(&waiting), &turn.cwd));
    }
    blocks
}

pub fn run_steps(turn: &Turn, found: &Run, notes: &Notes, layout: TurnLayout) -> Vec<Step> {
    let apart = left_out(layout);
    let mut shown: Vec<Step> = found
        .tools(turn)
        .iter()
        .rev()
        .filter(|tool| !apart(tool))
        .take(SHOWN_STEPS)
        .map(|tool| step(turn, tool, asking(turn, &tool.id)))
        .collect();
    shown.reverse();
    notes.mark(&mut shown);
    shown
}

fn prose(turn: &Turn, text: &str, language: Option<&String>) -> Prose {
    Prose {
        text: text.to_owned(),
        folder: Some(turn.cwd.clone()),
        language: language.cloned(),
        streaming: None,
        opens: Some(sent(RESOLVE_PATH, &json!({ "turn": turn.turn }))),
    }
}

fn asked_together(together: &[&TurnQuestion], changed: &Changed) -> Vec<Block> {
    let Some(start) = together.iter().position(|asked| asked.answer.is_none()) else {
        return vec![answered_card(together, changed)];
    };
    let pages = Block::Pages(Pages {
        titles: together
            .iter()
            .map(|asked| asked.question.header.clone())
            .collect(),
        start: u32::try_from(start).unwrap_or(0),
    });
    let parked = together.len() > 1 && together.iter().all(|asked| asked.parked);
    let partly = parked && together.iter().any(|asked| asked.answer.is_some());
    let line = together.iter().find_map(|asked| parked_line(asked, parked));
    line.into_iter()
        .chain([pages])
        .chain(together.iter().map(|asked| {
            let sendable = partly && asked.answer.is_none();
            question_card(asked, sendable)
        }))
        .collect()
}

fn cards(turn: &Turn, changed: &Changed, asked_by: impl Fn(&str) -> bool) -> Vec<Block> {
    let asked: Vec<&TurnQuestion> = turn
        .questions
        .iter()
        .filter(|asked| asked_by(&asked.question.tool))
        .collect();
    asked
        .chunk_by(|one, next| one.question.tool == next.question.tool)
        .flat_map(|together| asked_together(together, changed))
        .collect()
}

fn body(
    turn: &Turn,
    kept: &Kept,
    changed: &Changed,
    notes: &Notes,
    layout: TurnLayout,
) -> Vec<Block> {
    let running = turn.status == TurnStatus::Running;
    let language = language(turn, kept);
    let called = |id: &str| turn.tools.iter().any(|tool| tool.id == id);
    let subagents: HashMap<&str, &Subagent> = turn
        .subagents
        .iter()
        .map(|subagent| (subagent.session_id.as_str(), subagent))
        .collect();
    let mut blocks = picture_blocks(turn);
    blocks.extend(
        sections(&turn.parts, &kept.runs)
            .into_iter()
            .flat_map(|section| match section {
                Section::Text(text) => vec![Block::Prose(prose(turn, text, language.as_ref()))],
                Section::Steered(text) => vec![match layout {
                    TurnLayout::Cards => Block::Text {
                        value: format!("{SIGN} {text}"),
                    },
                    TurnLayout::Chat => chat_said(
                        text,
                        (turn.status == TurnStatus::Finished && thread_of(text).is_some())
                            .then_some(ANSWERED_THERE),
                    ),
                }],
                Section::Run(index, found) => {
                    let tools = found.tools(turn);
                    let holds = |id: &str| tools.iter().any(|tool| tool.id == id);
                    tool_run(turn, index, found, notes, layout)
                        .into_iter()
                        .chain(cards(turn, changed, holds))
                        .chain(notes.anchored(holds))
                        .collect()
                }
                Section::Subagent(id) => subagents
                    .get(id)
                    .map(|subagent| {
                        run(
                            vec![subagent_step(turn, subagent, asking(turn, id))],
                            &turn.cwd,
                            "subagent",
                            "subagents",
                            None,
                        )
                    })
                    .into_iter()
                    .collect(),
            }),
    );
    if running {
        let streaming = Streaming {
            update: TEXT_STREAMED.to_owned(),
            key: turn.turn.to_string(),
            since: kept.written(),
        };
        let ends_in_text =
            matches!(turn.parts.last(), Some(Part::Text { value }) if !value.trim().is_empty());
        match blocks.last_mut() {
            Some(Block::Prose(last)) if ends_in_text => last.streaming = Some(streaming),
            _ => blocks.push(Block::Prose(Prose {
                streaming: Some(streaming),
                ..prose(turn, "", language.as_ref())
            })),
        }
    }
    let placed = |id: &str| called(id) || subagents.contains_key(id);
    let loose: Vec<Step> = turn
        .asking
        .iter()
        .filter(|ask| !mozaics(ask) && !placed(&ask.tool))
        .map(asked)
        .collect();
    if !loose.is_empty() {
        blocks.push(steps(loose, &turn.cwd));
    }
    blocks.extend(cards(turn, changed, |tool| !called(tool)));
    blocks.extend(notes.trailing());
    blocks
}

struct Thread<'a> {
    author: &'a str,
    quote: &'a str,
}

fn thread_of(text: &str) -> Option<Thread<'_>> {
    let (head, _) = text.split_once("\n\n")?;
    let (author, after) = head
        .split_once(" started a thread on ")
        .or_else(|| head.split_once(" replied in a thread on "))?;
    let (_, quoted) = after.split_once(": “")?;
    Some(Thread {
        author,
        quote: quoted.strip_suffix('”')?,
    })
}

fn thread_line(thread: &Thread) -> String {
    format!("💬 {}'s thread on “{}”", thread.author, thread.quote)
}

fn quiet_line(person: Option<&str>, text: String) -> Block {
    Block::Event(TimelineEvent {
        tone: None,
        person: person.map(ToOwned::to_owned),
        text,
        when: None,
    })
}

fn chat_said(text: &str, then: Option<&str>) -> Block {
    match (thread_of(text), then) {
        (Some(thread), then) => quiet_line(
            None,
            [thread_line(&thread)]
                .into_iter()
                .chain(then.map(ToOwned::to_owned))
                .collect::<Vec<_>>()
                .join(" · "),
        ),
        (None, then) => quiet_line(
            Some(YOU),
            [text.to_owned()]
                .into_iter()
                .chain(then.map(ToOwned::to_owned))
                .collect::<Vec<_>>()
                .join(" · "),
        ),
    }
}

fn waiting(queued: &[&str], layout: TurnLayout) -> Vec<Block> {
    queued
        .iter()
        .map(|text| match layout {
            TurnLayout::Cards => Block::Text {
                value: format!("{SIGN} {text} · queued until this turn ends"),
            },
            TurnLayout::Chat => chat_said(text, Some(WAITS)),
        })
        .collect()
}

fn ask_again(turn: &Turn) -> Entry {
    Entry {
        label: "Ask again".to_owned(),
        description: None,
        current: false,
        does: Does::Request(sent(
            "prompt",
            &json!({ "text": turn.prompt, "cwd": turn.cwd, "excerpts": [] }),
        )),
        fold: None,
        shortcut: None,
    }
}

fn turn_button(label: &str, request: &str, turn: u32) -> Entry {
    Entry {
        label: label.to_owned(),
        description: None,
        current: false,
        does: Does::Request(sent(request, &json!({ "turn": turn }))),
        fold: None,
        shortcut: None,
    }
}

fn turn_action(label: &str, request: &str, turn: u32) -> Action {
    question_button(label, request, &json!({ "turn": turn }))
}

fn restart_banner(mark: &Mark, failure: &Failure) -> Block {
    let (title, detail, output) = match failure {
        Failure::Lost(reason) => (
            "Claude's conversation couldn't be resumed",
            "It didn't survive the restart. Continue starts a new one and tells it what you asked and what the cut-off turn did; Start fresh leaves it told nothing.",
            reason,
        ),
        Failure::Adapter(reason) => (
            "Claude couldn't start again",
            "The Claude adapter stopped as it started. Continue tries again and carries on if it comes back; Start fresh tries a new conversation instead.",
            reason,
        ),
    };
    Block::Banner(Banner {
        details: None,
        tone: Tone::Bad,
        title: title.to_owned(),
        detail: Some(detail.to_owned()),
        output: Some(output.clone()),
        primary: Some(turn_action("Continue", CARRY_ON_NOW, mark.turn)),
        actions: vec![turn_action("Start fresh", START_FRESH, mark.turn)],
    })
}

fn restart_divider(mark: &Mark) -> StreamItem {
    let cause = restart::cause(&mark.reason);
    let (glyph, tone, then) = match &mark.failure {
        None => ("↻", Tone::Warn, String::new()),
        Some(Failure::Lost(_)) => ("✕", Tone::Bad, ", and its conversation was lost".to_owned()),
        Some(Failure::Adapter(_)) => (
            "✕",
            Tone::Bad,
            ", and Claude couldn't start again".to_owned(),
        ),
    };
    StreamItem::Divider(StreamDivider {
        started_at: U64(mark.at),
        label: format!("{glyph} Claude restarted: {}{then}", cause.said),
        clears: false,
        tone: Some(tone),
        hover: Some(cause.hover),
    })
}

fn carry_on_card(mark: &Mark, until: u64, queued: &[&str]) -> StreamItem {
    let mut body = vec![Block::Text {
        value: mark.prompt(),
    }];
    body.extend(waiting(queued, TurnLayout::Cards));
    StreamItem::Entry(StreamEntry {
        id: format!("carry-on-{}", mark.turn),
        started_at: U64(mark.at + 1),
        duration_ms: None,
        folder: None,
        title: CARRY_TITLE.to_owned(),
        styled_title: None,
        sign: Some(MOZAIC_SIGN.to_owned()),
        about: vec![TOLD_ABOUT.to_owned()],
        tone: Tone::Info,
        chip: "soon".to_owned(),
        note: Some("sends by itself".to_owned()),
        body,
        buttons: vec![
            turn_button("Send now", CARRY_ON_NOW, mark.turn),
            turn_button("Cancel", CANCEL_CARRY_ON, mark.turn),
        ],
        menu: Vec::new(),
        opens: Opening::AsLeft,
        stop: None,
        counts_to: Some(U64(until)),
    })
}

fn restarted_items(mark: &Mark, queued: &[&str]) -> Vec<StreamItem> {
    let mut items = vec![restart_divider(mark)];
    if let Some(until) = mark.counting() {
        items.push(carry_on_card(mark, until, queued));
    }
    items
}

fn cut_off_note(mark: &Mark) -> String {
    format!(
        "cut off by the restart after {}",
        restart::duration(mark.told.took_ms)
    )
}

pub struct Look<'a> {
    pub changed: &'a Changed,
    pub restarts: &'a Restarts,
    pub sends: &'a Sends,
    pub lists: &'a Lists,
    pub layout: TurnLayout,
}

fn entry(
    turn: &Turn,
    kept: &Kept,
    own: bool,
    queued: &[&str],
    notes: &Notes,
    look: &Look,
) -> StreamEntry {
    let Look {
        changed,
        restarts,
        sends,
        lists,
        layout,
    } = *look;
    let running = turn.status == TurnStatus::Running;
    let mut body = body(turn, kept, changed, notes, layout);
    body.extend(send_asks(turn, sends));
    body.extend(change_lists(turn, lists));
    if running {
        body.extend(waiting(queued, layout));
    }
    let (mut tone, mut chip) = status(turn);
    let mut note = note(turn);
    let mut buttons = Vec::new();
    let mut opens = if waits(turn) {
        Opening::Held
    } else if running {
        Opening::AtFirst
    } else {
        Opening::AsLeft
    };
    let (mut title, mut sign, mut about, mut menu) = (
        if own {
            ON_ITS_OWN.to_owned()
        } else {
            turn.prompt.clone()
        },
        (!own).then(|| SIGN.to_owned()),
        about(turn),
        if own {
            Vec::new()
        } else {
            vec![ask_again(turn)]
        },
    );
    if layout == TurnLayout::Chat
        && !own
        && let Some(thread) = thread_of(&turn.prompt)
    {
        title = thread_line(&thread);
        sign = None;
    }
    if restarts.carried_from(turn.turn).is_some() {
        body.insert(
            0,
            Block::Text {
                value: turn.prompt.clone(),
            },
        );
        title = CARRY_TITLE.to_owned();
        sign = Some(MOZAIC_SIGN.to_owned());
        about = vec![TOLD_ABOUT.to_owned()];
        menu = Vec::new();
    }
    if let Some(sender) = &turn.sent_by {
        sign = Some(names::signed(sender).to_owned());
        about.insert(0, format!("from {sender}"));
        menu = Vec::new();
    }
    if let Some(mark) = restarts.of(turn.turn) {
        let cut_off = turn.status == TurnStatus::Interrupted;
        if cut_off {
            chip = "cut off".to_owned();
            tone = Tone::Warn;
            note = Some(cut_off_note(mark));
        }
        if (cut_off || mark.told.idle) && !mark.settled {
            match &mark.failure {
                Some(failure) => {
                    body.push(restart_banner(mark, failure));
                    opens = Opening::Held;
                }
                None if mark.counting().is_none() => {
                    buttons.push(turn_button("Continue", CARRY_ON_NOW, mark.turn));
                }
                None => {}
            }
        }
    }
    StreamEntry {
        id: turn.seq.0.to_string(),
        started_at: turn.started_at,
        duration_ms: turn.duration_ms,
        folder: Some(turn.cwd.clone()),
        title,
        styled_title: None,
        sign,
        about,
        tone,
        chip,
        note,
        body,
        buttons,
        menu,
        opens,
        stop: None,
        counts_to: None,
    }
}

pub fn items<'a>(
    turns: &'a [Turn],
    kept: impl Fn(&'a Turn) -> Cow<'a, Kept>,
    own: impl Fn(&Turn) -> bool,
    queued: &[&str],
    notes: impl Fn(&Turn) -> Notes,
    look: &Look,
) -> Vec<StreamItem> {
    let restarts = look.restarts;
    let last = turns.len().saturating_sub(1);
    turns
        .iter()
        .enumerate()
        .flat_map(|(at, turn)| {
            let queued = if at == last { queued } else { &[] };
            let shown = StreamItem::Entry(entry(
                turn,
                &kept(turn),
                own(turn),
                queued,
                &notes(turn),
                look,
            ));
            let after = restarts
                .of(turn.turn)
                .map(|mark| restarted_items(mark, queued))
                .unwrap_or_default();
            std::iter::once(shown).chain(after)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::mozaic_agent::{AskOption, Excerpt, QuestionOption, QuestionReply};
    use mozaic_wit_json::U64;
    use serde_json::Value;

    use super::*;

    fn turn() -> Turn {
        Turn {
            turn: 1,
            seq: U64(7),
            prompt: "why?".to_owned(),
            cwd: "/Users/a/repo".to_owned(),
            context_note: None,
            attachment: None,
            excerpts: Vec::new(),
            pictures: Vec::new(),
            sent_by: None,
            parts: Vec::new(),
            tools: Vec::new(),
            asking: Vec::new(),
            questions: Vec::new(),
            subagents: Vec::new(),
            status: TurnStatus::Finished,
            stop_reason: Some("end_turn".to_owned()),
            duration_ms: Some(U64(1200)),
            started_at: U64(10),
        }
    }

    fn tool(id: &str) -> Tool {
        Tool {
            id: id.to_owned(),
            title: "Bash: npm test\nmore".to_owned(),
            kind: "execute".to_owned(),
            status: "pending".to_owned(),
            locations: Vec::new(),
            input: None,
            output: None,
            explanation: Some("Run the tests".to_owned()),
            answered: None,
            changes: Vec::new(),
        }
    }

    fn ask(tool: &str) -> Ask {
        let option = |id: &str, kind: &str| AskOption {
            id: id.to_owned(),
            name: id.to_owned(),
            kind: kind.to_owned(),
        };
        Ask {
            ask: "1-1".to_owned(),
            tool: tool.to_owned(),
            title: "Run npm test".to_owned(),
            options: vec![
                option("once", "allow_once"),
                option("always", "allow_always"),
                option("no", "reject_once"),
            ],
        }
    }

    fn text(value: &str) -> Part {
        Part::Text {
            value: value.to_owned(),
        }
    }

    fn called(id: &str) -> Part {
        Part::Tool {
            value: id.to_owned(),
        }
    }

    fn worked_out(turn: &Turn) -> Cow<'_, Kept> {
        Cow::Owned(Kept::of(turn))
    }

    fn entry_of(turn: &Turn) -> StreamEntry {
        entry_changed(turn, &Changed::new())
    }

    fn entry_changed(turn: &Turn, changed: &Changed) -> StreamEntry {
        entry_in(turn, changed, TurnLayout::Cards)
    }

    fn chat_entry_of(turn: &Turn) -> StreamEntry {
        entry_in(turn, &Changed::new(), TurnLayout::Chat)
    }

    fn entry_in(turn: &Turn, changed: &Changed, layout: TurnLayout) -> StreamEntry {
        match items(
            std::slice::from_ref(turn),
            worked_out,
            |_| false,
            &[],
            |_| Notes::default(),
            &Look {
                changed,
                restarts: &Restarts::default(),
                sends: &Sends::new(),
                lists: &Lists::default(),
                layout,
            },
        )
        .pop()
        {
            Some(StreamItem::Entry(entry)) => entry,
            other => panic!("a turn is an entry, got {other:?}"),
        }
    }

    fn steps_in(block: &Block) -> &Steps {
        let Block::Steps(steps) = block else {
            panic!("expected steps, got {block:?}")
        };
        steps
    }

    fn subagent(id: &str, state: SubagentState) -> Subagent {
        Subagent {
            session_id: id.to_owned(),
            strm: format!("subagent:{id}"),
            title: "Count the notes".to_owned(),
            role: Some("general-purpose".to_owned()),
            state,
            reason: None,
            last_tool: Some("Bash: wc -l notes.txt".to_owned()),
            tools: 18,
            started_at: U64(10_000),
            active_at: U64(262_000),
            ended_at: None,
        }
    }

    #[test]
    fn a_subagents_type_follows_its_name_unless_it_is_general_purpose() {
        let general = subagent("a1", SubagentState::Running);
        let explorer = Subagent {
            role: Some("Explore".to_owned()),
            ..subagent("a2", SubagentState::Running)
        };
        let bare = Subagent {
            role: None,
            ..subagent("a3", SubagentState::Running)
        };
        assert_eq!(
            [&general, &explorer, &bare].map(subagent_named),
            [
                "Count the notes",
                "Count the notes · Explore",
                "Count the notes"
            ]
        );
    }

    fn with_subagent(subagent: Subagent) -> Turn {
        Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![Part::Subagent {
                value: subagent.session_id.clone(),
            }],
            subagents: vec![subagent],
            ..turn()
        }
    }

    fn row_of(turn: &Turn) -> Step {
        let body = entry_of(turn).body;
        let row = steps_in(&body[0]);
        assert_eq!(
            (row.items.len(), row.one.as_str(), row.many.as_str()),
            (1, "subagent", "subagents")
        );
        row.items[0].clone()
    }

    #[test]
    fn a_subagent_is_a_row_of_its_own_chipped_by_how_its_work_stands() {
        let chip = |state: SubagentState| {
            let row = row_of(&with_subagent(subagent("a1", state)));
            (row.tone, row.chip)
        };
        assert_eq!(
            [
                SubagentState::Running,
                SubagentState::Waiting,
                SubagentState::Done,
                SubagentState::Failed,
                SubagentState::Stopped,
                SubagentState::Unknown,
            ]
            .map(chip),
            [
                (Tone::Idle, "working".to_owned()),
                (Tone::Warn, "waiting".to_owned()),
                (Tone::Ok, "✓".to_owned()),
                (Tone::Bad, "failed".to_owned()),
                (Tone::Warn, "stopped".to_owned()),
                (Tone::Idle, "ended".to_owned()),
            ]
        );
        let running = row_of(&with_subagent(subagent("a1", SubagentState::Running)));
        assert_eq!(
            (
                running.id.as_str(),
                running.title.as_str(),
                running.explained.as_deref()
            ),
            ("a1", "Count the notes", Some("Count the notes"))
        );
        assert_eq!(
            running.note.as_deref(),
            Some("Bash: wc -l notes.txt · 18 tool calls · 4m 12s")
        );
        let texts: Vec<(&str, Value)> = running
            .texts
            .iter()
            .map(|text| {
                (
                    text.label.as_str(),
                    serde_json::from_str(&text.sent.payload).unwrap(),
                )
            })
            .collect();
        assert_eq!(
            texts,
            [
                ("Prompt", json!({"strm": "subagent:a1", "part": "prompt"})),
                ("Reply", json!({"strm": "subagent:a1", "part": "reply"})),
                (
                    "Tool calls",
                    json!({"strm": "subagent:a1", "part": "tools"})
                ),
            ]
        );
        assert!(
            running
                .texts
                .iter()
                .all(|text| text.sent.request == "subagent-text")
        );
        let stopped = Subagent {
            reason: Some("its agent session stopped before the turn finished".to_owned()),
            role: None,
            ended_at: Some(U64(10_400)),
            ..subagent("a1", SubagentState::Stopped)
        };
        let row = row_of(&with_subagent(stopped));
        assert_eq!(
            (row.explained.as_deref(), row.note.as_deref()),
            (
                Some("Count the notes"),
                Some("its agent session stopped before the turn finished · 18 tool calls")
            )
        );
        let quiet = Subagent {
            tools: 0,
            last_tool: None,
            ended_at: Some(U64(10_400)),
            ..subagent("a1", SubagentState::Done)
        };
        let row = row_of(&with_subagent(quiet));
        assert_eq!((row.note, row.texts.len()), (None, 2));
        assert!(!row_of(&with_subagent(subagent("a1", SubagentState::Failed))).open);
    }

    #[test]
    fn a_subagents_ask_waits_on_its_row_and_not_at_the_turns_end() {
        let asking = Turn {
            asking: vec![ask("a1")],
            ..with_subagent(subagent("a1", SubagentState::Waiting))
        };
        let entry = entry_of(&asking);
        assert_eq!(
            (entry.chip.as_str(), entry.opens),
            ("waiting", Opening::Held)
        );
        assert_eq!(
            entry
                .body
                .iter()
                .filter(|block| matches!(block, Block::Steps(_)))
                .count(),
            1
        );
        let row = row_of(&asking);
        assert_eq!(row.chip, "needs approval");
        assert_eq!(
            row.answers
                .iter()
                .map(|answer| answer.label.as_str())
                .collect::<Vec<_>>(),
            ["once", "always", "no"]
        );
    }

    fn folded_in(block: &Block) -> &FoldedRun {
        steps_in(block)
            .folded
            .as_ref()
            .unwrap_or_else(|| panic!("expected a folded run, got {block:?}"))
    }

    fn with(id: &str, kind: &str, status: &str) -> Tool {
        Tool {
            title: format!("{kind} {id}"),
            kind: kind.to_owned(),
            status: status.to_owned(),
            ..tool(id)
        }
    }

    #[test]
    fn a_run_of_tool_calls_is_one_line_saying_what_it_did_that_opens_to_its_latest_100() {
        let ids: Vec<String> = (0..600).map(|at| format!("t{at}")).collect();
        let many = Turn {
            parts: ids.iter().map(|id| called(id)).collect(),
            tools: ids
                .iter()
                .map(|id| Tool {
                    title: format!("Read {id}.rs"),
                    kind: "read".to_owned(),
                    status: "completed".to_owned(),
                    locations: vec![format!("/repo/{id}.rs")],
                    ..tool(id)
                })
                .collect(),
            ..turn()
        };
        let body = entry_of(&many).body;
        assert_eq!(body.len(), 1);
        assert!(steps_in(&body[0]).items.is_empty());
        let folded = folded_in(&body[0]);
        assert_eq!(
            (folded.summary.as_str(), folded.count, folded.query.as_str()),
            ("Read 600 files", 600, "run-steps")
        );
        assert_eq!(
            serde_json::from_str::<Value>(&folded.args).unwrap(),
            json!({"seq": "7", "run": 0})
        );
        let kept = Kept::of(&many);
        let opened = run_steps(&many, &kept.runs[0], &Notes::default(), TurnLayout::Cards);
        assert_eq!(opened.len(), 100);
        assert_eq!(
            (opened[0].title.as_str(), opened[99].title.as_str()),
            ("Read t500.rs", "Read t599.rs")
        );
        assert_eq!(tool_line(&many.tools[0]), "✓ Read t0.rs");
    }

    #[test]
    fn a_folded_run_shows_what_waits_on_you_and_the_calls_still_running_under_its_line() {
        let running = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![called("a"), called("b"), called("c"), called("d")],
            tools: vec![
                with("a", "read", "completed"),
                with("b", "execute", "pending"),
                with("c", "edit", "completed"),
                with("d", "execute", "in_progress"),
            ],
            asking: vec![ask("b")],
            ..turn()
        };
        let body = entry_of(&running).body;
        let shown: Vec<(&str, &str, usize)> = steps_in(&body[0])
            .items
            .iter()
            .map(|step| (step.id.as_str(), step.chip.as_str(), step.answers.len()))
            .collect();
        assert_eq!(shown, [("b", "needs approval", 3), ("d", "in progress", 0)]);
        assert_eq!(
            folded_in(&body[0]).summary,
            "Read 1 file · ran 2 commands · edited 1 file"
        );
        let finished = Turn {
            status: TurnStatus::Finished,
            asking: Vec::new(),
            ..running
        };
        assert!(steps_in(&entry_of(&finished).body[0]).items.is_empty());
    }

    fn asking_run() -> Turn {
        Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![called("a"), called("b"), called("c"), called("d")],
            tools: vec![
                with("a", "read", "completed"),
                with("b", "execute", "pending"),
                with("c", "edit", "completed"),
                with("d", "execute", "in_progress"),
            ],
            asking: vec![ask("b")],
            ..turn()
        }
    }

    #[test]
    fn in_a_chat_what_waits_on_you_sits_beside_its_run_and_not_in_it() {
        let body = chat_entry_of(&asking_run()).body;
        let rows: Vec<Vec<&str>> = body
            .iter()
            .filter(|block| matches!(block, Block::Steps(_)))
            .map(|block| {
                steps_in(block)
                    .items
                    .iter()
                    .map(|step| step.id.as_str())
                    .collect()
            })
            .collect();
        assert_eq!(rows, [vec!["d"], vec!["b"]]);
        assert_eq!(
            folded_in(&body[0]).summary,
            "Read 1 file · ran 2 commands · edited 1 file"
        );
        assert!(steps_in(&body[1]).folded.is_none());
        assert_eq!(steps_in(&body[1]).items[0].answers.len(), 3);
        assert_eq!(entry_of(&asking_run()).body.len(), 2);
    }

    #[test]
    fn in_a_chat_a_run_gives_its_args_the_layout_to_open_by() {
        let many = Turn {
            parts: vec![called("a"), called("b")],
            tools: vec![
                with("a", "read", "completed"),
                with("b", "read", "completed"),
            ],
            ..turn()
        };
        let body = chat_entry_of(&many).body;
        assert_eq!(
            serde_json::from_str::<Value>(&folded_in(&body[0]).args).unwrap(),
            json!({"seq": "7", "run": 0, "layout": "chat"})
        );
    }

    fn delegating() -> Turn {
        Turn {
            parts: vec![
                called("a"),
                called("task"),
                Part::Subagent {
                    value: "a1".to_owned(),
                },
            ],
            tools: vec![
                with("a", "read", "completed"),
                with("task", "think", "completed"),
            ],
            subagents: vec![subagent("a1", SubagentState::Done)],
            ..turn()
        }
    }

    #[test]
    fn in_a_chat_a_helper_shows_once_as_its_row_and_not_also_as_the_call_that_started_it() {
        let titles = |body: &[Block]| -> Vec<(String, String)> {
            body.iter()
                .flat_map(|block| {
                    let run = steps_in(block);
                    let line = run.folded.as_ref().map(|run| run.summary.clone());
                    line.into_iter()
                        .chain(run.items.iter().map(|step| step.title.clone()))
                        .map(|said| (run.one.clone(), said))
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        let one = |said: &str| ("tool call".to_owned(), said.to_owned());
        let helper = ("subagent".to_owned(), "Count the notes".to_owned());
        assert_eq!(
            titles(&entry_of(&delegating()).body),
            [one("Read 1 file · 1 other tool call"), helper.clone()]
        );
        assert_eq!(
            titles(&chat_entry_of(&delegating()).body),
            [("tool call".to_owned(), "read a".to_owned()), helper]
        );
    }

    #[test]
    fn in_a_chat_a_run_of_only_helper_calls_is_left_out() {
        let only = Turn {
            parts: vec![
                called("task"),
                Part::Subagent {
                    value: "a1".to_owned(),
                },
            ],
            tools: vec![with("task", "think", "completed")],
            subagents: vec![subagent("a1", SubagentState::Done)],
            ..turn()
        };
        assert_eq!(chat_entry_of(&only).body.len(), 1);
        assert_eq!(entry_of(&only).body.len(), 2);
    }

    #[test]
    fn a_run_of_one_tool_call_shows_the_call_itself() {
        let one = Turn {
            parts: vec![called("a")],
            tools: vec![tool("a")],
            ..turn()
        };
        let body = entry_of(&one).body;
        let run = steps_in(&body[0]);
        assert_eq!((run.items.len(), run.folded.as_ref()), (1, None));
    }

    #[test]
    fn a_runs_line_says_what_it_read_ran_edited_searched_fetched_and_the_rest() {
        let counts = Counts {
            read: 12,
            ran: 5,
            edited: 3,
            searched: 2,
            fetched: 1,
            delegated: 0,
            other: 2,
            failed: 1,
        };
        assert_eq!(
            summary(counts, TurnLayout::Cards),
            "Read 12 files · ran 5 commands · edited 3 files · searched 2 times · fetched 1 page · 2 other tool calls · 1 failed"
        );
        assert_eq!(
            summary(
                Counts {
                    ran: 2_000,
                    ..Counts::default()
                },
                TurnLayout::Cards
            ),
            "Ran 2,000 commands"
        );
        assert_eq!(
            summary(
                Counts {
                    other: 3,
                    ..Counts::default()
                },
                TurnLayout::Cards
            ),
            "3 tool calls"
        );
        let delegating = Counts {
            read: 1,
            delegated: 2,
            ..Counts::default()
        };
        assert_eq!(
            summary(delegating, TurnLayout::Cards),
            "Read 1 file · 2 other tool calls"
        );
        assert_eq!(summary(delegating, TurnLayout::Chat), "Read 1 file");
    }

    #[test]
    fn a_turn_says_what_its_doing_and_how_it_ended() {
        let chip = |turn: Turn| {
            let entry = entry_of(&turn);
            (entry.tone, entry.chip, entry.note)
        };
        assert_eq!(chip(turn()), (Tone::Ok, "✓".to_owned(), None));
        let running = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            ..turn()
        };
        assert_eq!(
            chip(running.clone()),
            (Tone::Idle, "working".to_owned(), None)
        );
        let waiting = Turn {
            asking: vec![ask("t")],
            ..running
        };
        assert_eq!(chip(waiting).1, "waiting");
        let cut = Turn {
            stop_reason: Some("max_tokens".to_owned()),
            ..turn()
        };
        assert_eq!(chip(cut), (Tone::Warn, "max tokens".to_owned(), None));
        let stopped = Turn {
            status: TurnStatus::Interrupted,
            stop_reason: Some("mozaicd stopped".to_owned()),
            duration_ms: None,
            ..turn()
        };
        assert_eq!(
            chip(stopped),
            (
                Tone::Warn,
                "stopped".to_owned(),
                Some("mozaicd stopped".to_owned())
            )
        );
    }

    #[test]
    fn a_running_turn_opens_holds_while_it_asks_and_leaves_stop_to_the_session_bar() {
        let running = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            ..turn()
        };
        let entry = entry_of(&running);
        assert_eq!(entry.opens, Opening::AtFirst);
        assert_eq!(entry.stop, None);
        assert_eq!(entry.sign.as_deref(), Some("@"));
        let asking = Turn {
            asking: vec![ask("t")],
            ..running
        };
        assert_eq!(entry_of(&asking).opens, Opening::Held);
        let done = entry_of(&turn());
        assert_eq!((done.opens, done.stop), (Opening::AsLeft, None));
    }

    #[test]
    fn a_turn_says_what_the_agent_was_told_and_shown() {
        let told = Turn {
            context_note: Some("the shell moved to ~/web".to_owned()),
            attachment: Some(Attachment {
                command: "cargo test".to_owned(),
                exit_code: Some(101),
                lines: 3412,
                cut: 3120,
                output: ContentRef {
                    hash: "abc".to_owned(),
                    bytes: U64(10),
                },
            }),
            excerpts: vec![
                Excerpt {
                    path: "/repo/src/app.rs".to_owned(),
                    first_line: Some(3),
                    last_line: Some(9),
                    text: None,
                    source: None,
                },
                Excerpt {
                    path: "/repo/README.md".to_owned(),
                    first_line: None,
                    last_line: None,
                    text: None,
                    source: None,
                },
                Excerpt {
                    path: String::new(),
                    first_line: None,
                    last_line: None,
                    text: None,
                    source: Some("Docs (http://localhost:4201/docs)".to_owned()),
                },
            ],
            ..turn()
        };
        assert_eq!(
            entry_of(&told).about,
            [
                "told the agent: the shell moved to ~/web",
                "told the agent: the output of `cargo test` (exit 101, 3,412 lines, 3,120 cut)",
                "showed the agent: lines 3–9 of app.rs, README.md, Docs (http://localhost:4201/docs)",
            ]
        );
        let quiet = Attachment {
            exit_code: None,
            lines: 1,
            cut: 0,
            ..told.attachment.clone().unwrap()
        };
        assert_eq!(
            attachment_note(&quiet),
            "the output of `cargo test` (no exit code, 1 line)"
        );
    }

    #[test]
    fn a_turns_body_runs_its_tool_calls_together_and_drops_empty_text() {
        let busy = Turn {
            parts: vec![
                text("Looking."),
                called("a"),
                called("b"),
                text("  "),
                Part::Steered {
                    value: "use pnpm".to_owned(),
                },
                called("c"),
            ],
            tools: vec![tool("a"), tool("b"), tool("c")],
            ..turn()
        };
        let body = entry_of(&busy).body;
        assert_eq!(body.len(), 4);
        assert!(
            matches!(&body[0], Block::Prose(prose) if prose.text == "Looking." && prose.streaming.is_none())
        );
        let first = steps_in(&body[1]);
        assert_eq!(first.tuning.shown.as_deref(), Some("tool-calls"));
        assert_eq!(folded_in(&body[1]).summary, "Ran 2 commands");
        assert!(matches!(&body[2], Block::Text { value } if value == "@ use pnpm"));
        assert_eq!(steps_in(&body[3]).items.len(), 1);
    }

    const THREAD: &str = "Sam started a thread on src/a.rs:4: “resolve_path”\n\nWhy this order?";

    fn event_in(block: &Block) -> (Option<&str>, &str) {
        let Block::Event(event) = block else {
            panic!("expected an event, got {block:?}")
        };
        (event.person.as_deref(), event.text.as_str())
    }

    fn steered(text: &str) -> Turn {
        Turn {
            parts: vec![Part::Steered {
                value: text.to_owned(),
            }],
            ..turn()
        }
    }

    #[test]
    fn in_a_chat_a_thread_comment_steered_in_is_one_quiet_line_and_not_a_raw_at_line() {
        let body = chat_entry_of(&steered(THREAD)).body;
        assert_eq!(
            event_in(&body[0]),
            (
                None,
                "💬 Sam's thread on “resolve_path” · Claude answered there"
            )
        );
        let cards = entry_of(&steered(THREAD)).body;
        assert!(matches!(&cards[0], Block::Text { value } if value.starts_with("@ Sam started")));
    }

    #[test]
    fn in_a_chat_a_message_you_steered_in_is_your_own_small_bubble() {
        let body = chat_entry_of(&steered("use pnpm")).body;
        assert_eq!(event_in(&body[0]), (Some("You"), "use pnpm"));
    }

    #[test]
    fn in_a_chat_a_thread_comment_that_started_a_turn_is_a_quiet_line_and_not_a_bubble() {
        let said = Turn {
            prompt: THREAD.to_owned(),
            ..turn()
        };
        let entry = chat_entry_of(&said);
        assert_eq!(
            (entry.sign, entry.title.as_str()),
            (None, "💬 Sam's thread on “resolve_path”")
        );
        let cards = entry_of(&said);
        assert_eq!(cards.title, THREAD);
    }

    #[test]
    fn in_a_chat_what_waits_for_the_turn_to_end_says_so_quietly() {
        let running = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            ..turn()
        };
        let waiting = |queued: &[&str]| -> Vec<(Option<String>, String)> {
            match items(
                std::slice::from_ref(&running),
                worked_out,
                |_| false,
                queued,
                |_| Notes::default(),
                &Look {
                    changed: &Changed::new(),
                    restarts: &Restarts::default(),
                    sends: &Sends::new(),
                    lists: &Lists::default(),
                    layout: TurnLayout::Chat,
                },
            )
            .pop()
            {
                Some(StreamItem::Entry(entry)) => entry
                    .body
                    .iter()
                    .filter_map(|block| match block {
                        Block::Event(event) => Some((event.person.clone(), event.text.clone())),
                        _ => None,
                    })
                    .collect(),
                other => panic!("a turn is an entry, got {other:?}"),
            }
        };
        assert_eq!(
            waiting(&["check the README too", THREAD]),
            [
                (
                    Some("You".to_owned()),
                    "check the README too · waits for this turn to end".to_owned()
                ),
                (
                    None,
                    "💬 Sam's thread on “resolve_path” · waits for this turn to end".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_replys_paths_are_looked_for_by_the_turn_that_wrote_them() {
        let said = Turn {
            parts: vec![text("See `src/a.rs:3`.")],
            ..turn()
        };
        let body = entry_of(&said).body;
        let [Block::Prose(prose)] = body.as_slice() else {
            panic!("one prose block, got {body:?}")
        };
        let opens = prose.opens.as_ref().unwrap();
        assert_eq!(
            (opens.request.as_str(), opens.payload.as_str()),
            ("resolve-path", r#"{"turn":1}"#)
        );
    }

    #[test]
    fn text_still_being_written_streams_into_the_last_prose_or_new_prose_after_a_tool() {
        let writing = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![text("Let me ")],
            ..turn()
        };
        let body = entry_of(&writing).body;
        let [Block::Prose(prose)] = body.as_slice() else {
            panic!("one prose block, got {body:?}")
        };
        let streaming = prose.streaming.as_ref().unwrap();
        assert_eq!(
            (
                prose.text.as_str(),
                streaming.update.as_str(),
                streaming.key.as_str(),
                streaming.since
            ),
            ("Let me ", "text-streamed", "1", 7)
        );
        let after = Turn {
            parts: vec![text("Let me ✓"), called("a")],
            tools: vec![tool("a")],
            ..writing
        };
        let body = entry_of(&after).body;
        let Some(Block::Prose(tail)) = body.last() else {
            panic!("ends in prose, got {body:?}")
        };
        assert_eq!(tail.text, "");
        assert_eq!(
            tail.streaming.as_ref().map(|streaming| streaming.since),
            Some(8)
        );
    }

    #[test]
    fn a_tool_call_is_chipped_by_its_ask_then_its_status() {
        let chip =
            |tool: &Tool, asking: bool, running: bool| tool_status(tool, asking, false, running);
        let with = |status: &str| Tool {
            status: status.to_owned(),
            ..tool("a")
        };
        assert_eq!(
            chip(&tool("a"), true, true),
            (Tone::Warn, "needs approval".to_owned())
        );
        assert_eq!(
            tool_status(&tool("a"), false, true, true),
            (Tone::Warn, "needs your answer".to_owned())
        );
        assert_eq!(
            chip(&with("completed"), false, true),
            (Tone::Ok, "✓".to_owned())
        );
        assert_eq!(
            chip(&with("failed"), false, true),
            (Tone::Bad, "failed".to_owned())
        );
        assert_eq!(
            chip(&with("in_progress"), false, true),
            (Tone::Idle, "in progress".to_owned())
        );
        assert_eq!(
            chip(&with("pending"), false, false),
            (Tone::Idle, "stopped".to_owned())
        );
    }

    #[test]
    fn a_tool_call_titles_by_its_first_line_and_answers_its_ask() {
        let asking = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![called("a")],
            tools: vec![Tool {
                locations: vec!["/repo/a.ts:3".to_owned()],
                input: Some(ContentRef {
                    hash: "in".to_owned(),
                    bytes: U64(2),
                }),
                ..tool("a")
            }],
            asking: vec![ask("a")],
            ..turn()
        };
        let body = entry_of(&asking).body;
        let step = &steps_in(&body[0]).items[0];
        assert_eq!(step.title, "Bash: npm test");
        assert_eq!(step.explained.as_deref(), Some("Run the tests"));
        assert_eq!(step.files, ["/repo/a.ts:3"]);
        assert_eq!(step.texts[0].label, "Command");
        assert_eq!(step.texts[0].sent.request, "tool-text");
        let tones: Vec<Tone> = step.answers.iter().map(|answer| answer.tone).collect();
        assert_eq!(tones, [Tone::Ok, Tone::Idle, Tone::Bad]);
        assert_eq!(
            step.answers[0].sent.payload,
            json!({"ask": "1-1", "chosen": "once"}).to_string()
        );
    }

    #[test]
    fn an_ask_to_send_says_what_would_be_sent_and_what_was_read_under_two_buttons() {
        let long = "x".repeat(SHOWN_VALUE + 1);
        let outgoing = Outgoing {
            by: "Claude".to_owned(),
            parts: vec![
                SentPart {
                    label: "Tool".to_owned(),
                    value: "Terminal run".to_owned(),
                },
                SentPart {
                    label: "command".to_owned(),
                    value: long.clone(),
                },
            ],
            read_untrusted: "web page a, 2 minutes before".to_owned(),
            read_private: "file b, 1 minute before".to_owned(),
        };
        let sending = Ask {
            options: ["send", "dont"]
                .into_iter()
                .map(|id| AskOption {
                    id: id.to_owned(),
                    name: id.to_owned(),
                    kind: if id == "send" {
                        "allow_once"
                    } else {
                        "reject_once"
                    }
                    .to_owned(),
                })
                .collect(),
            ..ask("t1")
        };
        let blocks = send_ask(&sending, &outgoing);
        let [
            Block::Card(card),
            Block::Facts(facts),
            Block::Checklist(checks),
            Block::Action(send),
            Block::Action(keep),
        ] = blocks.as_slice()
        else {
            panic!("{blocks:?}");
        };
        assert_eq!(card.holds, 4);
        assert_eq!(card.said.as_deref(), Some(WANTS_TO_SEND));
        assert_eq!(
            (facts.facts[0].quoted, facts.facts[1].quoted),
            (None, Some(true))
        );
        assert_eq!(facts.facts[1].detail.as_ref().unwrap().text, long);
        assert_eq!(
            checks.checks[1].detail.as_deref(),
            Some("file b, 1 minute before")
        );
        assert_eq!(send.emphasis, Some(Emphasis::Primary));
        assert_eq!(keep.request, "mozaic:agent/answer-ask");
    }

    #[test]
    fn a_step_doesnt_say_allowed_while_something_about_it_is_still_asked() {
        let allowed = Tool {
            answered: Some(Answer::Allowed),
            ..tool("t1")
        };
        let asked = step(&turn(), &allowed, Some(&ask("t1")));
        assert_eq!((asked.chip.as_str(), asked.note), ("needs approval", None));
        let answered = step(&turn(), &allowed, None);
        assert_eq!(answered.note.as_deref(), Some("Allowed"));
    }

    #[test]
    fn an_ask_with_no_tool_call_shows_as_a_step_of_its_own() {
        let asking = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            asking: vec![ask("gone")],
            ..turn()
        };
        let body = entry_of(&asking).body;
        let Some(last) = body.last() else {
            panic!("a body")
        };
        let step = &steps_in(last).items[0];
        assert_eq!(
            (step.title.as_str(), step.chip.as_str()),
            ("Run npm test", "needs approval")
        );
        assert_eq!(step.answers.len(), 3);
    }

    #[test]
    fn a_turns_language_comes_from_the_files_it_touched_then_its_code_blocks() {
        let touched = Turn {
            parts: vec![called("a"), called("b")],
            tools: vec![
                Tool {
                    locations: vec![
                        "/repo/src/app.ts:12".to_owned(),
                        "/repo/README.md".to_owned(),
                    ],
                    ..tool("a")
                },
                Tool {
                    locations: vec!["/repo/src/b.ts".to_owned()],
                    ..tool("b")
                },
            ],
            ..turn()
        };
        assert_eq!(
            language(&touched, &Kept::of(&touched)).as_deref(),
            Some("ts")
        );
        let fenced = Turn {
            parts: vec![text("Try:\n\n```rust\nfn main() {}\n```")],
            ..turn()
        };
        assert_eq!(
            language(&fenced, &Kept::of(&fenced)).as_deref(),
            Some("rust")
        );
        assert_eq!(language(&turn(), &Kept::default()), None);
    }

    fn question(key: &str, tool: &str, many: bool) -> TurnQuestion {
        let option = |label: &str, description: Option<&str>| QuestionOption {
            label: label.to_owned(),
            description: description.map(ToOwned::to_owned),
        };
        TurnQuestion {
            question: Question {
                question: key.to_owned(),
                tool: tool.to_owned(),
                header: if many {
                    String::new()
                } else {
                    "Database".to_owned()
                },
                text: "Which database?".to_owned(),
                many,
                options: vec![
                    option("Postgres", Some("Relational, already in the stack")),
                    option("SQLite", None),
                ],
            },
            answer: None,
            parked: false,
        }
    }

    fn form_in(block: &Block) -> &Form {
        let Block::Form(form) = block else {
            panic!("expected a form, got {block:?}")
        };
        form
    }

    fn reply(picked: &[&str], other: Option<&str>) -> QuestionAnswer {
        QuestionAnswer::Answered(QuestionReply {
            picked: picked.iter().map(|&pick| pick.to_owned()).collect(),
            other: other.map(ToOwned::to_owned),
        })
    }

    fn values(form: &Form) -> Vec<(&str, &str)> {
        form.fields
            .iter()
            .map(|field| (field.name.as_str(), field.value.as_str()))
            .collect()
    }

    fn sends(form: &Form) -> Vec<(&str, &str, Value)> {
        form.buttons
            .iter()
            .map(|button| {
                (
                    button.label.as_str(),
                    button.request.as_str(),
                    serde_json::from_str(&button.payload).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_question_waits_as_a_card_of_its_own_after_the_tool_call_that_asked_it() {
        let asking = Turn {
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![called("ask"), text("Thanks.")],
            tools: vec![tool("ask")],
            questions: vec![
                question("1-1-0", "ask", false),
                question("1-1-1", "ask", true),
            ],
            ..turn()
        };
        let entry = entry_of(&asking);
        assert_eq!(
            (entry.chip.as_str(), entry.opens),
            ("waiting", Opening::Held)
        );
        let body = entry.body;
        assert_eq!(steps_in(&body[0]).items[0].chip, "needs your answer");
        assert!(
            matches!(&body[1], Block::Pages(pages) if pages.titles == ["Database", ""] && pages.start == 0)
        );
        let one = form_in(&body[2]);
        let FormInput::Picks(picks) = &one.fields[0].input else {
            panic!("the first field picks, got {:?}", one.fields[0].input)
        };
        assert_eq!(
            (one.fields[0].label.as_str(), picks.many),
            ("Which database?", false)
        );
        assert_eq!(
            picks.options[0].description.as_deref(),
            Some("Relational, already in the stack")
        );
        assert_eq!(values(one), [("picked", "[]"), ("other", "")]);
        assert_eq!(
            sends(one),
            [
                (
                    "Answer",
                    "mozaic:agent/answer-question",
                    json!({"question": "1-1-0", "skip": false})
                ),
                (
                    "Skip",
                    "mozaic:agent/answer-question",
                    json!({"question": "1-1-0", "skip": true})
                ),
            ]
        );
        let FormInput::Picks(many) = &form_in(&body[3]).fields[0].input else {
            panic!("the second card picks too")
        };
        assert!(many.many);
        assert!(matches!(&body[4], Block::Prose(prose) if prose.text == "Thanks."));
    }

    #[test]
    fn answer_is_the_cards_one_main_button_with_the_arrow_and_skip_is_quiet() {
        let Block::Form(form) = question_card(&question("1-1-0", "ask", false), false) else {
            panic!("not a form")
        };
        let looks: Vec<_> = form
            .buttons
            .iter()
            .map(|button| (button.emphasis, button.icon.as_deref()))
            .collect();
        assert_eq!(
            looks,
            [
                (Some(Emphasis::Primary), Some("send")),
                (Some(Emphasis::Quiet), None)
            ]
        );
    }

    #[test]
    fn parked_questions_asked_together_offer_sending_what_you_have_once_one_is_answered() {
        let parked = |key: &str, answer: Option<QuestionAnswer>| TurnQuestion {
            answer,
            parked: true,
            ..question(key, "parked-1-1", false)
        };
        let drawn = |questions: Vec<TurnQuestion>| {
            let asking = Turn {
                parts: Vec::new(),
                tools: Vec::new(),
                questions,
                ..turn()
            };
            entry_of(&asking).body
        };
        let none = drawn(vec![parked("1-1-0", None), parked("1-1-1", None)]);
        let labels = |body: &[Block]| -> Vec<String> {
            body.iter()
                .filter_map(|block| match block {
                    Block::Form(form) => Some(form),
                    _ => None,
                })
                .flat_map(|form| form.buttons.iter().map(|button| button.label.clone()))
                .collect()
        };
        assert!(!labels(&none).contains(&"Send what I have".to_owned()));
        let some = drawn(vec![
            parked("1-1-0", Some(QuestionAnswer::Skipped)),
            parked("1-1-1", None),
        ]);
        assert_eq!(
            labels(&some)
                .iter()
                .filter(|label| *label == "Send what I have")
                .count(),
            1
        );
        assert!(
            some.iter().any(
                |block| matches!(block, Block::Text { value } if value.contains("one message"))
            )
        );
    }

    #[test]
    fn a_parked_question_sits_right_after_the_call_that_asked_it_with_later_text_below() {
        let parked = TurnQuestion {
            parked: true,
            ..question("1-1-0", "ask-call", false)
        };
        let asking = Turn {
            parts: vec![
                text("Let me check."),
                called("ask-call"),
                text("Carrying on meanwhile."),
            ],
            tools: vec![tool("ask-call")],
            questions: vec![parked],
            status: TurnStatus::Running,
            ..turn()
        };
        let body = entry_of(&asking).body;
        let at = |wanted: fn(&Block) -> bool| body.iter().position(wanted).expect("block");
        let steps = at(|block| matches!(block, Block::Steps(_)));
        let form = at(|block| matches!(block, Block::Form(_)));
        let last = body
            .iter()
            .rposition(
                |block| matches!(block, Block::Prose(prose) if prose.text.contains("Carrying on")),
            )
            .expect("later text");
        assert!(steps < form && form < last, "{body:?}");
    }

    #[test]
    fn waiting_anchors_are_one_for_each_gathered_card_of_parked_questions_still_open() {
        let parked = |key: &str, answer: Option<QuestionAnswer>| TurnQuestion {
            answer,
            parked: true,
            ..question(key, "call", false)
        };
        let turns = vec![
            Turn {
                questions: vec![
                    parked("1-1-0", None),
                    parked("1-1-1", None),
                    parked("1-2-0", Some(QuestionAnswer::Skipped)),
                    question("1-3-0", "call", false),
                ],
                ..turn()
            },
            Turn {
                questions: vec![parked("2-1-0", None)],
                ..turn()
            },
        ];
        assert_eq!(waiting_anchors(&turns), ["1-1-", "2-1-"]);
        assert!(waiting_anchors(&[turn()]).is_empty());
    }

    #[test]
    fn a_parked_question_card_is_anchored_by_its_question_and_a_held_one_is_not() {
        let anchor = |asked: &TurnQuestion| form_in(&question_card(asked, false)).anchor.clone();
        let parked = TurnQuestion {
            parked: true,
            ..question("1-1-0", "call", false)
        };
        assert_eq!(anchor(&parked).as_deref(), Some("1-1-0"));
        assert_eq!(anchor(&question("1-2-0", "call", false)), None);
    }

    #[test]
    fn each_page_of_parked_questions_is_one_form_after_a_single_line_and_the_pages() {
        let parked = |key: &str, answer: Option<QuestionAnswer>| TurnQuestion {
            answer,
            parked: true,
            ..question(key, "parked-1-1", false)
        };
        let asking = Turn {
            parts: Vec::new(),
            tools: Vec::new(),
            questions: vec![
                parked("1-1-0", None),
                parked("1-1-1", Some(QuestionAnswer::Skipped)),
            ],
            ..turn()
        };
        let body = entry_of(&asking).body;
        let at = body
            .iter()
            .position(|block| matches!(block, Block::Pages(_)))
            .expect("the questions page");
        assert!(matches!(&body[at - 1], Block::Text { value } if value.contains("one message")));
        assert!(matches!(&body[at + 1], Block::Form(_)));
        assert!(matches!(&body[at + 2], Block::Form(_)));
        assert!(
            !body[at + 1..]
                .iter()
                .any(|block| matches!(block, Block::Text { .. }))
        );
    }

    #[test]
    fn questions_asked_together_page_from_the_first_still_waiting_and_an_answered_one_shows_its_answer_picked()
     {
        let answered = TurnQuestion {
            answer: Some(reply(&["SQLite"], Some("in one file"))),
            ..question("1-1-0", "ask", false)
        };
        let asking = Turn {
            parts: vec![called("ask"), called("later")],
            tools: vec![tool("ask"), tool("later")],
            questions: vec![
                answered,
                question("1-1-1", "ask", true),
                question("2-1-0", "later", false),
            ],
            ..turn()
        };
        let pages: Vec<(Vec<String>, u32)> = entry_of(&asking)
            .body
            .iter()
            .filter_map(|block| match block {
                Block::Pages(pages) => Some((pages.titles.clone(), pages.start)),
                _ => None,
            })
            .collect();
        assert_eq!(
            pages,
            [
                (vec!["Database".to_owned(), String::new()], 1),
                (vec!["Database".to_owned()], 0),
            ]
        );
        let body = entry_of(&asking).body;
        assert!(!body.iter().any(|block| matches!(block, Block::Facts(_))));
        let again = form_in(&body[2]);
        assert_eq!(
            values(again),
            [("picked", r#"["SQLite"]"#), ("other", "in one file")]
        );
        assert_eq!(
            sends(again),
            [
                (
                    "Answer",
                    "mozaic:agent/answer-question",
                    json!({"question": "1-1-0", "skip": false})
                ),
                (
                    "Skip",
                    "mozaic:agent/answer-question",
                    json!({"question": "1-1-0", "skip": true})
                ),
            ]
        );
        let skipped = Turn {
            questions: vec![
                TurnQuestion {
                    answer: Some(QuestionAnswer::Skipped),
                    ..question("1-1-0", "ask", false)
                },
                question("1-1-1", "ask", true),
            ],
            ..asking
        };
        assert_eq!(
            values(form_in(&entry_of(&skipped).body[2])),
            [("picked", "[]"), ("other", "")]
        );
    }

    #[test]
    fn prompts_queued_behind_the_running_turn_wait_at_its_end() {
        let finished = Turn {
            parts: vec![text("Done.")],
            ..turn()
        };
        let running = Turn {
            turn: 2,
            status: TurnStatus::Running,
            duration_ms: None,
            parts: vec![text("Working on it.")],
            ..turn()
        };
        let waiting = |turns: &[Turn]| -> Vec<Vec<String>> {
            items(
                turns,
                worked_out,
                |_| false,
                &["check the README too"],
                |_| Notes::default(),
                &Look {
                    changed: &Changed::new(),
                    restarts: &Restarts::default(),
                    sends: &Sends::new(),
                    lists: &Lists::default(),
                    layout: TurnLayout::Cards,
                },
            )
            .into_iter()
            .map(|item| match item {
                StreamItem::Entry(entry) => entry
                    .body
                    .into_iter()
                    .filter_map(|block| match block {
                        Block::Text { value } => Some(value),
                        _ => None,
                    })
                    .collect(),
                other => panic!("a turn is an entry, got {other:?}"),
            })
            .collect()
        };
        assert_eq!(
            waiting(&[finished.clone(), running]),
            [
                Vec::<String>::new(),
                vec!["@ check the README too · queued until this turn ends".to_owned()],
            ]
        );
        assert_eq!(waiting(&[finished]), [Vec::<String>::new()]);
    }

    #[test]
    fn questions_settled_together_show_as_one_card_a_row_each_and_ones_with_no_tool_call_come_last()
    {
        let answer = |key: &str, answer: QuestionAnswer| TurnQuestion {
            answer: Some(answer),
            ..question(key, "gone", key.ends_with('1'))
        };
        let settled = Turn {
            questions: vec![
                answer("1-1-0", reply(&["Postgres"], Some("with pgvector"))),
                answer("1-1-1", QuestionAnswer::Skipped),
                answer("1-1-2", QuestionAnswer::Cancelled),
                answer("1-1-3", reply(&[], Some("SQLite, in a file"))),
            ],
            ..turn()
        };
        let entry = entry_of(&settled);
        assert_eq!(entry.opens, Opening::AsLeft);
        let [Block::Facts(card)] = entry.body.as_slice() else {
            panic!("expected one facts card, got {:?}", entry.body)
        };
        assert_eq!(
            (card.title.as_str(), card.rows),
            ("Answered · 4 questions", Some(true))
        );
        let rows: Vec<(&str, &str, Option<Tone>, Option<bool>)> = card
            .facts
            .iter()
            .map(|fact| {
                (
                    fact.label.as_str(),
                    fact.value.as_str(),
                    fact.tone,
                    fact.quoted,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Database", "Postgres, “with pgvector”", None, None),
                ("Question 2", "Skipped", Some(Tone::Idle), None),
                ("Database", "Not answered", Some(Tone::Warn), None),
                ("Database", "“SQLite, in a file”", None, Some(true)),
            ]
        );
        assert!(card.facts.iter().all(|fact| fact.detail
            == Some(FoldedText {
                label: "Question".to_owned(),
                text: "Which database?".to_owned(),
            })));
        assert!(card.facts.iter().all(|fact| fact.was.is_none()));
    }

    #[test]
    fn each_answer_on_the_answered_card_can_be_changed_and_a_changed_one_shows_what_it_replaced() {
        let settled = Turn {
            questions: vec![
                TurnQuestion {
                    answer: Some(reply(&["SQLite"], None)),
                    ..question("1-1-0", "gone", false)
                },
                TurnQuestion {
                    answer: Some(QuestionAnswer::Skipped),
                    ..question("1-1-1", "gone", true)
                },
            ],
            ..turn()
        };
        let changed = Changed::from([("1-1-0".to_owned(), reply(&["Postgres"], None))]);
        let body = entry_changed(&settled, &changed).body;
        let [Block::Facts(card)] = body.as_slice() else {
            panic!("expected one facts card, got {body:?}")
        };
        let rows: Vec<(&str, Option<&str>)> = card
            .facts
            .iter()
            .map(|fact| (fact.value.as_str(), fact.was.as_deref()))
            .collect();
        assert_eq!(rows, [("SQLite", Some("Postgres")), ("Skipped", None)]);
        let change = |at: usize| card.facts[at].change.as_ref().expect("each row changes");
        assert_eq!(
            values(change(0)),
            [("picked", r#"["SQLite"]"#), ("other", "")]
        );
        assert_eq!(
            sends(change(0)),
            [(
                "Change",
                "mozaic:agent/change-answer",
                json!({"question": "1-1-0"})
            )]
        );
        assert_eq!(values(change(1)), [("picked", "[]"), ("other", "")]);
        let FormInput::Picks(picks) = &change(1).fields[0].input else {
            panic!("a change picks from the question's options")
        };
        assert!(picks.many);
    }

    #[test]
    fn a_question_settled_on_its_own_is_one_row_named_question_when_it_has_no_header() {
        let settled = Turn {
            questions: vec![TurnQuestion {
                answer: Some(QuestionAnswer::Skipped),
                ..question("1-1-1", "gone", true)
            }],
            ..turn()
        };
        let body = entry_of(&settled).body;
        let [Block::Facts(card)] = body.as_slice() else {
            panic!("expected one facts card, got {body:?}")
        };
        assert_eq!(card.title, "Answered · 1 question");
        assert_eq!(card.facts[0].label, "Question");
    }
}
