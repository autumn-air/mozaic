mod common;

#[allow(dead_code)]
mod blocks {
    include!("generated/mozaic_blocks.rs");
}

use blocks::*;
use mozaic_wit_json::{Event, Fact, Query, U64};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Default, Serialize, Deserialize)]
struct Blocks {
    blocks: Vec<Block>,
}

impl Fold for Blocks {
    fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
        self.blocks.push(Block {
            block: event.payload.block,
            command: event.payload.command,
            exit_code: None,
        });
        Ok(())
    }

    fn block_exited(&mut self, event: Event<BlockExited>) -> Result<(), String> {
        let block = self
            .blocks
            .iter_mut()
            .find(|block| block.block == event.payload.block)
            .ok_or_else(|| format!("`{}` exited without starting", event.payload.block))?;
        block.exit_code = event.payload.exit_code;
        Ok(())
    }

    fn session_busy(&self) -> SessionBusyReply {
        self.blocks
            .last()
            .is_some_and(|block| block.exit_code.is_none())
    }

    fn last_blocks(&self, count: u32) -> LastBlocksReply {
        let start = self.blocks.len().saturating_sub(count as usize);
        self.blocks[start..].to_vec()
    }
}

fn envelope<F: Fact>(seq: u64, payload: &F) -> String {
    json!({
        "id": format!("01JC{seq:022}"),
        "seq": seq,
        "ts": 1_793_893_530_000_u64 + seq,
        "stream": "session:1",
        "source": "mozaic:blocks",
        "causedBy": null,
        "type": F::TYPE,
        "version": "0.2.0",
        "payload": payload,
    })
    .to_string()
}

fn started(seq: u64, block: &str) -> String {
    envelope(
        seq,
        &BlockStarted {
            block: block.into(),
            command: "cargo test".into(),
        },
    )
}

fn exited(seq: u64, block: &str) -> String {
    envelope(
        seq,
        &BlockExited {
            block: block.into(),
            exit_code: Some(0),
            duration_ms: U64(812),
        },
    )
}

fn ask<Q: Query>(state: &Blocks, query: &Q) -> Q::Reply {
    let args = serde_json::to_string(query).unwrap();
    serde_json::from_str(&blocks::query(state, Q::TYPE, &args).unwrap()).unwrap()
}

#[test]
fn apply_routes_each_fact_to_its_handler() {
    let mut state = Blocks::default();
    apply(&mut state, &started(1, "b-1")).unwrap();
    assert!(ask(&state, &SessionBusy {}));
    apply(&mut state, &exited(2, "b-1")).unwrap();
    assert!(!ask(&state, &SessionBusy {}));
}

#[test]
fn a_query_decodes_its_args_and_encodes_its_reply() {
    let mut state = Blocks::default();
    for (seq, block) in [(1, "b-1"), (2, "b-2"), (3, "b-3")] {
        apply(&mut state, &started(seq, block)).unwrap();
    }
    let last = ask(&state, &LastBlocks { count: 2 });
    let names: Vec<&str> = last.iter().map(|block| block.block.as_str()).collect();
    assert_eq!(names, ["b-2", "b-3"]);
}

#[test]
fn a_handler_sees_the_envelope() {
    #[derive(Default, Serialize, Deserialize)]
    struct Seen(Vec<(u64, u64)>);
    impl Fold for Seen {
        fn block_started(&mut self, event: Event<BlockStarted>) -> Result<(), String> {
            self.0.push((event.seq, event.ts));
            Ok(())
        }
        fn block_exited(&mut self, _: Event<BlockExited>) -> Result<(), String> {
            Ok(())
        }
        fn session_busy(&self) -> bool {
            false
        }
        fn last_blocks(&self, _: u32) -> Vec<Block> {
            Vec::new()
        }
    }
    let mut seen = Seen::default();
    apply(&mut seen, &started(7, "b-1")).unwrap();
    assert_eq!(seen.0, [(7, 1_793_893_530_007)]);
}

#[test]
fn a_handler_error_comes_back_from_apply() {
    let mut state = Blocks::default();
    assert_eq!(
        apply(&mut state, &exited(1, "b-9")).unwrap_err(),
        "`b-9` exited without starting"
    );
}

#[test]
fn a_fact_the_fold_doesnt_list_is_an_error() {
    let mut state = Blocks::default();
    let other = started(1, "b-1").replace("block-started", "block-paused");
    assert_eq!(
        apply(&mut state, &other).unwrap_err(),
        "this fold doesn't fold `mozaic:blocks/block-paused`"
    );
}

#[test]
fn an_unknown_query_is_an_error() {
    assert_eq!(
        blocks::query(&Blocks::default(), "mozaic:blocks/exploded", "{}").unwrap_err(),
        "this fold has no query `mozaic:blocks/exploded`"
    );
}

#[test]
fn a_payload_that_doesnt_match_its_type_is_an_error() {
    let mut state = Blocks::default();
    let wrong = started(1, "b-1").replace(r#""command":"cargo test""#, r#""command":7"#);
    let error = apply(&mut state, &wrong).unwrap_err();
    assert!(
        error.starts_with("`mozaic:blocks/block-started` payload: invalid type: integer `7`"),
        "{error}"
    );
}

#[test]
fn a_fold_with_no_queries_still_generates_a_query_function() {
    let file = common::generate_wit(&[
        "package t:x@0.1.0; interface facts { record started { at: u64 } } interface folds { use facts.{started}; }",
    ])
    .unwrap();
    assert!(file.rust.contains(
        "pub fn query<F: Fold>(_state: &F, name: &str, _args: &str) -> Result<String, String>"
    ));
}
