mod common;

#[allow(dead_code)]
mod blocks {
    include!("generated/mozaic_blocks.rs");
}

use blocks::*;
use common::generate_wit;
use mozaic_wit_json::{Fact, Query, Request, U64, WitResult};
use mozaic_witgen::{Catalog, Entry, Invalid};
use wit_parser::Resolve;

fn catalog() -> Catalog {
    let mut resolve = Resolve::default();
    let package = resolve
        .push_file(common::path("tests/fixtures/blocks/blocks.wit"))
        .unwrap();
    Catalog::new(&resolve, package).unwrap()
}

fn validate_fact<F: Fact>(catalog: &Catalog, fact: &F) -> Result<(), Invalid> {
    let Some(Entry::Fact(validator)) = catalog.get(F::TYPE) else {
        panic!("{} isn't a fact in the catalog", F::TYPE);
    };
    validator.validate(&serde_json::to_value(fact).unwrap())
}

fn validate_request<R: Request>(
    catalog: &Catalog,
    request: &R,
    reply: &R::Reply,
) -> [Result<(), Invalid>; 2] {
    let Some(Entry::Request {
        payload,
        reply: reply_validator,
    }) = catalog.get(R::TYPE)
    else {
        panic!("{} isn't a request in the catalog", R::TYPE);
    };
    [
        payload.validate(&serde_json::to_value(request).unwrap()),
        reply_validator.validate(&serde_json::to_value(reply).unwrap()),
    ]
}

fn validate_query<Q: Query>(
    catalog: &Catalog,
    query: &Q,
    reply: &Q::Reply,
) -> [Result<(), Invalid>; 2] {
    let Some(Entry::Query {
        args,
        reply: reply_validator,
    }) = catalog.get(Q::TYPE)
    else {
        panic!("{} isn't a query in the catalog", Q::TYPE);
    };
    [
        args.validate(&serde_json::to_value(query).unwrap()),
        reply_validator.validate(&serde_json::to_value(reply).unwrap()),
    ]
}

fn refusal(wit: &str) -> String {
    generate_wit(&[wit]).err().unwrap().to_string()
}

#[test]
fn generated_events_carry_their_type() {
    assert_eq!(BlockExited::TYPE, "mozaic:blocks/block-exited");
    assert_eq!(Run::TYPE, "mozaic:blocks/run");
}

#[test]
fn the_catalog_accepts_what_the_generated_types_write() {
    let catalog = catalog();
    assert_eq!(catalog.version(), "0.2.0");
    let exited = BlockExited {
        block: "b-1".into(),
        exit_code: None,
        duration_ms: U64(12),
    };
    assert_eq!(validate_fact(&catalog, &exited), Ok(()));
    let run = Run {
        command: "ls".into(),
        cwd: "/".into(),
    };
    let busy = WitResult::Err {
        value: RunError::SessionBusy,
    };
    assert_eq!(validate_request(&catalog, &run, &busy), [Ok(()), Ok(())]);
    let cleared = WitResult::Ok { value: () };
    assert_eq!(
        validate_request(&catalog, &Clear {}, &cleared),
        [Ok(()), Ok(())]
    );
}

#[test]
fn the_catalog_checks_a_payload_against_its_own_type() {
    let catalog = catalog();
    let Some(Entry::Fact(exited)) = catalog.get(BlockExited::TYPE) else {
        panic!();
    };
    let started = serde_json::json!({"block": "b-1", "command": "ls"});
    assert_eq!(
        exited.validate(&started).unwrap_err().to_string(),
        ".: missing key `durationMs`"
    );
    let unfinished = serde_json::json!({"block": "b-1", "durationMs": "12"});
    assert_eq!(exited.validate(&unfinished), Ok(()));
}

#[test]
fn an_unknown_type_is_not_in_the_catalog() {
    assert!(catalog().get("mozaic:blocks/exploded").is_none());
}

#[test]
fn a_type_other_than_a_record_defined_in_facts_is_refused() {
    let error = refusal("package t:x@0.1.0; interface facts { enum channel { stdout } }");
    assert!(
        error.starts_with("`channel` in `facts` isn't a record."),
        "{error}"
    );
}

#[test]
fn a_function_in_facts_is_refused() {
    let error = refusal("package t:x@0.1.0; interface facts { run: func() -> result; }");
    assert_eq!(
        error,
        "`facts` holds records, so the function `run` belongs in `requests`"
    );
}

#[test]
fn a_type_defined_in_requests_is_refused() {
    let error = refusal("package t:x@0.1.0; interface requests { type id = string; }");
    assert_eq!(
        error,
        "`requests` holds functions, so define `id` in another interface and `use` it"
    );
}

#[test]
fn a_request_has_to_return_a_result() {
    for function in ["run: func(command: string);", "run: func() -> string;"] {
        let error = refusal(&format!(
            "package t:x@0.1.0; interface requests {{ {function} }}"
        ));
        assert_eq!(
            error,
            "request `run` has to return a `result<reply, error>`"
        );
    }
}

#[test]
fn a_fact_and_a_request_with_the_same_name_are_refused() {
    let error = refusal(
        "package t:x@0.1.0;
        interface facts { record run { command: string } }
        interface requests { run: func() -> result; }",
    );
    assert_eq!(error, "`run` is both a fact and a request");
}

