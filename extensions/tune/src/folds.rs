use mozaic_ui::Here;
use mozaic_wit_json::Event;
use serde::{Deserialize, Serialize};

use crate::checks::{change_text, yours};
use crate::counting::{self, KEPT_COMMANDS, KEPT_PAIRS, KEPT_PANELS};
use crate::findings;
use crate::flips::Flips;
use crate::ledger;
use crate::models;
use crate::mozaic_tune::{
    AppReply, AvailabilityNoted, Change, ClosedTerminalsReply, CommandTyped, CommandUsed, Counter,
    CounterKind, DigestReply, Fold, Held, KeepingNoted, Kept, Known, LastReviewReply, ModelSeen,
    ModelVerdict, MomentKind, MomentNoted, Observation, OpenReply, PageReply, PanelTitlesNoted,
    PanelsOpened, Proposal, ResearchFailed, ResearchFinished, ReviewFailed, ReviewFinished,
    ReviewNote, ReviewStarted, Revision, SentForYou, SettingNoted, TerminalClosed, TerminalNamed,
    TerminalOpened, ToolTrouble, TroubleKind, TuneUpApplied, TuneUpDenied, TuneUpReply,
    TuneUpRevised, TuneUpState, TuneUpUndone, TuneUpWatched, Upcasters, UsageCounted, UsageKept,
    UsageKind, UsageUnkept, UsageVerdict, UseCount, WorkspaceNamed, v0_1_0,
};
use crate::mozaic_tune::{ScriptsNoted, Trouble};
use crate::names::Names;
use crate::outcomes;
use crate::page::{self, View};
use crate::rooms::Rooms;
use crate::tidy;
use crate::trouble;
use crate::usage;
use crate::words::{SHELL_TOOL, element_name, shell_word, short_unit};

pub const KEPT_MOMENTS: usize = 400;
pub const KEPT_CHARS: usize = 60_000;
const KEPT_CLAUDES: usize = 6;
const KEPT_CLOSED: usize = 400;
const KEPT_TUNE_UPS: usize = 60;
const RELABEL_WITHIN_MS: u64 = 120_000;

#[derive(Default, Serialize, Deserialize)]
pub struct Tuning {
    next: u32,
    moments: Vec<Kept>,
    chars: usize,
    held: Vec<Held>,
    reviews: u32,
    last: Option<ReviewNote>,
    reviewing: bool,
    clock: u64,
    #[serde(default)]
    commands: Vec<Counter>,
    #[serde(default)]
    pairs: Vec<Counter>,
    #[serde(default)]
    panels: Vec<Counter>,
    #[serde(default)]
    named: Vec<(String, String)>,
    #[serde(default)]
    closed: Vec<String>,
    #[serde(default)]
    troubles: Vec<trouble::Tally>,
    #[serde(default)]
    observed: Vec<Observation>,
    #[serde(default)]
    models: models::Ledger,
    #[serde(default)]
    verdicts: Vec<ModelVerdict>,
    #[serde(default)]
    checked: Option<u64>,
    #[serde(default)]
    usage: usage::Ledger,
    #[serde(default)]
    usage_verdicts: Vec<UsageVerdict>,
    #[serde(default)]
    usage_checked: Option<u64>,
    #[serde(default)]
    keeping: Option<String>,
    #[serde(default)]
    ideas_checked: Option<u64>,
    findings: findings::Ledger,
    #[serde(default)]
    research_checked: Option<u64>,
    #[serde(default)]
    rules: tidy::Ledger,
    #[serde(default)]
    flips: Flips,
    #[serde(default)]
    rooms: Rooms,
    #[serde(default)]
    names: Names,
}

fn weight(kept: &Kept) -> usize {
    kept.moment.words.chars().count()
        + kept
            .moment
            .before
            .as_ref()
            .map_or(0, |before| before.chars().count())
}

impl Tuning {
    fn tick(&mut self, ts: u64) {
        self.clock = self.clock.max(ts);
    }

    fn drop_oldest_moments(&mut self) {
        let mut cut = 0;
        while self.moments.len() - cut > KEPT_MOMENTS
            || (self.chars > KEPT_CHARS && self.moments.len() - cut > 1)
        {
            self.chars = self.chars.saturating_sub(weight(&self.moments[cut]));
            cut += 1;
        }
        self.moments.drain(..cut);
    }

    fn drop_oldest_tune_ups(&mut self) {
        while self.held.len() > KEPT_TUNE_UPS {
            let closed = self
                .held
                .iter()
                .position(|held| !matches!(held.state, TuneUpState::Open | TuneUpState::Applied(_)))
                .unwrap_or(0);
            self.held.remove(closed);
        }
    }

    fn hold(&mut self, proposals: Vec<Proposal>) {
        for proposal in proposals {
            if !self.held.iter().any(|held| held.proposal.id == proposal.id) {
                self.held.push(Held {
                    proposal,
                    state: TuneUpState::Open,
                    revision: None,
                    outcomes: None,
                });
            }
        }
        self.drop_oldest_tune_ups();
    }

    fn drawn(&self, chosen: Option<&str>) -> Vec<mozaic_ui::Block> {
        let noticed = self.counts();
        let rows = self.models.rows(self.clock);
        let usage = self.usage.rows(self.clock);
        let findings = self.findings.shown(self.clock);
        let daily = self.usage.daily(self.clock);
        let ready = crate::ideas::ready_with(&rows, &self.verdicts, self.checked, self.clock);
        page::app(&View {
            held: &self.held,
            last: self.last.as_ref(),
            reviewing: self.reviewing,
            clock: self.clock,
            noticed: &noticed,
            claudes: &self.claudes(),
            models: &rows,
            verdicts: &self.verdicts,
            checked: self.checked,
            usage: &usage,
            daily: &daily,
            keeping: self.keeping.as_deref(),
            findings: &findings,
            researched: self.research_checked,
            chosen,
            ideas_checked: self.ideas_checked,
            ideas_ready: ready,
        })
    }

    fn deciding(&mut self, id: &str, state: TuneUpState) -> Result<(), String> {
        let held = self
            .held
            .iter_mut()
            .find(|held| held.proposal.id == id)
            .ok_or_else(|| format!("no tune-up {id}"))?;
        held.state = state;
        Ok(())
    }

    fn claudes(&self) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = Vec::new();
        for kept in self.moments.iter().rev() {
            let moment = &kept.moment;
            if !yours(moment.kind)
                || found
                    .iter()
                    .any(|(terminal, _)| *terminal == moment.terminal)
                || self.closed.contains(&moment.terminal)
            {
                continue;
            }
            let given = self
                .named
                .iter()
                .find(|(terminal, _)| *terminal == moment.terminal)
                .map(|(_, name)| name.as_str());
            let place = given
                .or_else(|| {
                    moment
                        .folder
                        .as_deref()
                        .and_then(|folder| folder.rsplit('/').next())
                        .filter(|name| !name.is_empty())
                })
                .unwrap_or("a terminal");
            let same = found
                .iter()
                .filter(|(_, label)| label.starts_with(&format!("Claude in {place}")))
                .count();
            let label = match same {
                0 => format!("Claude in {place}"),
                again => format!("Claude in {place} ({})", again + 1),
            };
            found.push((moment.terminal.clone(), label));
            if found.len() == KEPT_CLAUDES {
                break;
            }
        }
        found
    }

    fn counts(&self) -> Vec<(MomentKind, u32)> {
        const KINDS: [MomentKind; 10] = [
            MomentKind::Prompt,
            MomentKind::SentForYou,
            MomentKind::Steered,
            MomentKind::Stopped,
            MomentKind::Denied,
            MomentKind::Answered,
            MomentKind::AnswerChanged,
            MomentKind::ToolFailed,
            MomentKind::OlderReply,
            MomentKind::SkillOutput,
        ];
        KINDS
            .iter()
            .map(|kind| {
                let count = self
                    .moments
                    .iter()
                    .filter(|kept| kept.moment.kind == *kind)
                    .count();
                (*kind, count as u32)
            })
            .collect()
    }
}

