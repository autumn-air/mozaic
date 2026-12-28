use std::collections::{HashMap, VecDeque};

use mozaic_agent::{ConfigOption, ConfigValue, QuestionAnswer, QuestionReply};
use mozaic_wit_json::U64;
use serde_json::Value;

use crate::models::SESSIONS;
use crate::mozaic_tune::{
    ModelKind, ModelSeen, ModelSource, Moment, MomentKind, ToolTrouble, TroubleKind, UsageCounted,
    UsageKind,
};
use crate::usage::{Tally, Who};
use crate::words::{
    cap, element_name, is_older_reply, marks_of, memory_note, overlaps, redact,
    sent_by_an_extension, skill_named, skill_tool, tool_element, word_set,
};

pub const WORDS_LIMIT: usize = 1500;
pub const BEFORE_LIMIT: usize = 300;
const TERMINALS: usize = 32;
const RECENT_PROMPTS: usize = 50;
const PENDING_ASKS: usize = 8;
const FAILURES_NOTED: u32 = 3;
const FAILURES_MARKING: u32 = 2;
const TROUBLES_COUNTED: u32 = 25;
const TOOLS_KNOWN: usize = 64;
const LONG_OUTPUT: usize = 1500;
const REJECT: &str = "reject";
const SKILL_TOOL: &str = "skill";
const SKILL_OUTPUT_LIMIT: usize = 120;
const AGENT_CALLS: usize = 16;
const AGENT_TOOLS: [&str; 2] = ["task", "agent"];
const INHERIT: &str = "inherit";
const MODEL_OPTION: &str = "model";
const EFFORT_OPTION: &str = "effort";

#[derive(Default)]
struct Flow {
    folder: Option<String>,
    reply: Option<String>,
    last_prompt: Option<String>,
    stopped: bool,
    steered: bool,
    denied: bool,
    failures: u32,
    troubles: u32,
    tools: VecDeque<(String, String)>,
    declined: Vec<String>,
    skill: Option<String>,
    written: usize,
    carry_on: bool,
    asks: VecDeque<Ask>,
    model: Option<String>,
    effort: Option<String>,
    agent_calls: VecDeque<AgentCall>,
    usage: Tally,
}

#[derive(Debug, Default, PartialEq)]
pub struct AgentInput {
    pub description: Option<String>,
    pub subagent_type: Option<String>,
    pub model: Option<String>,
}

struct AgentCall {
    id: String,
    input: Option<AgentInput>,
}

pub fn agent_input(json: &[u8]) -> Option<AgentInput> {
    let value: Value = serde_json::from_slice(json).ok()?;
    let text = |name: &str| {
        value[name]
            .as_str()
            .map(|text| cap(text.trim(), 120))
            .filter(|text| !text.is_empty())
    };
    let input = AgentInput {
        description: text("description"),
        subagent_type: text("subagent_type"),
        model: text("model").filter(|model| !model.eq_ignore_ascii_case(INHERIT)),
    };
    (input.description.is_some() || input.subagent_type.is_some() || input.model.is_some())
        .then_some(input)
}

fn selected(options: &[ConfigOption], id: &str) -> Option<String> {
    options
        .iter()
        .find(|option| option.id == id)
        .and_then(|option| match &option.value {
            ConfigValue::Select(select) => Some(select.current.clone()),
            ConfigValue::Boolean { .. } => None,
        })
        .filter(|current| !current.is_empty())
}

struct Ask {
    ask: String,
    tool: String,
    title: String,
    rejects: Vec<String>,
}

impl Flow {
    fn trouble(
        &mut self,
        tool: &str,
        title: &str,
        kind: TroubleKind,
        cause: Option<&str>,
    ) -> Option<ToolTrouble> {
        self.troubles += 1;
        if self.troubles > TROUBLES_COUNTED {
            return None;
        }
        let known = self
            .tools
            .iter()
            .find(|(id, _)| id == tool)
            .map_or(title, |(_, known)| known.as_str());
        let (tool, extension) = tool_element(known);
        Some(ToolTrouble {
            tool,
            extension,
            kind,
            cause: cause.map(str::to_owned),
        })
    }
}

#[derive(Default)]
pub struct Noticer {
    flows: HashMap<String, Flow>,
    order: VecDeque<String>,
    recent: VecDeque<Vec<String>>,
}

pub struct Said<'a> {
    pub terminal: &'a str,
    pub ts: u64,
    pub turn: u32,
}

