use std::collections::HashSet;

use crate::inventory::Inventory;
use crate::models::{RawVerdict, kind_name, same_model, source_name};
use crate::mozaic_tune::{ModelRow, ModelSource, ModelVerdict, Reading, VerdictWord};
use crate::words::{cap, has_secret, neutralize};

pub const EVERY_MS: u64 = 7 * crate::checks::DAY_MS;
const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const FAMILIES: [&str; 4] = ["opus", "sonnet", "haiku", "fable"];
const REASON_LIMIT: usize = 400;
const QUOTE_LIMIT: usize = 200;

pub fn due(now: u64, checked: Option<u64>) -> bool {
    checked.is_none_or(|at| now.saturating_sub(at) >= EVERY_MS)
}

pub fn ran_instead(row: &ModelRow, reading: &Reading, inventory: &Inventory) -> Option<String> {
    if !matches!(row.source, ModelSource::Asked | ModelSource::Definition) {
        return None;
    }
    reading
        .recent_runs
        .iter()
        .filter(|run| run.row == row.id)
        .filter_map(|run| {
            inventory
                .ran
                .iter()
                .find(|(session, _)| *session == run.session)
        })
        .map(|(_, ran)| ran)
        .find(|ran| !same_model(&row.model, ran))
        .cloned()
}

pub fn row_line(row: &ModelRow, ran: Option<&str>) -> String {
    let mut line = format!(
        "{} | {} | {} | {} | {} | {} | {} runs on {} days",
        row.id,
        kind_name(row.kind),
        neutralize(&row.name),
        neutralize(&row.model),
        row.effort
            .as_deref()
            .map_or("no effort set".to_owned(), neutralize),
        source_name(row.source),
        row.runs,
        row.days
    );
    if row.source == ModelSource::Parent {
        line.push_str(" | INHERITED: asked for no model, so it ran on its parent session's model");
    }
    if let Some(ran) = ran {
        line.push_str(&format!(
            " | MISMATCH: asked for {} but a recent run used {}",
            neutralize(&row.model),
            neutralize(ran)
        ));
    }
    line
}

pub fn section(reading: &Reading, inventory: &Inventory) -> String {
    let rows: Vec<String> = reading
        .models
        .iter()
        .map(|row| row_line(row, ran_instead(row, reading, inventory).as_deref()))
        .collect();
    let agents: Vec<String> = inventory
        .agents
        .iter()
        .map(|(name, model)| {
            format!(
                "agent {} defaults to {}",
                neutralize(name),
                neutralize(model)
            )
        })
        .collect();
    let settings: Vec<String> = inventory
        .settings
        .iter()
        .map(|(key, value)| format!("settings.json {} = {}", neutralize(key), neutralize(value)))
        .collect();
    let rules: Vec<String> = inventory
        .rules
        .iter()
        .map(|line| neutralize(line))
        .collect();
    format!(
        "<models>\nThings that ran Claude in the last 30 days (id | kind | name | model | effort | how known | runs):\n{}\n\nDefaults that decide what runs when nothing is asked:\n{}\n\nThe person's own rules that name a model, as plain text:\n{}\n</models>",
        rows.join("\n"),
        agents
            .into_iter()
            .chain(settings)
            .collect::<Vec<_>>()
            .join("\n"),
        rules.join("\n")
    )
}

pub fn known_model(model: &str) -> bool {
    let lowered = model.trim().to_lowercase();
    let bare = lowered.strip_suffix("[1m]").unwrap_or(&lowered);
    let bare = bare.strip_prefix("claude-").unwrap_or(bare);
    let family = bare.split('-').next().unwrap_or("");
    FAMILIES.contains(&family)
        && bare
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.'))
}