impl Fold for Tuning {
    fn moment_noted(&mut self, event: Event<MomentNoted>) -> Result<(), String> {
        self.tick(event.ts);
        let kept = Kept {
            id: self.next,
            moment: event.payload.moment,
        };
        self.next += 1;
        self.chars += weight(&kept);
        self.moments.push(kept);
        self.drop_oldest_moments();
        Ok(())
    }

    fn tool_trouble(&mut self, event: Event<ToolTrouble>) -> Result<(), String> {
        self.tick(event.ts);
        trouble::bump(&mut self.troubles, event.payload, event.ts);
        Ok(())
    }

    fn model_seen(&mut self, event: Event<ModelSeen>) -> Result<(), String> {
        self.tick(event.ts);
        self.models.bump(event.payload, event.ts);
        Ok(())
    }

    fn usage_counted(&mut self, event: Event<UsageCounted>) -> Result<(), String> {
        self.tick(event.ts);
        self.usage.count(event.payload.by, event.ts);
        Ok(())
    }

    fn command_used(&mut self, event: Event<CommandUsed>) -> Result<(), String> {
        self.tick(event.ts);
        let CommandUsed { pkg, id } = event.payload;
        let unit = short_unit(&pkg);
        if let Some(name) = crate::words::scoped(&unit, &id) {
            let count = UseCount {
                kind: UsageKind::Command,
                name,
                unit: Some(unit),
                you: 1,
                claude: 0,
            };
            self.usage.count(vec![count], event.ts);
        }
        Ok(())
    }

    fn availability_noted(&mut self, event: Event<AvailabilityNoted>) -> Result<(), String> {
        self.tick(event.ts);
        let AvailabilityNoted { kind, names } = event.payload;
        self.usage.available(kind, names, event.ts);
        Ok(())
    }

    fn scripts_noted(&mut self, event: Event<ScriptsNoted>) -> Result<(), String> {
        self.tick(event.ts);
        self.usage.scripts_noted(event.payload.names, event.ts);
        let usage = &self.usage;
        self.held.retain(|held| {
            !matches!(held.state, TuneUpState::Open)
                || suggested_script(&held.proposal).is_none_or(|name| usage.still_saved(name))
        });
        Ok(())
    }

    fn usage_kept(&mut self, event: Event<UsageKept>) -> Result<(), String> {
        self.tick(event.ts);
        self.usage.keep(event.payload.row, event.payload.reason);
        self.keeping = None;
        Ok(())
    }

    fn keeping_noted(&mut self, event: Event<KeepingNoted>) -> Result<(), String> {
        self.tick(event.ts);
        self.keeping = event.payload.row;
        Ok(())
    }

    fn usage_unkept(&mut self, event: Event<UsageUnkept>) -> Result<(), String> {
        self.tick(event.ts);
        self.usage.unkeep(&event.payload.row);
        Ok(())
    }

    fn command_typed(&mut self, event: Event<CommandTyped>) -> Result<(), String> {
        self.tick(event.ts);
        let CommandTyped {
            line,
            folder,
            after,
        } = event.payload;
        if let Some(earlier) = after {
            counting::bump(
                &mut self.pairs,
                KEPT_PAIRS,
                CounterKind::Pair,
                vec![earlier, line.clone()],
                Some(folder.clone()),
                event.ts,
            );
        }
        counting::bump(
            &mut self.commands,
            KEPT_COMMANDS,
            CounterKind::Command,
            vec![line],
            Some(folder),
            event.ts,
        );
        Ok(())
    }

    fn setting_noted(&mut self, event: Event<SettingNoted>) -> Result<(), String> {
        self.tick(event.ts);
        let SettingNoted {
            pkg,
            key,
            value,
            label,
        } = event.payload;
        self.names.label(&pkg, &key, &label);
        self.flips.note(&pkg, &key, &value, event.ts);
        Ok(())
    }

    fn panel_titles_noted(&mut self, event: Event<PanelTitlesNoted>) -> Result<(), String> {
        self.tick(event.ts);
        self.names.titled(
            event
                .payload
                .titles
                .into_iter()
                .map(|each| (each.kind, each.title))
                .collect(),
        );
        Ok(())
    }

    fn workspace_named(&mut self, event: Event<WorkspaceNamed>) -> Result<(), String> {
        self.tick(event.ts);
        self.names
            .workspace(&event.payload.workspace, &event.payload.name);
        Ok(())
    }

    fn panels_opened(&mut self, event: Event<PanelsOpened>) -> Result<(), String> {
        self.tick(event.ts);
        let PanelsOpened { workspace, kind } = event.payload;
        self.rooms.opened(&workspace, &kind, event.ts);
        if let Some(name) = element_name(&kind) {
            let count = UseCount {
                kind: UsageKind::Panel,
                unit: Some(crate::words::kind_unit(&name)),
                name,
                you: 1,
                claude: 0,
            };
            self.usage.count(vec![count], event.ts);
        }
        counting::bump(
            &mut self.panels,
            KEPT_PANELS,
            CounterKind::Panel,
            vec![kind],
            Some(workspace),
            event.ts,
        );
        Ok(())
    }

    fn terminal_named(&mut self, event: Event<TerminalNamed>) -> Result<(), String> {
        let TerminalNamed { terminal, name } = event.payload;
        self.named.retain(|(named, _)| *named != terminal);
        if let Some(name) = name {
            self.named.push((terminal, name));
        }
        Ok(())
    }

    fn terminal_closed(&mut self, event: Event<TerminalClosed>) -> Result<(), String> {
        let terminal = event.payload.terminal;
        self.closed.retain(|closed| *closed != terminal);
        self.closed.push(terminal);
        if self.closed.len() > KEPT_CLOSED {
            self.closed.remove(0);
        }
        Ok(())
    }

    fn terminal_opened(&mut self, event: Event<TerminalOpened>) -> Result<(), String> {
        let terminal = event.payload.terminal;
        self.closed.retain(|closed| *closed != terminal);
        Ok(())
    }

    fn sent_for_you(&mut self, event: Event<SentForYou>) -> Result<(), String> {
        self.tick(event.ts);
        let SentForYou { terminal, at } = event.payload;
        let found = self.moments.iter_mut().rev().find(|kept| {
            kept.moment.terminal == terminal
                && kept.moment.kind == MomentKind::Prompt
                && kept.moment.at.0 <= at.0
                && at.0 - kept.moment.at.0 <= RELABEL_WITHIN_MS
        });
        if let Some(kept) = found {
            self.chars = self.chars.saturating_sub(weight(kept));
            kept.moment.kind = MomentKind::SentForYou;
            kept.moment.words = "(a prompt an extension sent for you)".to_owned();
            kept.moment.marks.clear();
            self.chars += weight(kept);
        }
        Ok(())
    }

    fn review_started(&mut self, event: Event<ReviewStarted>) -> Result<(), String> {
        self.tick(event.ts);
        self.reviews = self.reviews.max(event.payload.review);
        if !crate::ideas::is_ideas(event.payload.kind.as_deref()) {
            self.reviewing = true;
        }
        Ok(())
    }