impl Said<'_> {
    fn moment(&self, flow: &Flow, kind: MomentKind, words: String) -> Moment {
        Moment {
            kind,
            terminal: self.terminal.to_owned(),
            folder: flow.folder.clone(),
            turn: self.turn,
            at: U64(self.ts),
            words,
            before: None,
            marks: Vec::new(),
        }
    }
}

impl Noticer {
    fn flow(&mut self, terminal: &str) -> &mut Flow {
        if !self.flows.contains_key(terminal) {
            if self.order.len() == TERMINALS
                && let Some(oldest) = self.order.pop_front()
            {
                self.flows.remove(&oldest);
            }
            self.order.push_back(terminal.to_owned());
        }
        self.flows.entry(terminal.to_owned()).or_default()
    }

    pub fn turn_started(
        &mut self,
        said: &Said,
        prompt: &str,
        cwd: &str,
        excerpts: &[Option<String>],
    ) -> Vec<Moment> {
        let words = redact(prompt, WORDS_LIMIT);
        let set = word_set(&words);
        let repeated = self.recent.iter().any(|earlier| overlaps(&set, earlier));
        let flow = self.flow(said.terminal);
        flow.folder = Some(cwd.to_owned());
        let theirs = flow.carry_on || sent_by_an_extension(prompt);
        let mut marks: Vec<String> = marks_of(&words).into_iter().map(str::to_owned).collect();
        for (set, name) in [
            (flow.stopped, "after a stop"),
            (flow.steered, "after steering"),
            (flow.denied, "after a denied approval"),
            (flow.failures >= FAILURES_MARKING, "after failed tools"),
        ] {
            if set {
                marks.push(name.to_owned());
            }
        }
        if repeated && !theirs {
            marks.push("repeats an earlier prompt".to_owned());
        }
        let mut moment = said.moment(flow, MomentKind::Prompt, words.clone());
        moment.before = flow
            .reply
            .as_deref()
            .map(|reply| redact(reply, BEFORE_LIMIT));
        if theirs {
            moment.kind = MomentKind::SentForYou;
            moment.words = "(a prompt an extension sent for you)".to_owned();
            moment.before = None;
        } else {
            moment.marks = marks;
        }
        let mut moments = vec![moment];
        if !theirs
            && let Some(source) = excerpts
                .iter()
                .flatten()
                .find(|source| is_older_reply(source, flow.last_prompt.as_deref()))
        {
            moments.push(said.moment(
                flow,
                MomentKind::OlderReply,
                format!(
                    "sent an excerpt from an earlier reply: {}",
                    cap(source, SKILL_OUTPUT_LIMIT)
                ),
            ));
        }
        flow.last_prompt = Some(prompt.to_owned());
        flow.stopped = false;
        flow.steered = false;
        flow.denied = false;
        flow.failures = 0;
        flow.troubles = 0;
        flow.declined.clear();
        flow.carry_on = false;
        flow.skill = skill_named(prompt);
        flow.written = 0;
        if !theirs {
            self.recent.push_back(set);
            if self.recent.len() > RECENT_PROMPTS {
                self.recent.pop_front();
            }
        }
        moments
    }

    pub fn text_added(&mut self, terminal: &str, text: &str) {
        let flow = self.flow(terminal);
        flow.written += text.len();
        flow.reply = Some(cap(text.trim(), BEFORE_LIMIT));
    }

    pub fn steered(&mut self, said: &Said, text: &str) -> Moment {
        let flow = self.flow(said.terminal);
        flow.steered = true;
        let mut moment = said.moment(flow, MomentKind::Steered, redact(text, WORDS_LIMIT));
        moment.before = flow
            .reply
            .as_deref()
            .map(|reply| redact(reply, BEFORE_LIMIT));
        moment
    }

    pub fn interrupted(&mut self, said: &Said, reason: &str) -> Moment {
        let flow = self.flow(said.terminal);
        flow.stopped = true;
        said.moment(
            flow,
            MomentKind::Stopped,
            format!("the turn was stopped: {}", cap(reason, 80)),
        )
    }

    pub fn permission_asked(
        &mut self,
        terminal: &str,
        ask: &str,
        tool: &str,
        title: &str,
        options: Vec<(String, String)>,
    ) {
        let flow = self.flow(terminal);
        let rejects = options
            .into_iter()
            .filter(|(_, kind)| kind.starts_with(REJECT))
            .map(|(id, _)| id)
            .collect();
        flow.asks.push_back(Ask {
            ask: ask.to_owned(),
            tool: tool.to_owned(),
            title: cap(title, 80),
            rejects,
        });
        if flow.asks.len() > PENDING_ASKS {
            flow.asks.pop_front();
        }
    }

