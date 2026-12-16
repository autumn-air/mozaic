use crate::checks::DAY_MS;
use crate::mozaic_tune::{ModelRow, ModelVerdict, Reading, VerdictWord};

pub const KIND: &str = "ideas";
pub const EVERY_MS: u64 = 7 * DAY_MS;
pub const FRESH_MS: u64 = 14 * DAY_MS;
pub const SETUP_ROWS: usize = 60;
pub const MOST_IDEAS: usize = 4;

pub fn is_ideas(kind: Option<&str>) -> bool {
    kind == Some(KIND)
}

pub fn due(now: u64, checked: Option<u64>) -> bool {
    checked.is_none_or(|at| now.saturating_sub(at) >= EVERY_MS)
}

pub fn ready(reading: &Reading, now: u64) -> bool {
    ready_with(
        &reading.models,
        &reading.model_verdicts,
        reading.models_checked.as_ref().map(|at| at.0),
        now,
    )
}

pub fn ready_with(
    models: &[ModelRow],
    verdicts: &[ModelVerdict],
    checked: Option<u64>,
    now: u64,
) -> bool {
    let Some(checked) = checked else {
        return false;
    };
    if models.is_empty() || now.saturating_sub(checked) > FRESH_MS {
        return false;
    }
    models.iter().all(|row| {
        verdicts
            .iter()
            .any(|verdict| verdict.row == row.id && verdict.verdict != VerdictWord::NotReviewed)
    })
}

#[cfg(test)]
mod tests {
    use mozaic_wit_json::U64;

    use super::*;
    use crate::models::id_of;
    use crate::mozaic_tune::{ModelKind, ModelSource};

    const NOW: u64 = 100 * DAY_MS;

    fn row(name: &str) -> ModelRow {
        ModelRow {
            id: id_of(
                ModelKind::Subagent,
                name,
                "opus",
                Some("high"),
                ModelSource::Asked,
            ),
            kind: ModelKind::Subagent,
            name: name.to_owned(),
            model: "opus".to_owned(),
            effort: Some("high".to_owned()),
            source: ModelSource::Asked,
            runs: 3,
            days: 2,
            first: U64(1),
            last: U64(2),
        }
    }

    fn verdict(row: &ModelRow, word: VerdictWord) -> ModelVerdict {
        ModelVerdict {
            row: row.id.clone(),
            verdict: word,
            model: None,
            effort: None,
            reason: String::new(),
            ran_instead: None,
        }
    }

    fn reading(rows: Vec<ModelRow>, verdicts: Vec<ModelVerdict>, checked: Option<u64>) -> Reading {
        Reading {
            moments: Vec::new(),
            known: Vec::new(),
            counters: Vec::new(),
            troubles: Vec::new(),
            observations: Vec::new(),
            models: rows,
            recent_runs: Vec::new(),
            model_verdicts: verdicts,
            models_checked: checked.map(U64),
            usage: Vec::new(),
            usage_verdicts: Vec::new(),
            usage_checked: None,
            rules: Vec::new(),
            setup: Vec::new(),
            ideas_checked: None,
            findings: Vec::new(),
            research_checked: None,
            judging: Vec::new(),
            rule_lines: Vec::new(),
            tracking_since: None,
            tracking_last: None,
            tidied: None,
            next_review: 1,
        }
    }

    #[test]
    fn an_ideas_check_is_due_when_none_was_made_or_a_week_has_passed() {
        assert!(due(NOW, None));
        assert!(!due(NOW, Some(NOW - 6 * DAY_MS)));
        assert!(due(NOW, Some(NOW - 7 * DAY_MS)));
    }

    #[test]
    fn only_a_review_of_kind_ideas_is_an_ideas_run() {
        assert!(is_ideas(Some("ideas")));
        assert!(!is_ideas(None));
        assert!(!is_ideas(Some("other")));
    }

    #[test]
    fn ideas_wait_until_every_model_row_has_a_fresh_verdict() {
        let a = row("builder");
        let b = row("tester");
        let fresh = Some(NOW - DAY_MS);
        let keep = |row: &ModelRow| verdict(row, VerdictWord::Keep);
        assert!(ready(
            &reading(vec![a.clone(), b.clone()], vec![keep(&a), keep(&b)], fresh),
            NOW
        ));
        assert!(!ready(
            &reading(vec![a.clone(), b.clone()], vec![keep(&a)], fresh),
            NOW
        ));
        assert!(!ready(&reading(vec![a.clone()], vec![keep(&a)], None), NOW));
        assert!(!ready(
            &reading(vec![a.clone()], vec![keep(&a)], Some(NOW - 15 * DAY_MS)),
            NOW
        ));
        assert!(ready(
            &reading(vec![a.clone()], vec![keep(&a)], Some(NOW - 14 * DAY_MS)),
            NOW
        ));
        assert!(!ready(
            &reading(
                vec![a.clone()],
                vec![verdict(&a, VerdictWord::NotReviewed)],
                fresh
            ),
            NOW
        ));
        assert!(!ready(&reading(Vec::new(), Vec::new(), fresh), NOW));
    }
}