    fn review_finished(&mut self, event: Event<ReviewFinished>) -> Result<(), String> {
        self.tick(event.ts);
        let finished = event.payload;
        self.reviews = self.reviews.max(finished.review);
        if crate::ideas::is_ideas(finished.kind.as_deref()) {
            self.ideas_checked = Some(event.ts);
            self.hold(finished.proposals);
            return Ok(());
        }
        self.reviewing = false;
        self.last = Some(ReviewNote {
            review: finished.review,
            at: mozaic_wit_json::U64(event.ts),
            read: finished.read,
            found: finished.proposals.len() as u32,
            note: finished.note,
            prompt: Some(finished.prompt),
            answer: Some(finished.answer),
            failed: None,
        });
        ledger::promote(&mut self.observed, &finished.proposals);
        for made in finished.observations.into_iter().flatten() {
            ledger::remember(&mut self.observed, made, event.ts);
        }
        if let Some(verdicts) = finished.model_verdicts {
            self.verdicts = verdicts;
            self.verdicts.truncate(models::KEPT_ROWS);
            self.checked = Some(event.ts);
        }
        if let Some(verdicts) = finished.usage_verdicts {
            self.usage_verdicts = verdicts;
            self.usage_verdicts.truncate(usage::CHECKED_ROWS);
            self.usage_checked = Some(event.ts);
        }
        for judged in finished.outcomes.into_iter().flatten() {
            if let Some(held) = self
                .held
                .iter_mut()
                .find(|held| held.proposal.id == judged.id)
            {
                outcomes::remember(held, judged.outcome);
            }
        }
        if let Some(read) = finished.rules {
            self.rules.note(read, event.ts);
        }
        self.hold(finished.proposals);
        Ok(())
    }

    fn research_finished(&mut self, event: Event<ResearchFinished>) -> Result<(), String> {
        self.tick(event.ts);
        self.findings.insert(event.payload.findings, event.ts);
        self.research_checked = Some(event.ts);
        Ok(())
    }

    fn research_failed(&mut self, event: Event<ResearchFailed>) -> Result<(), String> {
        self.tick(event.ts);
        Ok(())
    }

    fn review_failed(&mut self, event: Event<ReviewFailed>) -> Result<(), String> {
        self.tick(event.ts);
        self.reviews = self.reviews.max(event.payload.review);
        if crate::ideas::is_ideas(event.payload.kind.as_deref()) {
            return Ok(());
        }
        self.reviewing = false;
        self.last = Some(ReviewNote {
            review: event.payload.review,
            at: mozaic_wit_json::U64(event.ts),
            read: 0,
            found: 0,
            note: String::new(),
            prompt: None,
            answer: None,
            failed: Some(event.payload.reason),
        });
        Ok(())
    }

    fn tune_up_revised(&mut self, event: Event<TuneUpRevised>) -> Result<(), String> {
        self.tick(event.ts);
        let TuneUpRevised {
            id,
            comment,
            proposal,
            said,
        } = event.payload;
        let held = self
            .held
            .iter_mut()
            .find(|held| held.proposal.id == id)
            .ok_or_else(|| format!("no tune-up {id}"))?;
        let was = std::mem::replace(&mut held.proposal, proposal).change;
        held.revision = Some(Revision { comment, was, said });
        Ok(())
    }

    fn tune_up_applied(&mut self, event: Event<TuneUpApplied>) -> Result<(), String> {
        self.tick(event.ts);
        let TuneUpApplied { id, applied } = event.payload;
        let note = self
            .held
            .iter()
            .find_map(|held| match &held.proposal.change {
                Change::Memory(note) if held.proposal.id == id => element_name(&note.file),
                _ => None,
            });
        if let Some(name) = note {
            let written = crate::mozaic_tune::Available { name, unit: None };
            self.usage
                .available(UsageKind::Memory, vec![written], event.ts);
        }
        self.deciding(&id, TuneUpState::Applied(applied))
    }

    fn tune_up_denied(&mut self, event: Event<TuneUpDenied>) -> Result<(), String> {
        self.tick(event.ts);
        let TuneUpDenied { id, reason } = event.payload;
        self.deciding(&id, TuneUpState::Denied { value: reason })
    }

    fn tune_up_watched(&mut self, event: Event<TuneUpWatched>) -> Result<(), String> {
        self.tick(event.ts);
        self.deciding(&event.payload.id, TuneUpState::Watching)
    }

    fn tune_up_undone(&mut self, event: Event<TuneUpUndone>) -> Result<(), String> {
        self.tick(event.ts);
        self.deciding(&event.payload.id, TuneUpState::Undone)
    }

    fn app(&self) -> AppReply {
        self.drawn(None)
    }

    fn page(&self, here: Here) -> PageReply {
        self.drawn(here.chosen.as_deref())
    }

    fn open(&self) -> OpenReply {
        self.held
            .iter()
            .filter(|held| matches!(held.state, TuneUpState::Open))
            .count() as u32
    }

    fn closed_terminals(&self) -> ClosedTerminalsReply {
        self.closed.clone()
    }

    fn digest(&self) -> DigestReply {
        let mut more = self.flips.shown();
        more.extend(self.rooms.shown(self.clock));
        self.names.enrich(&mut more);
        let counters = counting::shown(
            &self.commands,
            &self.pairs,
            &self.panels,
            &self.moments,
            &more,
        );
        let words = usage::MomentWords::new(&self.moments);
        crate::mozaic_tune::Reading {
            moments: self.moments.clone(),
            known: self
                .held
                .iter()
                .map(|held| Known {
                    id: held.proposal.id.clone(),
                    title: held.proposal.title.clone(),
                    text: change_text(&held.proposal.change),
                    state: held.state.clone(),
                })
                .collect(),
            counters: counters.clone(),
            troubles: trouble::shown(&self.troubles, self.clock, |trouble| self.named(trouble)),
            models: self.models.rows(self.clock),
            recent_runs: self.models.recent_runs(),
            model_verdicts: self.verdicts.clone(),
            models_checked: self.checked.map(mozaic_wit_json::U64),
            usage: self.usage.shown(self.clock),
            usage_verdicts: self.usage_verdicts.clone(),
            usage_checked: self.usage_checked.map(mozaic_wit_json::U64),
            rules: usage::for_rules(
                &self.held,
                &words,
                &counters,
                &self.usage.rows(self.clock),
                self.clock,
            ),
            judging: outcomes::judging(&self.held, self.clock),
            rule_lines: self.rules.lines(),
            tracking_since: self.rules.since().map(mozaic_wit_json::U64),
            tracking_last: self.rules.noted().map(mozaic_wit_json::U64),
            tidied: self.rules.tidied(),
            findings: self.findings.shown(self.clock),
            research_checked: self.research_checked.map(mozaic_wit_json::U64),
            observations: self.observed.clone(),
            setup: self.usage.setup(self.clock),
            ideas_checked: self.ideas_checked.map(mozaic_wit_json::U64),
            next_review: self.reviews + 1,
        }
    }

    fn tune_up(&self, id: String) -> TuneUpReply {
        self.held
            .iter()
            .find(|held| held.proposal.id == id)
            .cloned()
    }

    fn last_review(&self) -> LastReviewReply {
        self.last.clone()
    }
}

fn suggested_script(proposal: &Proposal) -> Option<&str> {
    proposal
        .usage
        .as_ref()
        .filter(|row| usage::is_script(row))
        .map(|row| row.name.as_str())
}

impl Tuning {
    fn named(&self, trouble: Trouble) -> Option<Trouble> {
        match self
            .usage
            .saved_script(&trouble.tool, trouble.extension.as_deref())
        {
            Some(true) => Some(Trouble {
                extension: Some(usage::SAVED_SCRIPTS.to_owned()),
                ..trouble
            }),
            Some(false) => None,
            None => Some(trouble),
        }
    }
}