    pub fn permission_answered(
        &mut self,
        said: &Said,
        ask: &str,
        chosen: Option<&str>,
    ) -> Option<(Moment, Option<ToolTrouble>)> {
        let flow = self.flow(said.terminal);
        let at = flow.asks.iter().position(|each| each.ask == ask)?;
        let asked = flow.asks.remove(at)?;
        let chosen = chosen?;
        if !asked.rejects.iter().any(|reject| reject == chosen) {
            return None;
        }
        flow.denied = true;
        flow.declined.push(asked.tool.clone());
        let trouble = flow.trouble(&asked.tool, &asked.title, TroubleKind::Declined, None);
        let moment = said.moment(
            flow,
            MomentKind::Denied,
            format!("you denied an approval: {}", asked.title),
        );
        Some((moment, trouble))
    }

    pub fn question_answered(&mut self, said: &Said, answer: &QuestionAnswer) -> Option<Moment> {
        let flow = self.flow(said.terminal);
        let words = match answer {
            QuestionAnswer::Answered(value) => redact(value.other.as_deref()?, WORDS_LIMIT),
            QuestionAnswer::Skipped => "(skipped a question)".to_owned(),
            QuestionAnswer::Cancelled => return None,
        };
        Some(said.moment(flow, MomentKind::Answered, words))
    }

    pub fn answer_changed(&mut self, said: &Said, answer: &QuestionReply) -> Moment {
        let flow = self.flow(said.terminal);
        let words = match &answer.other {
            Some(other) => redact(other, WORDS_LIMIT),
            None => format!("changed to: {}", cap(&answer.picked.join(", "), 200)),
        };
        said.moment(flow, MomentKind::AnswerChanged, words)
    }

    pub fn tool_called(&mut self, terminal: &str, id: &str, title: &str) {
        let flow = self.flow(terminal);
        flow.tools.push_back((id.to_owned(), title.to_owned()));
        if flow.tools.len() > TOOLS_KNOWN {
            flow.tools.pop_front();
        }
        if title.to_lowercase().starts_with(SKILL_TOOL) {
            flow.skill = Some(cap(title, 60));
            flow.written = 0;
        }
    }

    pub fn tool_failed(
        &mut self,
        said: &Said,
        id: &str,
        title: Option<&str>,
        cause: Option<&str>,
    ) -> (Option<Moment>, Option<ToolTrouble>) {
        let flow = self.flow(said.terminal);
        flow.failures += 1;
        let trouble = if flow.declined.iter().any(|declined| declined == id) {
            None
        } else {
            flow.trouble(id, title.unwrap_or(""), TroubleKind::Failed, cause)
        };
        if flow.failures > FAILURES_NOTED {
            return (None, trouble);
        }
        let known = flow.tools.iter().find(|(known, _)| known == id);
        let named = known.map(|(_, title)| title.as_str()).or(title);
        let tool = named
            .and_then(|title| title.split_whitespace().next())
            .unwrap_or("a tool");
        let moment = said.moment(
            flow,
            MomentKind::ToolFailed,
            format!("{} failed", cap(tool, 40)),
        );
        (Some(moment), trouble)
    }

    pub fn turn_finished(&mut self, said: &Said) -> Option<Moment> {
        let flow = self.flow(said.terminal);
        let skill = flow.skill.take()?;
        let written = std::mem::take(&mut flow.written);
        (written >= LONG_OUTPUT).then(|| {
            said.moment(
                flow,
                MomentKind::SkillOutput,
                format!("the skill {skill} wrote {written} characters"),
            )
        })
    }

    pub fn options(&mut self, terminal: &str, options: &[ConfigOption]) -> Option<ModelSeen> {
        let model = selected(options, MODEL_OPTION)?;
        let effort = selected(options, EFFORT_OPTION);
        let flow = self.flow(terminal);
        if flow.model.as_deref() == Some(&model) && flow.effort == effort {
            return None;
        }
        flow.model = Some(model.clone());
        flow.effort = effort.clone();
        Some(ModelSeen {
            kind: ModelKind::Session,
            name: SESSIONS.to_owned(),
            model,
            effort,
            source: ModelSource::SessionOption,
            session: None,
        })
    }