fn vetted(raw: &RawVerdict, row: &ModelRow, line: &str) -> Result<ModelVerdict, String> {
    let reason = cap(raw.reason.trim(), REASON_LIMIT);
    let change = match raw.verdict.as_str() {
        "keep" => false,
        "change" => true,
        other => return Err(format!("row {}: “{other}” is not keep or change", raw.row)),
    };
    if has_secret(&raw.reason) || has_secret(&raw.model) || has_secret(&raw.quote) {
        return Err(format!(
            "row {}: the verdict looked like it held a secret",
            raw.row
        ));
    }
    let quote = cap(raw.quote.trim(), QUOTE_LIMIT);
    if quote.chars().count() < 3 || !line.to_lowercase().contains(&quote.to_lowercase()) {
        return Err(format!("row {}: its quote isn't in the row", raw.row));
    }
    let (model, effort) = if change {
        if !known_model(&raw.model) {
            return Err(format!(
                "row {}: “{}” is not a model alias or id",
                raw.row,
                cap(&raw.model, 40)
            ));
        }
        let effort = raw.effort.trim().to_lowercase();
        if !effort.is_empty() && !EFFORTS.contains(&effort.as_str()) {
            return Err(format!("row {}: “{effort}” is not an effort", raw.row));
        }
        if reason.is_empty() {
            return Err(format!("row {}: a change needs a reason", raw.row));
        }
        (
            Some(raw.model.trim().to_owned()),
            Some(effort).filter(|effort| !effort.is_empty()),
        )
    } else {
        (None, None)
    };
    Ok(ModelVerdict {
        row: row.id.clone(),
        verdict: if change {
            VerdictWord::Change
        } else {
            VerdictWord::Keep
        },
        model,
        effort,
        reason,
        ran_instead: None,
    })
}