impl Upcasters for Tuning {
    fn tool_trouble_0_1_0(old: v0_1_0::ToolTrouble) -> ToolTrouble {
        let shell = old.extension.is_none() && shell_word(&old.tool);
        ToolTrouble {
            tool: if shell {
                SHELL_TOOL.to_owned()
            } else {
                old.tool
            },
            extension: old.extension,
            kind: match old.kind {
                v0_1_0::TroubleKind::Failed => TroubleKind::Failed,
                v0_1_0::TroubleKind::Declined => TroubleKind::Declined,
            },
            cause: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use mozaic_fold::testing::Folded;
    use serde_json::{Value, json};

    use super::*;

    fn moment(kind: &str, words: &str, at: u64) -> Value {
        json!({"moment": {"kind": kind, "terminal": "terminal:a", "folder": "/work/acme", "turn": 1,
            "at": at.to_string(), "words": words, "before": null, "marks": []}})
    }

    fn digest(folded: &Folded<Tuning>) -> Value {
        serde_json::to_value(folded.state.digest()).unwrap()
    }

    fn proposal(id: &str) -> Value {
        json!({"id": id, "review": 1, "title": "t", "why": "w", "kind": "rule", "scope": "s", "quotes": [],
            "days": 0, "change": {"_tag": "edit", "path": "p", "old": "", "new": "n"},
            "targetHash": "", "size": null, "budget": null})
    }

    fn finished(proposals: Vec<Value>) -> Value {
        let content = json!({"hash": "h", "bytes": "1"});
        json!({"review": 1, "read": 2, "proposals": proposals, "note": "", "dropped": [],
            "prompt": content, "answer": content})
    }

    fn observation(id: &str, cue: &str) -> Value {
        json!({"id": id, "review": 1, "at": "5", "cue": cue, "lens": "claude", "note": "twice",
            "quotes": [{"moment": 1, "words": "docs nobody asked for", "verified": true,
                "terminal": "terminal:a", "folder": null, "at": "5"}]})
    }

    #[test]
    fn friction_not_acted_on_is_kept_until_a_proposal_cites_it() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let mut first = finished(Vec::new());
        first["observations"] = json!([observation("o1-1", "adds docs files unasked")]);
        folded.fold("review-finished", first);
        let kept = digest(&folded)["observations"].clone();
        assert_eq!(kept.as_array().unwrap().len(), 1);
        assert_eq!(kept[0]["id"], "o1-1");
        let mut cited = proposal("r2-1");
        cited["observations"] = json!(["o1-1"]);
        folded.fold("review-finished", finished(vec![cited]));
        assert!(
            digest(&folded)["observations"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_setting_you_keep_switching_and_panels_you_open_together_become_counters_in_the_digest() {
        use crate::checks::DAY_MS;
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for value in ["true", "false", "true"] {
            folded.fold(
                "setting-noted",
                json!({"pkg": "agent", "key": ["quiet-reads"], "value": value, "label": "Quiet reads"}),
            );
        }
        for kind in [
            "mozaic:file/file",
            "mozaic:git/changes",
            "mozaic:terminal/terminal",
        ] {
            folded.fold(
                "panels-opened",
                json!({"workspace": "workspace:w1", "kind": kind}),
            );
        }
        assert!(digest(&folded)["counters"].as_array().unwrap().is_empty());
        folded.fold(
            "panel-titles-noted",
            json!({"titles": [{"kind": "mozaic:git/changes", "title": "Changes"}]}),
        );
        folded.fold(
            "workspace-named",
            json!({"workspace": "workspace:w1", "name": "acme"}),
        );
        let day = folded.state.clock / DAY_MS;
        for back in 1..=4 {
            let at = (day - back) * DAY_MS;
            let on = back % 2 == 0;
            folded
                .state
                .flips
                .note("agent", &["quiet-reads".to_owned()], &on.to_string(), at);
            for kind in [
                "mozaic:file/file",
                "mozaic:git/changes",
                "mozaic:terminal/terminal",
            ] {
                folded.state.rooms.opened("workspace:w1", kind, at);
            }
        }
        let counters = digest(&folded)["counters"].as_array().unwrap().clone();
        let kinds: Vec<(&str, &str)> = counters
            .iter()
            .map(|c| (c["id"].as_str().unwrap(), c["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(kinds, [("c1", "settingFlip"), ("c2", "panelSet")]);
        let flip = counters
            .iter()
            .find(|c| c["kind"] == "settingFlip")
            .unwrap();
        assert_eq!(flip["what"], json!(["agent", "quiet-reads"]));
        let set = counters.iter().find(|c| c["kind"] == "panelSet").unwrap();
        assert_eq!(set["folder"], "workspace:w1");
        assert_eq!(set["days"], 5);
        assert_eq!(set["place"], "acme");
        assert_eq!(
            set["names"],
            json!(["mozaic:file/file", "Changes", "mozaic:terminal/terminal"])
        );
        assert_eq!(flip["names"], json!(["agent", "Quiet reads"]));
    }

    #[test]
    fn facts_from_before_observations_still_read() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        assert!(
            digest(&folded)["observations"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    fn verdict(row: &str, word: &str) -> Value {
        json!({"row": row, "verdict": word, "model": null, "effort": null, "reason": "", "ranInstead": null})
    }

    #[test]
    fn a_model_check_keeps_its_verdicts_and_when_it_was_made_and_older_reviews_do_not_touch_them() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(Vec::new()));
        assert!(
            digest(&folded)["modelVerdicts"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(digest(&folded)["modelsChecked"].is_null());
        let mut checked = finished(Vec::new());
        checked["modelVerdicts"] = json!([verdict("m1", "keep"), verdict("m2", "notReviewed")]);
        folded.fold("review-finished", checked);
        assert_eq!(
            digest(&folded)["modelVerdicts"].as_array().unwrap().len(),
            2
        );
        assert!(!digest(&folded)["modelsChecked"].is_null());
        folded.fold("review-finished", finished(Vec::new()));
        assert_eq!(
            digest(&folded)["modelVerdicts"].as_array().unwrap().len(),
            2
        );
    }

    #[test]
    fn the_digest_keeps_at_most_four_hundred_moments_however_many_are_noted() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for n in 0..(KEPT_MOMENTS + 50) {
            folded.fold(
                "moment-noted",
                moment("prompt", &format!("prompt {n}"), n as u64),
            );
        }
        let kept = digest(&folded)["moments"].as_array().unwrap().clone();
        assert_eq!(kept.len(), KEPT_MOMENTS);
        assert_eq!(kept[0]["id"], 50);
        assert_eq!(kept[KEPT_MOMENTS - 1]["id"], (KEPT_MOMENTS + 49) as u64);
    }

    #[test]
    fn the_digest_keeps_at_most_sixty_thousand_characters_dropping_the_oldest() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let long = "x".repeat(1500);
        for n in 0..100 {
            folded.fold("moment-noted", moment("prompt", &long, n));
        }
        let kept = digest(&folded)["moments"].as_array().unwrap().len();
        assert_eq!(kept, KEPT_CHARS / 1500);
    }

    #[test]
    fn a_prompt_an_extension_sent_is_relabelled_and_loses_its_words() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("moment-noted", moment("prompt", "here are my picks", 1_000));
        folded.fold(
            "moment-noted",
            moment("prompt", "a real prompt of mine", 500_000),
        );
        folded.fold(
            "sent-for-you",
            json!({"terminal": "terminal:a", "at": "2000"}),
        );
        let kept = digest(&folded)["moments"].clone();
        assert_eq!(kept[0]["moment"]["kind"], "sentForYou");
        assert_eq!(
            kept[0]["moment"]["words"],
            "(a prompt an extension sent for you)"
        );
        assert_eq!(kept[1]["moment"]["kind"], "prompt");
    }

    #[test]
    fn a_review_adds_its_proposals_and_decisions_move_them() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "review-finished",
            finished(vec![proposal("r1-1"), proposal("r1-2")]),
        );
        assert_eq!(folded.state.open(), 2);
        folded.fold("tune-up-denied", json!({"id": "r1-1", "reason": "no"}));
        assert_eq!(folded.state.open(), 1);
        let known = digest(&folded)["known"].clone();
        assert_eq!(known[0]["state"]["_tag"], "denied");
        assert_eq!(known[1]["state"]["_tag"], "open");
        assert_eq!(digest(&folded)["nextReview"], 2);
        assert_eq!(folded.state.last_review().unwrap().found, 2);
    }

    #[test]
    fn the_tune_ups_kept_stay_bounded_and_closed_ones_go_first() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        folded.fold("tune-up-denied", json!({"id": "r1-1", "reason": null}));
        for n in 0..KEPT_TUNE_UPS {
            folded.fold(
                "review-finished",
                finished(vec![proposal(&format!("x-{n}"))]),
            );
        }
        let known = digest(&folded)["known"].as_array().unwrap().clone();
        assert_eq!(known.len(), KEPT_TUNE_UPS);
        assert!(known.iter().all(|each| each["id"] != "r1-1"));
    }

    #[test]
    fn a_failed_review_is_noted_and_stops_the_reviewing_state() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "review-started",
            json!({"review": 1, "model": "opus", "read": 3}),
        );
        assert!(folded.state.reviewing);
        folded.fold(
            "review-failed",
            json!({"review": 1, "reason": "no sign-in"}),
        );
        assert!(!folded.state.reviewing);
        assert_eq!(
            folded.state.last_review().unwrap().failed.as_deref(),
            Some("no sign-in")
        );
    }

    #[test]
    fn a_revision_replaces_the_proposal_and_keeps_what_it_was_and_the_comment() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        let mut revised = proposal("r1-1");
        revised["change"]["new"] = json!("n, for sketches only");
        folded.fold(
            "tune-up-revised",
            json!({"id": "r1-1", "comment": "only for sketches", "proposal": revised, "said": "Limited it to sketches."}),
        );
        let held = folded.state.tune_up("r1-1".to_owned()).unwrap();
        assert_eq!(held.revision.as_ref().unwrap().comment, "only for sketches");
        assert_eq!(
            held.revision.as_ref().unwrap().said,
            "Limited it to sketches."
        );
        assert!(
            matches!(&held.revision.as_ref().unwrap().was, crate::mozaic_tune::Change::Edit(edit) if edit.new == "n")
        );
        assert!(
            matches!(&held.proposal.change, crate::mozaic_tune::Change::Edit(edit) if edit.new == "n, for sketches only")
        );
        assert!(matches!(held.state, TuneUpState::Open));
        assert!(
            folded
                .try_fold(
                    "tune-up-revised",
                    json!({"id": "nope", "comment": "c", "proposal": proposal("nope"), "said": ""}),
                )
                .is_err()
        );
    }