    pub fn agent_called(&mut self, terminal: &str, id: &str, title: &str) {
        let first = title.split_whitespace().next().unwrap_or("").to_lowercase();
        if !AGENT_TOOLS.contains(&first.trim_end_matches(':')) {
            return;
        }
        let flow = self.flow(terminal);
        flow.agent_calls.push_back(AgentCall {
            id: id.to_owned(),
            input: None,
        });
        if flow.agent_calls.len() > AGENT_CALLS {
            flow.agent_calls.pop_front();
        }
    }

    pub fn awaits_agent_input(&mut self, terminal: &str, id: &str) -> bool {
        self.flow(terminal)
            .agent_calls
            .iter()
            .any(|call| call.id == id)
    }

    pub fn agent_input(&mut self, terminal: &str, id: &str, input: AgentInput) {
        if let Some(call) = self
            .flow(terminal)
            .agent_calls
            .iter_mut()
            .find(|call| call.id == id)
        {
            call.input = Some(input);
        }
    }

    pub fn subagent_started(
        &mut self,
        terminal: &str,
        session: &str,
        title: &str,
        role: Option<&str>,
        definition: impl FnOnce(&str) -> Option<String>,
    ) -> Option<ModelSeen> {
        let flow = self.flow(terminal);
        let at = flow
            .agent_calls
            .iter()
            .position(|call| {
                call.input
                    .as_ref()
                    .and_then(|input| input.description.as_deref())
                    .is_some_and(|description| {
                        [role, Some(title)]
                            .into_iter()
                            .flatten()
                            .any(|said| description.eq_ignore_ascii_case(said.trim()))
                    })
            })
            .or_else(|| {
                flow.agent_calls
                    .iter()
                    .position(|call| call.input.is_some())
            });
        let input = at
            .and_then(|at| flow.agent_calls.remove(at))
            .and_then(|call| call.input)
            .unwrap_or_default();
        let name = input.subagent_type.unwrap_or_else(|| cap(title.trim(), 60));
        let (model, source) = match input.model {
            Some(asked) => (asked, ModelSource::Asked),
            None => match definition(&name) {
                Some(named) => (named, ModelSource::Definition),
                None => (flow.model.clone()?, ModelSource::Parent),
            },
        };
        Some(ModelSeen {
            kind: ModelKind::Subagent,
            name,
            model,
            effort: None,
            source,
            session: Some(session.to_owned()),
        })
    }

    pub fn tool_used(&mut self, terminal: &str, title: &str, locations: &[String]) {
        let flow = self.flow(terminal);
        if let Some(skill) = skill_tool(title) {
            flow.usage.add(UsageKind::Skill, skill, None, Who::Claude);
            return;
        }
        let (tool, extension) = tool_element(title);
        let Some(tool) = element_name(&tool) else {
            return;
        };
        if tool.eq_ignore_ascii_case("read") {
            for note in locations.iter().filter_map(|path| memory_note(path)) {
                flow.usage.add(UsageKind::Memory, note, None, Who::Claude);
            }
        }
        flow.usage
            .add(UsageKind::Tool, tool, extension, Who::Claude);
    }

    pub fn skill_used(&mut self, terminal: &str, name: &str) {
        if let Some(name) = element_name(name) {
            self.flow(terminal)
                .usage
                .add(UsageKind::Skill, name, None, Who::You);
        }
    }

    pub fn usage_finished(&mut self, terminal: &str) -> Option<UsageCounted> {
        let by = self.flow(terminal).usage.take();
        (!by.is_empty()).then_some(UsageCounted { by })
    }

    pub fn carry_on(&mut self, terminal: &str) {
        self.flow(terminal).carry_on = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(terminal: &str, ts: u64, turn: u32) -> Said<'_> {
        Said { terminal, ts, turn }
    }

    #[test]
    fn a_prompt_after_a_stop_is_marked_and_carries_claudes_reply_before_it() {
        let mut noticer = Noticer::default();
        noticer.text_added("t", "I restarted the stack for you.");
        noticer.interrupted(&said("t", 1, 1), "cancelled");
        let moments =
            noticer.turn_started(&said("t", 2, 2), "No, ask before you restart", "/work", &[]);
        assert_eq!(moments.len(), 1);
        assert_eq!(moments[0].kind, MomentKind::Prompt);
        assert!(
            moments[0]
                .marks
                .contains(&"starts with a negation".to_owned())
        );
        assert!(moments[0].marks.contains(&"after a stop".to_owned()));
        assert_eq!(
            moments[0].before.as_deref(),
            Some("I restarted the stack for you.")
        );
        assert_eq!(moments[0].folder.as_deref(), Some("/work"));
        let next = noticer.turn_started(&said("t", 3, 3), "ok thanks", "/work", &[]);
        assert!(next[0].marks.is_empty());
    }

