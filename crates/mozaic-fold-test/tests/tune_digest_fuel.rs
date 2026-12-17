use mozaic_fold_test::extension_folds;
use mozaic_host::{Budgets, Loaded, engine};
use serde_json::{Value, json};
use wasmtime::Engine;
use wasmtime::component::Component;

const STREAM: &str = "mozaic:tune";
const DEFAULT_BUDGET: u64 = 100_000_000;
const HEADROOM: u64 = 2;
const MOMENTS: u64 = 600;
const RULES: u64 = 60;
const DAY: u64 = 86_400_000;

fn words(prefix: &str, n: u64, count: u64) -> String {
    (0..count)
        .map(|i| format!("{prefix}{}", (n * 31 + i * 17) % 900))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quote(words: String) -> Value {
    json!({"moment": 1, "words": words, "verified": true, "terminal": "terminal:a", "folder": null, "at": "1"})
}

fn moment(n: u64) -> Value {
    json!({"moment": {"kind": "prompt", "terminal": "terminal:a", "folder": format!("/work/p{}", n % 7),
        "turn": n, "at": (10 * DAY + n * 1000).to_string(), "words": words("w", n, 28), "before": null, "marks": []}})
}

fn rule(n: u64) -> (Value, Value) {
    let id = format!("r{}-1", n + 1);
    let proposal = json!({"id": id, "review": n + 1, "title": "t", "why": "w", "kind": "memory", "scope": "s",
        "quotes": [quote(words("q", n, 40)), quote(words("q", n + 1, 40))], "days": 0,
        "change": {"_tag": "memory", "project": "/work", "file": format!("note{n}.md"), "description": "d", "body": "b"},
        "targetHash": "", "size": null, "budget": null});
    let content = json!({"hash": "h", "bytes": "1"});
    let finished = json!({"review": n + 1, "read": 2, "proposals": [proposal], "note": "", "dropped": [],
        "prompt": content, "answer": content});
    let applied =
        json!({"id": id, "applied": {"at": (n * DAY).to_string(), "files": [], "setting": null}});
    (finished, applied)
}

fn judged(n: u64, review: u64) -> Value {
    let content = json!({"hash": "h", "bytes": "1"});
    let outcome = json!({"review": review, "at": (n * DAY).to_string(), "verdict": "noObservedEffect",
        "reason": "Nothing in your words showed it either way.",
        "quotes": [quote(words("v", n, 30))]});
    json!({"review": review, "read": 2, "proposals": [], "note": "", "dropped": [],
        "prompt": content, "answer": content,
        "outcomes": [{"id": format!("r{}-1", n + 1), "outcome": outcome}]})
}

fn rules_read(review: u64) -> Value {
    let content = json!({"hash": "h", "bytes": "1"});
    let seen: Vec<Value> = (0..200)
        .map(|i| json!({"key": format!("{:016x}", i * 7919), "excerpt": words("rule", i, 12)}))
        .collect();
    let cited: Vec<Value> = seen.iter().take(20).cloned().collect();
    json!({"review": review, "read": 2, "proposals": [], "note": "", "dropped": [],
        "prompt": content, "answer": content,
        "rules": {"seen": seen, "cited": cited, "tidied": "2026-12"}})
}

fn counted(turn: u64) -> Value {
    let by: Vec<Value> = (0..60)
        .map(|n| json!({"kind": "tool", "name": format!("t{}", (turn * 7 + n) % 300), "unit": null, "you": 0, "claude": 1}))
        .collect();
    json!({"by": by})
}

fn offered(n: u64) -> Value {
    let names: Vec<Value> = (0..40)
        .map(|i| json!({"name": format!("skill{}", n * 40 + i), "unit": null}))
        .collect();
    json!({"kind": "skill", "names": names})
}

fn history() -> Vec<(&'static str, Value, u64)> {
    let mut facts = Vec::new();
    for n in 0..RULES {
        let (finished, applied) = rule(n);
        facts.push(("review-finished", finished, 0));
        facts.push(("tune-up-applied", applied, 0));
    }
    for n in 0..RULES {
        facts.push(("review-finished", judged(n, 100 + n), 0));
    }
    for review in 0..30 {
        facts.push(("review-finished", rules_read(200 + review), 0));
    }
    for n in 0..MOMENTS {
        facts.push(("moment-noted", moment(n), 0));
    }
    for n in 0..30 {
        facts.push(("availability-noted", offered(n), 0));
    }
    for turn in 0..330 {
        facts.push(("usage-counted", counted(turn), 0));
    }
    for n in 0..345_u64 {
        let kind = if n % 3 == 0 { "declined" } else { "failed" };
        facts.push((
            "tool-trouble",
            json!({"tool": format!("Tool{}", n % 25), "extension": null, "kind": kind}),
            0,
        ));
    }
    for n in 0..445_u64 {
        facts.push((
            "panels-opened",
            json!({"workspace": format!("w{}", n % 12), "kind": format!("mozaic:ext{}", n % 30)}),
            0,
        ));
    }
    for day in 0..10_u64 {
        for room in 0..20_u64 {
            for kind in 0..4_u64 {
                facts.push((
                    "panels-opened",
                    json!({"workspace": format!("room{room}"), "kind": format!("mozaic:set{kind}")}),
                    1_700_000_000_000 + day * DAY + room,
                ));
            }
        }
    }
    for step in 0..120_u64 {
        for setting in 0..5_u64 {
            facts.push((
                "setting-noted",
                json!({"pkg": format!("ext{setting}"), "key": ["flag"], "value": if step % 2 == 0 { "true" } else { "false" }, "label": "A flag"}),
                1_700_000_000_000 + (step % 12) * DAY + step,
            ));
        }
    }
    let titles: Vec<Value> = (0..500)
        .map(|n| json!({"kind": format!("mozaic:set{n}"), "title": format!("Panel {n}")}))
        .collect();
    facts.push(("panel-titles-noted", json!({"titles": titles}), 0));
    for n in 0..60_u64 {
        facts.push((
            "workspace-named",
            json!({"workspace": format!("room{n}"), "name": format!("Room {n}")}),
            0,
        ));
    }
    for n in 0..300_u64 {
        facts.push((
            "setting-noted",
            json!({"pkg": format!("noise{n}"), "key": ["flag"], "value": "true", "label": "A flag"}),
            0,
        ));
    }
    facts
}

fn envelope(seq: u64, name: &str, payload: &Value, ts: u64) -> String {
    let ts = if ts == 0 {
        1_700_000_000_000_u64 + seq
    } else {
        ts
    };
    json!({"id": format!("{seq:026}"), "seq": seq, "ts": ts, "stream": STREAM,
        "source": STREAM, "causedBy": null, "type": format!("{STREAM}/{name}"), "version": "0.1.0", "payload": payload})
    .to_string()
}

fn loaded(engine: &Engine, component: &Component, call_fuel: u64) -> Loaded {
    let budgets = Budgets {
        call_fuel,
        snapshot_fuel: 50 * DEFAULT_BUDGET,
        ..Budgets::default()
    };
    Loaded::new(engine, component, budgets).unwrap()
}

#[test]
#[ignore = "loads the built tune folds, which the real tier builds"]
fn a_digest_of_a_large_history_fits_well_inside_the_default_fuel_budget() {
    let engine = engine().unwrap();
    let component = Component::new(&engine, extension_folds("tune")).unwrap();
    let mut folding = loaded(&engine, &component, 50 * DEFAULT_BUDGET);
    for (seq, (name, payload, ts)) in (1..).zip(history()) {
        folding
            .apply(STREAM, &envelope(seq, name, &payload, ts))
            .unwrap();
    }
    let snapshot = folding.snapshot(STREAM).unwrap();
    let mut asking = loaded(&engine, &component, DEFAULT_BUDGET / HEADROOM);
    asking.restore(STREAM, &snapshot).unwrap();
    let reading: Value =
        serde_json::from_str(&asking.query(STREAM, "mozaic:tune/digest", "{}").unwrap()).unwrap();
    assert_eq!(reading["rules"].as_array().unwrap().len(), 40);
    assert!(reading["moments"].as_array().unwrap().len() > 100);
    assert_eq!(reading["ruleLines"].as_array().unwrap().len(), 200);
    assert!(!reading["judging"].as_array().unwrap().is_empty());
    let kinds = |kind: &str| {
        reading["counters"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|counter| counter["kind"] == kind)
            .count()
    };
    assert_eq!(kinds("settingFlip"), 5);
    assert_eq!(kinds("panelSet"), 5);
    let named = reading["counters"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|counter| counter["kind"] == "panelSet")
        .all(|counter| {
            counter["place"]
                .as_str()
                .is_some_and(|place| place.starts_with("Room "))
        });
    assert!(named);
}