    #[test]
    fn commands_pairs_and_panels_are_counted_as_they_are_typed_and_opened() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for _ in 0..3 {
            folded.fold(
                "command-typed",
                json!({"line": "scripts/heavy build", "folder": "/work", "after": "bun install"}),
            );
            folded.fold(
                "panels-opened",
                json!({"workspace": "acme", "kind": "mozaic:git"}),
            );
        }
        folded.fold(
            "command-typed",
            json!({"line": "bun install", "folder": "/work", "after": null}),
        );
        let state = &folded.state;
        assert_eq!(state.commands.len(), 2);
        assert_eq!(state.commands[0].runs, 3);
        assert_eq!(state.pairs.len(), 1);
        assert_eq!(state.pairs[0].what, ["bun install", "scripts/heavy build"]);
        assert_eq!(state.panels[0].what, ["mozaic:git"]);
        assert_eq!(state.panels[0].folder.as_deref(), Some("acme"));
        assert!(digest(&folded)["counters"].as_array().is_some());
    }

    #[test]
    fn commands_counted_by_their_first_word_before_0_2_0_are_added_up_as_bash() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for tool in ["cd", "sleep", "Terminal"] {
            folded.fold_at(
                "tool-trouble",
                "0.1.0",
                json!({"tool": tool, "extension": null, "kind": "failed"}),
            );
        }
        let troubles = digest(&folded)["troubles"].clone();
        assert_eq!(troubles.as_array().unwrap().len(), 1);
        assert_eq!(troubles[0]["tool"], "Bash");
        assert_eq!(troubles[0]["failed"], 3);
    }

    #[test]
    fn tool_troubles_are_added_up_and_only_the_often_ones_reach_the_review() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for kind in ["failed", "failed", "declined"] {
            folded.fold(
                "tool-trouble",
                json!({"tool": "Bash", "extension": null, "kind": kind, "cause": null}),
            );
        }
        folded.fold(
            "tool-trouble",
            json!({"tool": "Edit", "extension": null, "kind": "failed", "cause": null}),
        );
        let troubles = digest(&folded)["troubles"].clone();
        assert_eq!(troubles.as_array().unwrap().len(), 1);
        assert_eq!(troubles[0]["tool"], "Bash");
        assert_eq!(troubles[0]["failed"], 2);
        assert_eq!(troubles[0]["declined"], 1);
    }

    #[test]
    fn model_runs_reach_the_digest_as_rows_and_the_newest_subagent_runs_are_listed() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(digest(&folded)["models"].as_array().unwrap().is_empty());
        for session in ["s1", "s2"] {
            folded.fold(
                "model-seen",
                json!({"kind": "subagent", "name": "coder", "model": "sonnet", "effort": null, "source": "asked", "session": session}),
            );
        }
        folded.fold(
            "model-seen",
            json!({"kind": "session", "name": "Your sessions", "model": "claude-opus-5-5", "effort": "high", "source": "sessionOption", "session": null}),
        );
        let reading = digest(&folded);
        let rows = reading["models"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["name"], "Your sessions");
        assert_eq!(rows[1]["runs"], 2);
        let runs = reading["recentRuns"].as_array().unwrap();
        assert_eq!(runs[0]["session"], "s2");
        assert_eq!(runs[0]["row"], rows[1]["id"]);
    }

    #[test]
    fn the_claudes_a_task_can_go_to_are_the_terminals_you_used_newest_first_and_named_by_folder() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let moment = |terminal: &str, folder: &str, kind: &str| {
            json!({"moment": {"kind": kind, "terminal": terminal, "folder": folder, "turn": 1,
                "at": "1", "words": "w", "before": null, "marks": []}})
        };
        folded.fold("moment-noted", moment("terminal:a", "/work/acme", "prompt"));
        folded.fold(
            "moment-noted",
            moment("terminal:b", "/work/mozaic", "prompt"),
        );
        folded.fold(
            "moment-noted",
            moment("terminal:c", "/other/acme", "prompt"),
        );
        folded.fold(
            "moment-noted",
            moment("terminal:c", "/other/acme", "stopped"),
        );
        folded.fold(
            "moment-noted",
            moment("terminal:b", "/work/mozaic", "steered"),
        );
        let claudes = folded.state.claudes();
        let terminals: Vec<&str> = claudes
            .iter()
            .map(|(terminal, _)| terminal.as_str())
            .collect();
        assert_eq!(terminals, ["terminal:b", "terminal:c", "terminal:a"]);
        assert_eq!(claudes[0].1, "Claude in mozaic");
        assert_eq!(claudes[1].1, "Claude in acme");
        assert_eq!(claudes[2].1, "Claude in acme (2)");
    }

    #[test]
    fn a_closed_terminal_is_not_offered_until_its_shell_starts_again_and_a_moved_one_is() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let moment = |terminal: &str| {
            json!({"moment": {"kind": "prompt", "terminal": terminal, "folder": "/work/acme", "turn": 1,
                "at": "1", "words": "w", "before": null, "marks": []}})
        };
        let open = |folded: &mozaic_fold::testing::Folded<Tuning>| -> Vec<String> {
            folded
                .state
                .claudes()
                .into_iter()
                .map(|(terminal, _)| terminal)
                .collect()
        };
        for terminal in ["terminal:a", "terminal:b", "terminal:c"] {
            folded.fold("terminal-opened", json!({"terminal": terminal}));
            folded.fold("moment-noted", moment(terminal));
        }
        assert_eq!(open(&folded), ["terminal:c", "terminal:b", "terminal:a"]);
        folded.fold("terminal-closed", json!({"terminal": "terminal:b"}));
        assert_eq!(open(&folded), ["terminal:c", "terminal:a"]);
        folded.fold("terminal-closed", json!({"terminal": "terminal:c"}));
        folded.fold("terminal-opened", json!({"terminal": "terminal:c"}));
        assert_eq!(open(&folded), ["terminal:c", "terminal:a"]);
        folded.fold("terminal-closed", json!({"terminal": "terminal:a"}));
        folded.fold("terminal-closed", json!({"terminal": "terminal:c"}));
        assert!(open(&folded).is_empty());
    }

    #[test]
    fn a_terminal_you_renamed_is_named_by_its_panel_and_goes_back_to_its_folder_when_unnamed() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "moment-noted",
            json!({"moment": {"kind": "prompt", "terminal": "terminal:a", "folder": "/work/acme", "turn": 1,
                "at": "1", "words": "w", "before": null, "marks": []}}),
        );
        folded.fold(
            "terminal-named",
            json!({"terminal": "terminal:a", "name": "Lakes board"}),
        );
        assert_eq!(folded.state.claudes()[0].1, "Claude in Lakes board");
        folded.fold(
            "terminal-named",
            json!({"terminal": "terminal:a", "name": null}),
        );
        assert_eq!(folded.state.claudes()[0].1, "Claude in acme");
    }

    #[test]
    fn not_yet_takes_a_tune_up_off_the_open_list_and_a_review_may_propose_it_again() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        folded.fold("tune-up-watched", json!({"id": "r1-1"}));
        assert_eq!(folded.state.open(), 0);
        let known = digest(&folded)["known"].clone();
        assert_eq!(known[0]["state"]["_tag"], "watching");
    }

    #[test]
    fn deciding_a_tune_up_that_isnt_there_is_an_error() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(folded.state.deciding("nope", TuneUpState::Undone).is_err());
    }

    fn usage_rows(folded: &Folded<Tuning>) -> Vec<Value> {
        digest(folded)["usage"].as_array().unwrap().clone()
    }

    fn row<'a>(rows: &'a [Value], name: &str) -> &'a Value {
        rows.iter()
            .find(|row| row["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"))
    }

    #[test]
    fn a_turns_counts_and_what_is_offered_reach_the_digest_as_rows_and_older_facts_read_as_none() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(usage_rows(&folded).is_empty());
        folded.fold(
            "availability-noted",
            json!({"kind": "skill", "names": [{"name": "pr-tour", "unit": null}, {"name": "simplify", "unit": null}]}),
        );
        folded.fold(
            "usage-counted",
            json!({"by": [{"kind": "skill", "name": "simplify", "unit": null, "you": 1, "claude": 2},
                          {"kind": "tool", "name": "Bash", "unit": null, "you": 0, "claude": 5}]}),
        );
        let rows = usage_rows(&folded);
        let simplify = row(&rows, "simplify");
        assert_eq!(simplify["status"], "rarely");
        assert_eq!(
            (&simplify["you"], &simplify["claude"], &simplify["days"]),
            (&json!(1), &json!(2), &json!(1))
        );
        assert_eq!(row(&rows, "pr-tour")["status"], "new");
        assert_eq!(row(&rows, "Bash")["claude"], 5);
    }

    #[test]
    fn a_command_you_ran_a_panel_you_opened_and_a_memory_tune_ups_wrote_are_counted_under_their_extension()
     {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "command-used",
            json!({"pkg": "mozaic:git", "id": "switch-branch"}),
        );
        folded.fold(
            "command-used",
            json!({"pkg": "mozaic:git", "id": "switch-branch"}),
        );
        folded.fold(
            "command-used",
            json!({"pkg": "mozaic:git", "id": "two words"}),
        );
        folded.fold(
            "panels-opened",
            json!({"workspace": "acme", "kind": "mozaic:git"}),
        );
        folded.fold(
            "panels-opened",
            json!({"workspace": "acme", "kind": "mozaic:git/log"}),
        );
        let mut note = proposal("r1-1");
        note["change"] = json!({"_tag": "memory", "project": "/work", "file": "kiwi.md", "description": "d", "body": "b"});
        folded.fold("review-finished", finished(vec![note]));
        folded.fold(
            "tune-up-applied",
            json!({"id": "r1-1", "applied": {"at": "5", "files": [], "setting": null}}),
        );
        let rows = usage_rows(&folded);
        let command = row(&rows, "git/switch-branch");
        assert_eq!(
            (&command["kind"], &command["unit"], &command["you"]),
            (&json!("command"), &json!("git"), &json!(2))
        );
        assert!(rows.iter().all(|row| row["name"] != "git/two words"));
        assert_eq!(row(&rows, "mozaic:git")["kind"], "panel");
        assert_eq!(row(&rows, "mozaic:git/log")["unit"], "git");
        assert_eq!(row(&rows, "git")["kind"], "extension");
        assert_eq!(row(&rows, "kiwi.md")["status"], "new");
        assert_eq!(folded.state.panels.len(), 2);
    }

    #[test]
    fn a_kept_thing_leaves_the_digest_and_comes_back_when_unkept() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "availability-noted",
            json!({"kind": "skill", "names": [{"name": "release", "unit": null}]}),
        );
        let id = row(&usage_rows(&folded), "release")["id"].clone();
        folded.fold(
            "usage-kept",
            json!({"row": id, "reason": "for releases only"}),
        );
        assert!(usage_rows(&folded).is_empty());
        folded.fold("usage-unkept", json!({"row": id}));
        assert_eq!(usage_rows(&folded).len(), 1);
    }

    #[test]
    fn a_thousand_counted_turns_leave_the_usage_ledger_bounded_and_the_digest_at_eighty_rows() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        for turn in 0..1_000 {
            let by: Vec<Value> = (0..60)
                .map(|n| json!({"kind": "tool", "name": format!("t{}", (turn * 7 + n) % 1500), "unit": null, "you": 0, "claude": 1}))
                .collect();
            folded.fold("usage-counted", json!({"by": by}));
        }
        assert_eq!(usage_rows(&folded).len(), usage::SHOWN_ROWS);
        assert!(folded.state.usage.len() <= usage::KEPT_ELEMENTS);
    }

    #[test]
    fn a_usage_check_keeps_its_verdicts_and_when_it_was_made_and_older_reviews_do_not_touch_them() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(Vec::new()));
        assert!(
            digest(&folded)["usageVerdicts"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(digest(&folded)["usageChecked"].is_null());
        let mut checked = finished(Vec::new());
        checked["usageVerdicts"] = json!([
            {"row": "u1", "verdict": "drop", "reason": "unused"},
            {"row": "u2", "verdict": "notReviewed", "reason": ""}
        ]);
        folded.fold("review-finished", checked);
        assert_eq!(
            digest(&folded)["usageVerdicts"].as_array().unwrap().len(),
            2
        );
        assert!(!digest(&folded)["usageChecked"].is_null());
        folded.fold("review-finished", finished(Vec::new()));
        assert_eq!(
            digest(&folded)["usageVerdicts"].as_array().unwrap().len(),
            2
        );
    }

    fn found(url: &str, published: &str) -> Value {
        json!({"id": "f1", "kind": "release", "url": url, "host": "www.anthropic.com", "title": "t",
            "takeaway": "k", "practice": null, "published": published, "fetched": "2023-11-14"})
    }

    #[test]
    fn what_the_web_reading_found_is_kept_newest_first_without_repeats_and_old_facts_read_as_none()
    {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(digest(&folded)["findings"].as_array().unwrap().is_empty());
        assert!(digest(&folded)["researchChecked"].is_null());
        let two = json!([
            found("https://a.com/1", "2023-10-01"),
            found("https://a.com/2", "2023-11-01")
        ]);
        folded.fold("research-finished", json!({"read": [], "findings": two, "dropped": [], "prompt": json!({"hash": "h", "bytes": "1"}), "answer": json!({"hash": "h", "bytes": "1"})}));
        let shown = digest(&folded)["findings"].as_array().unwrap().clone();
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0]["url"], "https://a.com/2");
        assert!(!digest(&folded)["researchChecked"].is_null());
        let again = json!([found("https://a.com/1", "2023-10-01")]);
        folded.fold("research-finished", json!({"read": [], "findings": again, "dropped": [], "prompt": json!({"hash": "h", "bytes": "1"}), "answer": json!({"hash": "h", "bytes": "1"})}));
        assert_eq!(digest(&folded)["findings"].as_array().unwrap().len(), 2);
        folded.fold("research-failed", json!({"reason": "offline"}));
        assert_eq!(digest(&folded)["findings"].as_array().unwrap().len(), 2);
        let mut failed = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        failed.fold("research-failed", json!({"reason": "offline"}));
        assert!(digest(&failed)["researchChecked"].is_null());
    }

    fn applied_memory(folded: &mut Folded<Tuning>, id: &str, file: &str, quote: &str, at: u64) {
        let mut note = proposal(id);
        note["change"] = json!({"_tag": "memory", "project": "/work", "file": file, "description": "d", "body": "b"});
        note["kind"] = json!("memory");
        note["quotes"] = json!([{"moment": 1, "words": quote, "verified": true,
            "terminal": "terminal:a", "folder": null, "at": "1"}]);
        let mut made = finished(vec![note]);
        made["review"] = json!(1);
        folded.fold("review-finished", made);
        folded.fold(
            "tune-up-applied",
            json!({"id": id, "applied": {"at": at.to_string(), "files": [], "setting": null}}),
        );
    }

    #[test]
    fn the_rules_and_notes_tune_ups_wrote_come_with_their_age_reads_and_whether_the_friction_came_back()
     {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let day = 86_400_000u64;
        applied_memory(
            &mut folded,
            "r1-1",
            "worktree.md",
            "always work in a worktree please",
            2 * day,
        );
        applied_memory(
            &mut folded,
            "r1-2",
            "quiet.md",
            "keep the fans quiet during builds",
            2 * day,
        );
        folded.fold(
            "usage-counted",
            json!({"by": [{"kind": "memory", "name": "worktree.md", "unit": null, "you": 0, "claude": 3}]}),
        );
        let later = json!({"moment": {"kind": "prompt", "terminal": "terminal:a", "folder": null, "turn": 1,
            "at": (5 * day).to_string(), "words": "please always work in a worktree not here", "before": null, "marks": []}});
        folded.fold("moment-noted", later);
        folded.fold("command-used", json!({"pkg": "mozaic:git", "id": "x"}));
        let rules = digest(&folded)["rules"].as_array().unwrap().clone();
        assert_eq!(rules.len(), 2);
        let worktree = rules.iter().find(|rule| rule["id"] == "r1-1").unwrap();
        assert_eq!(worktree["reads"], 3);
        assert_eq!(worktree["recurred"], true);
        assert!(worktree["ageDays"].as_u64().unwrap() >= 3);
        let quiet = rules.iter().find(|rule| rule["id"] == "r1-2").unwrap();
        assert_eq!(quiet["reads"], 0);
        assert_eq!(quiet["recurred"], false);
    }

    fn applied_rule(folded: &mut Folded<Tuning>, id: &str, at: u64) {
        let made = finished(vec![proposal(id)]);
        folded.fold("review-finished", made);
        folded.fold(
            "tune-up-applied",
            json!({"id": id, "applied": {"at": at.to_string(), "files": [], "setting": null}}),
        );
    }

    const NOW: u64 = 1_700_000_000_000;
    const DAYS: u64 = 86_400_000;

    fn judging(folded: &Folded<Tuning>) -> Vec<Value> {
        digest(folded)["judging"].as_array().unwrap().clone()
    }

    fn judged(id: &str, verdict: &str, at: u64, review: u32) -> Value {
        let mut made = finished(Vec::new());
        made["review"] = json!(review);
        made["outcomes"] = json!([{"id": id, "outcome": {"review": review, "at": at.to_string(),
            "verdict": verdict, "reason": "it stopped", "quotes": []}}]);
        made
    }

    #[test]
    fn a_tune_up_is_due_a_verdict_thirty_days_after_it_was_accepted_and_not_before() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        applied_rule(&mut folded, "r1-1", NOW - 29 * DAYS);
        assert!(judging(&folded).is_empty());
        applied_rule(&mut folded, "r2-1", NOW - 31 * DAYS);
        let due = judging(&folded);
        assert_eq!(due.len(), 1);
        assert_eq!(due[0]["id"], "r2-1");
        assert_eq!(due[0]["before"], json!([]));
        assert_eq!(due[0]["revisable"], false);
    }

    #[test]
    fn a_verdict_is_kept_on_the_tune_up_and_two_quiet_ones_in_a_row_make_it_revisable() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        applied_rule(&mut folded, "r1-1", NOW - 70 * DAYS);
        folded.fold(
            "review-finished",
            judged("r1-1", "noObservedEffect", NOW - 5 * DAYS, 2),
        );
        assert!(judging(&folded).is_empty());
        let held = folded.ask("tune-up", json!({"id": "r1-1"}));
        assert_eq!(held["outcomes"][0]["verdict"], "noObservedEffect");
        folded.fold(
            "review-finished",
            judged("r1-1", "noObservedEffect", NOW - 35 * DAYS, 3),
        );
        let due = judging(&folded);
        assert_eq!(
            due[0]["before"],
            json!(["noObservedEffect", "noObservedEffect"])
        );
        assert_eq!(due[0]["revisable"], true);
    }

    #[test]
    fn a_hurt_verdict_makes_the_tune_up_revisable_at_once() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        applied_rule(&mut folded, "r1-1", NOW - 70 * DAYS);
        folded.fold(
            "review-finished",
            judged("r1-1", "hurt", NOW - 40 * DAYS, 2),
        );
        let due = judging(&folded);
        assert_eq!(due[0]["revisable"], true);
    }

    #[test]
    fn what_a_review_read_of_your_rules_is_tracked_from_when_it_first_saw_each_line() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let line = |key: &str| json!({"key": key, "excerpt": format!("- {key}")});
        let mut first = finished(Vec::new());
        first["rules"] = json!({"seen": [line("a"), line("b")], "cited": [], "tidied": null});
        folded.fold("review-finished", first);
        let mut second = finished(Vec::new());
        second["rules"] = json!({"seen": [line("a")], "cited": [line("a")], "tidied": "2026-12"});
        folded.fold("review-finished", second);
        let reading = digest(&folded);
        let lines = reading["ruleLines"].as_array().unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0]["key"], "a");
        assert_eq!(lines[0]["cited"], 1);
        assert_eq!(reading["tidied"], "2026-12");
        assert!(reading["trackingSince"].is_string());
    }

    #[test]
    fn older_reviews_without_verdicts_or_rules_read_as_none() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        let reading = digest(&folded);
        assert_eq!(reading["ruleLines"], json!([]));
        assert_eq!(reading["tidied"], Value::Null);
    }

    #[test]
    fn only_the_newest_forty_rules_are_listed_and_each_says_whether_its_friction_came_back() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let day = 86_400_000u64;
        for n in 0..50u64 {
            applied_memory(
                &mut folded,
                &format!("r{n}-1"),
                &format!("note{n}.md"),
                &format!("alpha{n} bravo{n} charlie{n} delta{n} echo{n}"),
                (n + 1) * day,
            );
        }
        for n in [10u64, 11, 45] {
            let at = (n + 2) * day;
            let said = format!("again alpha{n} bravo{n} charlie{n} delta{n} foxtrot");
            folded.fold("moment-noted", moment("prompt", &said, at));
        }
        let rules = digest(&folded)["rules"].as_array().unwrap().clone();
        assert_eq!(rules.len(), usage::KEPT_RULES);
        assert_eq!(rules[0]["id"], "r49-1");
        assert_eq!(rules[usage::KEPT_RULES - 1]["id"], "r10-1");
        let came_back: Vec<&str> = rules
            .iter()
            .filter(|rule| rule["recurred"] == true)
            .map(|rule| rule["id"].as_str().unwrap())
            .collect();
        assert_eq!(came_back, ["r45-1", "r11-1", "r10-1"]);
    }

    #[test]
    fn a_rule_has_no_read_count_and_a_tune_up_not_applied_is_not_listed() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold(
            "review-finished",
            finished(vec![proposal("r1-1"), proposal("r1-2")]),
        );
        folded.fold(
            "tune-up-applied",
            json!({"id": "r1-1", "applied": {"at": "5", "files": [], "setting": null}}),
        );
        let rules = digest(&folded)["rules"].as_array().unwrap().clone();
        assert_eq!(rules.len(), 1);
        assert!(rules[0]["reads"].is_null());
    }

    #[test]
    fn one_reason_field_is_open_at_a_time_and_it_closes_on_keep_and_cancel() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(folded.state.keeping.is_none());
        folded.fold("keeping-noted", json!({"row": "u1"}));
        folded.fold("keeping-noted", json!({"row": "u2"}));
        assert_eq!(folded.state.keeping.as_deref(), Some("u2"));
        folded.fold("keeping-noted", json!({"row": null}));
        assert!(folded.state.keeping.is_none());
        folded.fold("keeping-noted", json!({"row": "u3"}));
        folded.fold(
            "usage-kept",
            json!({"row": "u3", "reason": "for releases only"}),
        );
        assert!(folded.state.keeping.is_none());
    }
    fn ideas_finished(proposals: Vec<Value>) -> Value {
        let mut made = finished(proposals);
        made["kind"] = json!("ideas");
        made
    }

    #[test]
    fn an_ideas_run_keeps_when_it_was_made_and_its_proposals_and_touches_nothing_else() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let mut friction = finished(vec![proposal("r1-1")]);
        friction["observations"] = json!([observation("o1-1", "adds docs files unasked")]);
        folded.fold("review-finished", friction);
        let before = serde_json::to_value(folded.state.last_review()).unwrap();
        assert!(digest(&folded)["ideasChecked"].is_null());
        folded.fold(
            "review-started",
            json!({"review": 2, "model": "opus", "read": 0, "kind": "ideas"}),
        );
        assert!(!folded.state.reviewing);
        let mut idea = proposal("r2-i1");
        idea["review"] = json!(2);
        folded.fold("review-finished", {
            let mut made = ideas_finished(vec![idea]);
            made["review"] = json!(2);
            made
        });
        let read = digest(&folded);
        assert!(!read["ideasChecked"].is_null());
        assert_eq!(read["nextReview"], 3);
        assert_eq!(read["known"].as_array().unwrap().len(), 2);
        assert_eq!(read["observations"].as_array().unwrap().len(), 1);
        assert_eq!(
            serde_json::to_value(folded.state.last_review()).unwrap(),
            before
        );
        assert_eq!(folded.state.open(), 2);
    }

    #[test]
    fn a_failed_ideas_run_leaves_the_last_review_and_the_check_time_alone_and_old_reviews_are_not_ideas()
     {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        folded.fold("review-finished", finished(vec![proposal("r1-1")]));
        assert!(digest(&folded)["ideasChecked"].is_null());
        let before = serde_json::to_value(folded.state.last_review()).unwrap();
        folded.fold(
            "review-failed",
            json!({"review": 2, "reason": "no", "kind": "ideas"}),
        );
        assert_eq!(
            serde_json::to_value(folded.state.last_review()).unwrap(),
            before
        );
        assert!(digest(&folded)["ideasChecked"].is_null());
        assert_eq!(digest(&folded)["nextReview"], 3);
        folded.fold("review-failed", json!({"review": 3, "reason": "no"}));
        assert!(folded.state.last_review().unwrap().failed.is_some());
    }

    #[test]
    fn the_digest_carries_one_setup_row_per_extension_however_much_was_counted() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        assert!(digest(&folded)["setup"].as_array().unwrap().is_empty());
        let names: Vec<Value> = (0..90)
            .map(|n| json!({"name": format!("ext{n}"), "unit": null}))
            .collect();
        folded.fold(
            "availability-noted",
            json!({"kind": "extension", "names": names}),
        );
        for _ in 0..1_000 {
            folded.fold(
                "usage-counted",
                json!({"by": [{"kind": "tool", "name": "ext1_do", "unit": "ext1", "you": 0, "claude": 1}]}),
            );
        }
        let setup = digest(&folded)["setup"].clone();
        assert_eq!(setup.as_array().unwrap().len(), 60);
        assert_eq!(setup[0]["extension"], "ext1");
        assert_eq!(setup[0]["claude"], 1_000);
    }

    #[test]
    fn the_page_draws_the_tab_the_window_passes_back_and_an_idea_waits_on_its_tab() {
        let mut folded = mozaic_fold::folded!(Tuning, crate::mozaic_tune);
        let mut idea = proposal("r2-i1");
        idea["idea"] = json!({"cites": ["e1 | git | 1 tools, 0 panels, 0 commands | used on 3 of 30 days | 1 by you, 2 by Claude"], "effort": "small", "risk": "r"});
        folded.fold("review-finished", {
            let mut made = ideas_finished(vec![idea]);
            made["review"] = json!(2);
            made
        });
        let here = |chosen: Value| json!({"here": {"workspace": null, "panels": [], "chosen": chosen, "home": "/Users/me"}});
        let tabs = |page: &Value| page[1]["options"].clone();
        let first = folded.ask("page", here(Value::Null));
        assert_eq!(tabs(&first)[0]["label"], "Friction");
        assert_eq!(tabs(&first)[1]["label"], "Ideas · 1");
        assert_eq!(first[1]["chosen"], "friction");
        let ideas = folded.ask("page", here(json!("ideas")));
        assert_eq!(ideas[1]["chosen"], "ideas");
        assert!(
            ideas
                .as_array()
                .unwrap()
                .iter()
                .any(|block| block["title"] == "t")
        );
        assert_eq!(
            serde_json::to_value(folded.state.app()).unwrap()[1]["chosen"],
            "friction"
        );
        assert_eq!(folded.state.open(), 1);
    }
}