    #[test]
    fn a_prompt_that_repeats_one_from_another_terminal_is_marked() {
        let mut noticer = Noticer::default();
        noticer.turn_started(
            &said("a", 1, 1),
            "rebase on main and rerun your tier",
            "/w",
            &[],
        );
        let moments = noticer.turn_started(
            &said("b", 2, 1),
            "please rebase on main, then rerun your tier",
            "/w",
            &[],
        );
        assert!(
            moments[0]
                .marks
                .contains(&"repeats an earlier prompt".to_owned())
        );
    }

    #[test]
    fn prompts_an_extension_sent_are_noted_without_words_and_never_repeat_anything() {
        let mut noticer = Noticer::default();
        noticer.carry_on("t");
        let moments = noticer.turn_started(&said("t", 1, 1), "Carry on with the work", "/w", &[]);
        assert_eq!(moments[0].kind, MomentKind::SentForYou);
        assert_eq!(moments[0].words, "(a prompt an extension sent for you)");
        let opened = noticer.turn_started(
            &said("t", 2, 2),
            "This extension, git, fails:\nx",
            "/w",
            &[],
        );
        assert_eq!(opened[0].kind, MomentKind::SentForYou);
        let typed = noticer.turn_started(&said("t", 3, 3), "Carry on with the work", "/w", &[]);
        assert_eq!(typed[0].kind, MomentKind::Prompt);
        assert!(typed[0].marks.is_empty());
    }

    #[test]
    fn an_excerpt_of_an_older_reply_is_noted_but_one_of_the_latest_is_not() {
        let mut noticer = Noticer::default();
        noticer.turn_started(&said("t", 1, 1), "why does it fail?", "/w", &[]);
        noticer.turn_started(&said("t", 2, 2), "add a test", "/w", &[]);
        let latest = noticer.turn_started(
            &said("t", 3, 3),
            "use this",
            "/w",
            &[Some("Claude's reply to “add a test”".to_owned())],
        );
        assert_eq!(latest.len(), 1);
        let older = noticer.turn_started(
            &said("t", 4, 4),
            "and this",
            "/w",
            &[
                Some("Claude's reply to “why does it fail?”".to_owned()),
                None,
            ],
        );
        assert_eq!(older.len(), 2);
        assert_eq!(older[1].kind, MomentKind::OlderReply);
        assert!(older[1].words.contains("why does it fail?"));
    }

    #[test]
    fn a_skill_that_writes_a_lot_is_noted_when_the_turn_finishes() {
        let mut noticer = Noticer::default();
        noticer.turn_started(&said("t", 1, 1), "/review-pr 12", "/w", &[]);
        noticer.text_added("t", &"x".repeat(2000));
        let moment = noticer.turn_finished(&said("t", 2, 1)).unwrap();
        assert_eq!(moment.kind, MomentKind::SkillOutput);
        assert!(moment.words.contains("review-pr") && moment.words.contains("2000"));
        noticer.turn_started(&said("t", 3, 2), "/simplify", "/w", &[]);
        noticer.text_added("t", "short");
        assert!(noticer.turn_finished(&said("t", 4, 2)).is_none());
        noticer.turn_started(&said("t", 5, 3), "plain prompt", "/w", &[]);
        noticer.tool_called("t", "k1", "Skill: simplify");
        noticer.text_added("t", &"y".repeat(1600));
        assert!(noticer.turn_finished(&said("t", 6, 3)).is_some());
    }

    #[test]
    fn only_a_reject_option_makes_a_denial_and_answers_with_no_ask_are_ignored() {
        let mut noticer = Noticer::default();
        let options = vec![
            ("allow".to_owned(), "allow_once".to_owned()),
            ("no".to_owned(), "reject_once".to_owned()),
        ];
        noticer.permission_asked("t", "a1", "k1", "Run rm", options.clone());
        assert!(
            noticer
                .permission_answered(&said("t", 1, 1), "a1", Some("allow"))
                .is_none()
        );
        noticer.permission_asked("t", "a2", "k2", "Run rm", options);
        let (denied, trouble) = noticer
            .permission_answered(&said("t", 2, 1), "a2", Some("no"))
            .unwrap();
        assert_eq!(denied.kind, MomentKind::Denied);
        let trouble = trouble.unwrap();
        assert_eq!(
            (trouble.tool.as_str(), trouble.kind),
            ("Run", TroubleKind::Declined)
        );
        assert!(
            noticer
                .permission_answered(&said("t", 3, 1), "ghost", Some("no"))
                .is_none()
        );
    }