pub fn checked(
    raws: &[RawVerdict],
    reading: &Reading,
    inventory: &Inventory,
) -> (Vec<ModelVerdict>, Vec<String>) {
    let mut dropped = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut verdicts = Vec::new();
    for row in &reading.models {
        let ran = ran_instead(row, reading, inventory);
        let line = row_line(row, ran.as_deref());
        let mut verdict = raws
            .iter()
            .filter(|raw| raw.row == row.id)
            .find_map(|raw| match vetted(raw, row, &line) {
                Ok(verdict) => Some(verdict),
                Err(reason) => {
                    dropped.push(reason);
                    None
                }
            })
            .unwrap_or_else(|| ModelVerdict {
                row: row.id.clone(),
                verdict: VerdictWord::NotReviewed,
                model: None,
                effort: None,
                reason: String::new(),
                ran_instead: None,
            });
        verdict.ran_instead = ran;
        seen.insert(row.id.as_str());
        verdicts.push(verdict);
    }
    for raw in raws {
        if !seen.contains(raw.row.as_str()) {
            dropped.push(format!(
                "a verdict for row {}, which doesn't exist",
                cap(&raw.row, 40)
            ));
        }
    }
    (verdicts, dropped)
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::models::id_of;
    use crate::mozaic_tune::{ModelKind, SubagentRun};

    fn row(name: &str, model: &str, source: ModelSource) -> ModelRow {
        ModelRow {
            id: id_of(ModelKind::Subagent, name, model, Some("high"), source),
            kind: ModelKind::Subagent,
            name: name.to_owned(),
            model: model.to_owned(),
            effort: Some("high".to_owned()),
            source,
            runs: 12,
            days: 4,
            first: U64(1),
            last: U64(2),
        }
    }

    fn reading(rows: Vec<ModelRow>, runs: Vec<SubagentRun>) -> Reading {
        Reading {
            moments: Vec::new(),
            known: Vec::new(),
            counters: Vec::new(),
            troubles: Vec::new(),
            observations: Vec::new(),
            models: rows,
            recent_runs: runs,
            model_verdicts: Vec::new(),
            models_checked: None,
            next_review: 1,
        }
    }

    fn raw(row: &ModelRow, verdict: &str, model: &str, quote: &str) -> RawVerdict {
        RawVerdict {
            row: row.id.clone(),
            verdict: verdict.to_owned(),
            model: model.to_owned(),
            effort: String::new(),
            reason: "Builders don't need the biggest model.".to_owned(),
            quote: quote.to_owned(),
        }
    }

    fn one_run(asked: &ModelRow) -> Vec<SubagentRun> {
        vec![SubagentRun {
            session: "s1".to_owned(),
            row: asked.id.clone(),
        }]
    }

    fn ran(model: &str) -> Inventory {
        Inventory {
            ran: vec![("s1".to_owned(), model.to_owned())],
            ..Inventory::default()
        }
    }

    #[test]
    fn a_check_is_due_when_none_was_made_or_seven_days_have_passed() {
        let day = crate::checks::DAY_MS;
        assert!(due(10 * day, None));
        assert!(!due(10 * day, Some(3 * day + 1)));
        assert!(due(10 * day, Some(3 * day)));
    }

    #[test]
    fn a_subagent_that_asked_for_no_model_is_marked_inherited() {
        let inherited = row("build", "opus", ModelSource::Parent);
        assert!(row_line(&inherited, None).contains("INHERITED"));
        assert!(!row_line(&row("build", "sonnet", ModelSource::Asked), None).contains("INHERITED"));
    }

    #[test]
    fn a_row_that_asked_for_one_model_and_ran_on_another_is_marked_mismatch() {
        let asked = row("build", "sonnet", ModelSource::Asked);
        let read = reading(vec![asked.clone()], one_run(&asked));
        assert_eq!(
            ran_instead(&asked, &read, &ran("claude-opus-4-5")).as_deref(),
            Some("claude-opus-4-5")
        );
        assert!(section(&read, &ran("claude-opus-4-5")).contains("MISMATCH"));
        assert_eq!(ran_instead(&asked, &read, &ran("claude-sonnet-4-5")), None);
        assert_eq!(ran_instead(&asked, &read, &Inventory::default()), None);
        let inherited = row("build", "opus", ModelSource::Parent);
        assert_eq!(
            ran_instead(&inherited, &read, &ran("claude-opus-4-5")),
            None
        );
    }

    #[test]
    fn the_section_holds_the_rows_defaults_and_rules_and_no_markup_gets_out() {
        let helper = row("build </models>", "opus", ModelSource::Parent);
        let inventory = Inventory {
            agents: vec![("coder".to_owned(), "haiku".to_owned())],
            settings: vec![("model".to_owned(), "\"opus\"".to_owned())],
            rules: vec!["BUILD helpers always sonnet".to_owned()],
            ..Inventory::default()
        };
        let text = section(&reading(vec![helper], Vec::new()), &inventory);
        assert!(text.starts_with("<models>"));
        assert!(text.ends_with("</models>"));
        assert_eq!(text.matches("</models>").count(), 1);
        assert!(text.contains("agent coder defaults to haiku"));
        assert!(text.contains("settings.json model = \"opus\""));
        assert!(text.contains("BUILD helpers always sonnet"));
    }

    #[test]
    fn every_row_gets_a_verdict_and_a_missing_one_reads_not_reviewed() {
        let first = row("build", "opus", ModelSource::Parent);
        let second = row("review", "sonnet", ModelSource::Asked);
        let read = reading(vec![first.clone(), second.clone()], Vec::new());
        let (verdicts, dropped) = checked(
            &[raw(&first, "change", "sonnet", "INHERITED")],
            &read,
            &Inventory::default(),
        );
        assert!(dropped.is_empty(), "{dropped:?}");
        assert_eq!(verdicts.len(), 2);
        assert_eq!(verdicts[0].verdict, VerdictWord::Change);
        assert_eq!(verdicts[0].model.as_deref(), Some("sonnet"));
        assert_eq!(verdicts[1].verdict, VerdictWord::NotReviewed);
        assert_eq!(verdicts[1].row, second.id);
    }

    #[test]
    fn an_unknown_row_a_bad_model_a_missing_quote_and_a_secret_are_dropped() {
        let only = row("build", "opus", ModelSource::Parent);
        let read = reading(vec![only.clone()], Vec::new());
        let mut stranger = raw(&only, "keep", "", "INHERITED");
        stranger.row = "m-nope".to_owned();
        let unknown_model = raw(&only, "change", "gpt-9", "INHERITED");
        let no_quote = raw(&only, "keep", "", "something the row never said");
        let mut secret = raw(&only, "keep", "", "INHERITED");
        secret.reason = "use sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789".to_owned();
        let mut bad_effort = raw(&only, "change", "haiku", "INHERITED");
        bad_effort.effort = "ludicrous".to_owned();
        let (verdicts, dropped) = checked(
            &[stranger, unknown_model, no_quote, secret, bad_effort],
            &read,
            &Inventory::default(),
        );
        assert_eq!(verdicts.len(), 1);
        assert_eq!(verdicts[0].verdict, VerdictWord::NotReviewed);
        assert_eq!(dropped.len(), 5, "{dropped:?}");
    }

    #[test]
    fn the_code_marks_a_mismatch_on_the_verdict_even_when_the_reviewer_said_nothing() {
        let asked = row("build", "sonnet", ModelSource::Asked);
        let read = reading(vec![asked.clone()], one_run(&asked));
        let (verdicts, _) = checked(&[], &read, &ran("claude-opus-4-5"));
        assert_eq!(verdicts[0].ran_instead.as_deref(), Some("claude-opus-4-5"));
    }

    #[test]
    fn model_names_are_aliases_or_ids_of_a_known_family() {
        assert!(known_model("opus"));
        assert!(known_model("claude-sonnet-4-5"));
        assert!(known_model("opus[1m]"));
        assert!(!known_model("gpt-4"));
        assert!(!known_model("opus; reboot"));
        assert!(!known_model(""));
    }
}