#[test]
fn a_request_named_like_a_type_is_refused() {
    let error = refusal(
        "package t:x@0.1.0;
        interface types { record run-reply { ok: bool } }
        interface requests { run: func() -> result; }",
    );
    assert_eq!(
        error,
        "`run-reply` is defined in both `types` and `requests`; type names must be unique within a package"
    );
}

#[test]
fn a_package_with_events_needs_a_version() {
    let error = refusal("package t:x; interface facts { record started { at: u64 } }");
    assert_eq!(
        error,
        "`t:x` declares events, so it needs a version (`package t:x@0.1.0;`)"
    );
}

#[test]
fn generated_queries_carry_their_type_and_reply() {
    assert_eq!(SessionBusy::TYPE, "mozaic:blocks/session-busy");
    let busy: <SessionBusy as Query>::Reply = true;
    let last: <LastBlocks as Query>::Reply = Vec::<Block>::new();
    assert!(busy && last.is_empty());
}

#[test]
fn the_catalog_checks_query_args_and_replies() {
    let catalog = catalog();
    let block = Block {
        block: "b-1".into(),
        command: "ls".into(),
        exit_code: Some(0),
    };
    assert_eq!(
        validate_query(&catalog, &LastBlocks { count: 1 }, &vec![block]),
        [Ok(()), Ok(())]
    );
    assert_eq!(
        validate_query(&catalog, &SessionBusy {}, &false),
        [Ok(()), Ok(())]
    );
    let Some(Entry::Query { reply, .. }) = catalog.get(SessionBusy::TYPE) else {
        panic!();
    };
    assert_eq!(
        reply
            .validate(&serde_json::json!("yes"))
            .unwrap_err()
            .to_string(),
        ".: invalid type: string \"yes\", expected a boolean"
    );
}

#[test]
fn the_catalog_lists_the_facts_the_fold_folds() {
    assert_eq!(catalog().folds(), [BlockStarted::TYPE, BlockExited::TYPE]);
}

const FACTS: &str = "interface facts { record started { at: u64 } }";

#[test]
fn a_type_defined_in_queries_is_refused() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface folds {{ use facts.{{started}}; }} interface queries {{ type id = string; }}"
    ));
    assert_eq!(
        error,
        "`queries` holds functions, so define `id` in another interface and `use` it"
    );
}

#[test]
fn a_query_has_to_return_a_value() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface folds {{ use facts.{{started}}; }} interface queries {{ ping: func(); }}"
    ));
    assert_eq!(error, "query `ping` has to return a value");
}

#[test]
fn queries_need_a_fold() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface queries {{ count: func() -> u32; }}"
    ));
    assert_eq!(
        error,
        "`queries` reads a fold's state, so list the facts it folds in `interface folds`"
    );
}

#[test]
fn a_query_named_like_a_fact_is_refused() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface folds {{ use facts.{{started}}; }} interface queries {{ started: func() -> bool; }}"
    ));
    assert_eq!(error, "`started` is both a fact and a query");
}

#[test]
fn a_function_in_folds_is_refused() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface folds {{ count: func() -> u32; }}"
    ));
    assert_eq!(
        error,
        "`folds` lists facts with `use`, so the function `count` belongs in `queries`"
    );
}

#[test]
fn a_type_defined_in_folds_is_refused() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface folds {{ record state {{ count: u32 }} }}"
    ));
    assert_eq!(
        error,
        "`folds` lists facts with `use`, so `state` can't be defined there"
    );
}

#[test]
fn folds_lists_only_facts() {
    let error = refusal(&format!(
        "package t:x@0.1.0; {FACTS} interface types {{ type id = string; }} interface folds {{ use types.{{id}}; }}"
    ));
    assert_eq!(
        error,
        "`id` in `folds` isn't a fact. `folds` lists records from `interface facts`"
    );
}

#[test]
fn folding_another_packages_facts_is_refused_for_now() {
    let other = "package t:other@0.1.0; interface facts { record pinged { at: u64 } }";
    let error = generate_wit(&[
        other,
        "package t:x@0.1.0; interface folds { use t:other/facts@0.1.0.{pinged}; }",
    ])
    .err()
    .unwrap()
    .to_string();
    assert_eq!(
        error,
        "`pinged` comes from another package, and folding another package's facts isn't supported yet"
    );
}

#[test]
fn a_query_or_request_keeps_its_doc_comment() {
    let wit = mozaic_witgen::WitPackage::parse(&[r#"package t:documented@0.1.0;

interface facts {
  record seen {
    name: string,
  }
}

interface folds {
  use facts.{seen};
}

interface requests {
  /// Switch to a branch.
  switch: func(name: string) -> result<_, string>;
  plain: func() -> result<_, string>;
}

interface queries {
  /// The current one.
  current: func() -> option<string>;
}
"#])
    .unwrap();
    let catalog = Catalog::new(&wit.resolve, wit.package).unwrap();
    assert_eq!(
        catalog.doc("t:documented/switch"),
        Some("Switch to a branch.")
    );
    assert_eq!(
        catalog.doc("t:documented/current"),
        Some("The current one.")
    );
    assert_eq!(catalog.doc("t:documented/plain"), None);
}