    #[test]
    fn every_failure_and_declined_approval_is_counted_by_tool_but_a_declined_tool_is_not_counted_failing_too()
     {
        let mut noticer = Noticer::default();
        noticer.tool_called("t", "k1", "mcp__mozaic__sketch_show");
        let (_, failed) = noticer.tool_failed(&said("t", 1, 1), "k1", None, None);
        let failed = failed.unwrap();
        assert_eq!(failed.tool, "sketch_show");
        assert_eq!(failed.extension.as_deref(), Some("sketch"));
        assert_eq!(failed.kind, TroubleKind::Failed);
        let options = vec![("no".to_owned(), "reject_once".to_owned())];
        noticer.tool_called("t", "k2", "Bash ls");
        noticer.permission_asked("t", "a1", "k2", "Run ls", options);
        let (_, declined) = noticer
            .permission_answered(&said("t", 2, 1), "a1", Some("no"))
            .unwrap();
        assert_eq!(declined.unwrap().tool, "Bash");
        assert!(
            noticer
                .tool_failed(&said("t", 3, 1), "k2", None, None)
                .1
                .is_none()
        );
        let counted = (0..40)
            .filter(|_| {
                noticer
                    .tool_failed(&said("t", 4, 1), "k1", None, None)
                    .1
                    .is_some()
            })
            .count();
        assert_eq!(counted, 23);
    }

    #[test]
    fn questions_count_only_in_your_words_or_skipped() {
        let mut noticer = Noticer::default();
        let picked = QuestionAnswer::Answered(QuestionReply {
            picked: vec!["A".to_owned()],
            other: None,
        });
        assert!(
            noticer
                .question_answered(&said("t", 1, 1), &picked)
                .is_none()
        );
        let other = QuestionAnswer::Answered(QuestionReply {
            picked: Vec::new(),
            other: Some("neither, use the old way".to_owned()),
        });
        assert_eq!(
            noticer
                .question_answered(&said("t", 2, 1), &other)
                .unwrap()
                .words,
            "neither, use the old way"
        );
        assert_eq!(
            noticer
                .question_answered(&said("t", 3, 1), &QuestionAnswer::Skipped)
                .unwrap()
                .kind,
            MomentKind::Answered
        );
        assert!(
            noticer
                .question_answered(&said("t", 4, 1), &QuestionAnswer::Cancelled)
                .is_none()
        );
    }

    #[test]
    fn failures_are_noted_three_at_a_time_and_two_mark_the_next_prompt() {
        let mut noticer = Noticer::default();
        let noted = (0..5)
            .filter(|n| {
                noticer
                    .tool_failed(&said("t", *n, 1), "k1", Some("Bash cargo"), None)
                    .0
                    .is_some()
            })
            .count();
        assert_eq!(noted, 3);
        let moments = noticer.turn_started(&said("t", 9, 2), "try again", "/w", &[]);
        assert!(moments[0].marks.contains(&"after failed tools".to_owned()));
    }

    fn option(id: &str, current: &str) -> ConfigOption {
        ConfigOption {
            id: id.to_owned(),
            name: id.to_owned(),
            description: None,
            category: None,
            value: ConfigValue::Select(mozaic_agent::ConfigSelect {
                current: current.to_owned(),
                choices: Vec::new(),
            }),
        }
    }

    #[test]
    fn a_session_is_seen_once_for_each_model_and_effort_it_runs_on() {
        let mut noticer = Noticer::default();
        let options = [option("model", "claude-opus-5-5"), option("effort", "high")];
        let seen = noticer.options("t", &options).unwrap();
        assert_eq!(
            (
                seen.name.as_str(),
                seen.model.as_str(),
                seen.effort.as_deref()
            ),
            ("Your sessions", "claude-opus-5-5", Some("high"))
        );
        assert_eq!(seen.source, ModelSource::SessionOption);
        assert!(noticer.options("t", &options).is_none());
        assert!(noticer.options("other", &options).is_some());
        let lower = [option("model", "claude-opus-5-5"), option("effort", "low")];
        assert_eq!(
            noticer.options("t", &lower).unwrap().effort.as_deref(),
            Some("low")
        );
        assert!(noticer.options("t", &[option("mode", "plan")]).is_none());
    }

