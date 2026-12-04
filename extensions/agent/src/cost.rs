use std::collections::HashMap;

use mozaic_wit_json::F64;
use serde::{Deserialize, Serialize};

use crate::mozaic_agent::Cost;

const REPLAY_TOLERANCE: f64 = 0.005;

#[derive(Default, Serialize, Deserialize)]
pub struct Costs {
    currency: String,
    earlier: f64,
    run: f64,
    run_read: bool,
    resumed_from: Option<f64>,
    subagents: HashMap<String, f64>,
    subagents_total: f64,
}

impl Costs {
    pub fn started(&mut self, resumed: bool) {
        if !resumed {
            *self = Self::default();
            return;
        }
        let before = self.earlier + self.run;
        self.earlier = before;
        self.run = 0.0;
        self.run_read = false;
        self.resumed_from = Some(before);
    }

    pub fn read(&mut self, cost: &Cost) {
        let amount = cost.amount.0;
        self.currency.clone_from(&cost.currency);
        if !self.run_read
            && let Some(before) = self.resumed_from.take()
            && before > 0.0
            && (amount - before).abs() <= REPLAY_TOLERANCE * before
        {
            self.earlier = 0.0;
        }
        self.run_read = true;
        self.run = amount;
    }

    pub fn read_subagent(&mut self, id: &str, cost: &Cost) {
        let amount = cost.amount.0;
        if self.currency.is_empty() {
            self.currency.clone_from(&cost.currency);
        }
        let was = self.subagents.insert(id.to_owned(), amount).unwrap_or(0.0);
        self.subagents_total += amount - was;
    }

    pub fn total(&self) -> Option<Cost> {
        let spent = self.earlier + self.run + self.subagents_total;
        (!self.currency.is_empty()).then(|| self.money(spent))
    }

    pub fn lines(&self) -> Vec<(String, Cost)> {
        if self.subagents.is_empty() && self.earlier <= 0.0 {
            return Vec::new();
        }
        let count = self.subagents.len();
        [
            (Some("This session".to_owned()), self.run),
            (
                (count > 0).then(|| match count {
                    1 => "1 subagent".to_owned(),
                    count => format!("{count} subagents"),
                }),
                self.subagents_total,
            ),
            (
                (self.earlier > 0.0).then(|| "Earlier runs".to_owned()),
                self.earlier,
            ),
        ]
        .into_iter()
        .filter_map(|(label, amount)| label.map(|label| (label, self.money(amount))))
        .collect()
    }

    fn money(&self, amount: f64) -> Cost {
        Cost {
            amount: F64(amount),
            currency: self.currency.clone(),
        }
    }
}