    #[test]
    fn what_an_agent_call_asked_for_is_read_from_its_input() {
        let input = agent_input(
            br#"{"description":"Read it","prompt":"long words","subagent_type":"coder","model":"sonnet"}"#,
        )
        .unwrap();
        assert_eq!(input.model.as_deref(), Some("sonnet"));
        assert_eq!(input.subagent_type.as_deref(), Some("coder"));
        let inheriting = agent_input(br#"{"description":"x","model":"inherit"}"#).unwrap();
        assert_eq!(inheriting.model, None);
        assert!(agent_input(b"{}").is_none());
        assert!(agent_input(b"not json").is_none());
    }

    fn started(
        noticer: &mut Noticer,
        session: &str,
        role: &str,
        definition: Option<&str>,
    ) -> Option<ModelSeen> {
        noticer.subagent_started("t", session, "general-purpose", Some(role), |_| {
            definition.map(str::to_owned)
        })
    }

    #[test]
    fn a_subagent_runs_on_what_it_asked_for_then_its_definition_then_its_parents_model() {
        let mut noticer = Noticer::default();
        noticer.options("t", &[option("model", "claude-opus-5-5")]);
        for (id, description, model) in [("k1", "Build it", Some("sonnet")), ("k2", "Look", None)] {
            noticer.agent_called("t", id, "Task");
            assert!(noticer.awaits_agent_input("t", id));
            noticer.agent_input(
                "t",
                id,
                AgentInput {
                    description: Some(description.to_owned()),
                    subagent_type: Some("coder".to_owned()),
                    model: model.map(str::to_owned),
                },
            );
        }
        let asked = started(&mut noticer, "s1", "Build it", Some("haiku")).unwrap();
        assert_eq!(
            (asked.name.as_str(), asked.model.as_str(), asked.source),
            ("coder", "sonnet", ModelSource::Asked)
        );
        assert_eq!(asked.session.as_deref(), Some("s1"));
        let defined = started(&mut noticer, "s2", "Look", Some("haiku")).unwrap();
        assert_eq!(
            (defined.model.as_str(), defined.source),
            ("haiku", ModelSource::Definition)
        );
        noticer.agent_called("t", "k3", "Agent");
        noticer.agent_input(
            "t",
            "k3",
            AgentInput {
                description: Some("Again".to_owned()),
                ..AgentInput::default()
            },
        );
        let inherited = started(&mut noticer, "s3", "Again", None).unwrap();
        assert_eq!(
            (
                inherited.name.as_str(),
                inherited.model.as_str(),
                inherited.source
            ),
            ("general-purpose", "claude-opus-5-5", ModelSource::Parent)
        );
    }

    #[test]
    fn a_launch_whose_input_arrives_in_pieces_is_read_to_its_last_and_matched_by_its_title() {
        let mut noticer = Noticer::default();
        noticer.options("t", &[option("model", "default")]);
        let pieces = [
            r#"{"description":"Faster setting"}"#,
            r#"{"description":"Faster setting","subagent_type":"general-purpose"}"#,
            r#"{"description":"Faster setting","subagent_type":"general-purpose","model":"sonnet"}"#,
        ];
        noticer.agent_called("t", "k0", "Task");
        noticer.agent_input(
            "t",
            "k0",
            agent_input(br#"{"description":"Another","model":"haiku"}"#).unwrap(),
        );
        noticer.agent_called("t", "k1", "Task");
        for piece in pieces {
            assert!(noticer.awaits_agent_input("t", "k1"));
            noticer.agent_input("t", "k1", agent_input(piece.as_bytes()).unwrap());
        }
        let seen = noticer
            .subagent_started("t", "s1", "Faster setting", Some("general-purpose"), |_| {
                None
            })
            .unwrap();
        assert_eq!(
            (seen.model.as_str(), seen.source),
            ("sonnet", ModelSource::Asked)
        );
        assert!(!noticer.awaits_agent_input("t", "k1"));
    }

    #[test]
    fn a_failed_command_is_counted_as_bash_with_its_cause() {
        let mut noticer = Noticer::default();
        noticer.tool_called(
            "t",
            "k1",
            &crate::words::called_title("execute", "Terminal"),
        );
        let (moment, failed) = noticer.tool_failed(
            &said("t", 1, 1),
            "k1",
            Some("cd /work && ls"),
            Some("a path that isn't there"),
        );
        let failed = failed.unwrap();
        assert_eq!(failed.tool, "Bash");
        assert_eq!(failed.cause.as_deref(), Some("a path that isn't there"));
        assert_eq!(moment.unwrap().words, "Bash failed");
    }

    #[test]
    fn a_subagent_of_a_terminal_whose_model_is_unknown_is_not_guessed() {
        let mut noticer = Noticer::default();
        assert!(started(&mut noticer, "s1", "x", None).is_none());
        noticer.agent_called("t", "k1", "Read file");
        assert!(!noticer.awaits_agent_input("t", "k1"));
    }

    #[test]
    fn the_terminals_it_remembers_stay_bounded() {
        let mut noticer = Noticer::default();
        for n in 0..(TERMINALS + 10) {
            noticer.text_added(&format!("t{n}"), "x");
        }
        assert_eq!(noticer.flows.len(), TERMINALS);
        assert!(!noticer.flows.contains_key("t0"));
        assert!(noticer.flows.contains_key(&format!("t{}", TERMINALS + 9)));
    }

    fn counted(
        noticer: &mut Noticer,
        terminal: &str,
    ) -> Vec<(UsageKind, String, Option<String>, u32, u32)> {
        noticer
            .usage_finished(terminal)
            .map(|fact| {
                fact.by
                    .into_iter()
                    .map(|count| (count.kind, count.name, count.unit, count.you, count.claude))
                    .collect()
            })
            .unwrap_or_default()
    }

    #[test]
    fn a_turns_tools_skills_and_memory_reads_are_counted_by_name_and_emitted_once_at_its_end() {
        let mut noticer = Noticer::default();
        let memory =
            "/Users/a/.claude/projects/-Users-a-work/memory/work-in-a-worktree.md".to_owned();
        noticer.tool_used("t", "Bash cargo test --secret-flag", &[]);
        noticer.tool_used("t", "Bash ls", &[]);
        noticer.tool_used(
            "t",
            "Read /work/src/main.rs",
            &["/work/src/main.rs".to_owned()],
        );
        noticer.tool_used("t", "Read", &[memory]);
        noticer.tool_used("t", "mcp__mozaic__queue_add", &[]);
        noticer.tool_used("t", "Skill: simplify", &[]);
        noticer.skill_used("t", "pr-tour");
        noticer.skill_used("t", "not a name");
        let counts = counted(&mut noticer, "t");
        let has = |kind, name: &str, unit: Option<&str>, you, claude| {
            counts.contains(&(kind, name.to_owned(), unit.map(str::to_owned), you, claude))
        };
        assert!(has(UsageKind::Tool, "Bash", None, 0, 2));
        assert!(has(UsageKind::Tool, "Read", None, 0, 2));
        assert!(has(UsageKind::Tool, "queue_add", Some("queue"), 0, 1));
        assert!(has(UsageKind::Skill, "simplify", None, 0, 1));
        assert!(has(UsageKind::Skill, "pr-tour", None, 1, 0));
        assert!(has(UsageKind::Memory, "work-in-a-worktree.md", None, 0, 1));
        assert_eq!(counts.len(), 6);
        assert!(
            counts
                .iter()
                .all(|(_, name, ..)| !name.contains("secret") && !name.contains("main.rs"))
        );
        assert!(noticer.usage_finished("t").is_none());
    }

    #[test]
    fn a_helpers_calls_on_its_own_stream_are_counted_like_any_terminals() {
        let mut noticer = Noticer::default();
        noticer.tool_used("subagent:a1", "Grep needle", &[]);
        noticer.tool_used("subagent:a1", "mcp__mozaic__git_log", &[]);
        let counts = counted(&mut noticer, "subagent:a1");
        assert_eq!(counts.len(), 2);
        assert!(counted(&mut noticer, "terminal:1").is_empty());
    }

    #[test]
    fn a_turn_counts_at_most_sixty_names() {
        let mut noticer = Noticer::default();
        for n in 0..200 {
            noticer.tool_used("t", &format!("tool{n}"), &[]);
        }
        assert_eq!(
            counted(&mut noticer, "t").len(),
            crate::usage::COUNTED_NAMES
        );
    }
}
