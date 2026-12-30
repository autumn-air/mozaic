use super::*;

struct Fake;

impl Tools for Fake {
    fn call(&mut self, tool: &str, arguments: &str, _left: Duration) -> Called {
        let answer = match tool {
            "queue_list_items" => Ok(r#"[{"title":"a","stage":"next","notes":"long"},{"title":"b","stage":"done","notes":"long"}]"#.to_owned()),
            "git_branches" => Ok(r#"["main","topic"]"#.to_owned()),
            "echo" => Ok(arguments.to_owned()),
            _ => Err(format!("no tool named {tool}")),
        };
        let tool_ran = answer.is_ok();
        Called { answer, tool_ran }
    }
}

fn built_in() -> Code {
    Code::built_in().unwrap()
}

fn ran(script: &str) -> Ran {
    run(&built_in(), script, LIMITS, Fake)
}

fn returned(script: &str) -> String {
    ran(script).returned.unwrap()
}

fn refused(script: &str) -> String {
    ran(script).returned.unwrap_err()
}

#[test]
fn a_script_calls_two_tools_and_returns_only_what_it_filtered() {
    let ran = ran(
        "const items = await mozaic.queue_list_items({});
         const branches = await mozaic.git_branches();
         return { next: items.filter(i => i.stage === 'next').map(i => i.title), branches: branches.length };",
    );
    assert_eq!(ran.returned.unwrap(), r#"{"next":["a"],"branches":2}"#);
    assert_eq!(
        ran.tools,
        [
            ("queue_list_items".to_owned(), 1),
            ("git_branches".to_owned(), 1)
        ]
    );
}

#[test]
fn calls_take_arguments_and_can_be_awaited_together() {
    assert_eq!(
        returned("return await Promise.all([mozaic.echo({a: 1}), mozaic.echo()]);"),
        r#"[{"a":1},{}]"#
    );
    assert_eq!(returned("await mozaic.echo();"), "null");
}

#[test]
fn a_thrown_error_names_its_line() {
    assert_eq!(
        refused("const a = 1;\nthrow new Error('no ' + a);"),
        "line 2: no 1"
    );
    assert_eq!(
        refused("const a = 1;\n\nreturn missing(a);"),
        "line 3: missing is not defined"
    );
    assert_eq!(
        refused("const a = 1;\n\nawait mozaic.git_branches();\nreturn a.b.c;"),
        "line 4: cannot read property 'c' of undefined"
    );
    assert_eq!(
        refused("return await mozaic.file_show({});"),
        "line 1: no tool named file_show"
    );
    assert!(refused("const a = ;").starts_with("line 1: "));
    assert_eq!(refused("throw 'plain';"), "the script threw \"plain\"");
    assert_eq!(
        refused("await new Promise(() => {});"),
        "the script waits for a promise that nothing resolves"
    );
}

#[test]
fn an_endless_loop_is_stopped() {
    let limits = Limits {
        time: Duration::from_millis(300),
        ..LIMITS
    };
    let began = Instant::now();
    let reason = run(&built_in(), "for (;;) {}", limits, Fake)
        .returned
        .unwrap_err();
    assert_eq!(reason, "the script ran longer than 0.3 seconds");
    assert!(began.elapsed() < Duration::from_secs(5));
}

#[test]
fn too_much_memory_is_stopped() {
    assert_eq!(
        refused("const kept = []; for (;;) kept.push(new Array(100000).fill('x' + kept.length));"),
        "the script used more than 128 MB of memory"
    );
}

#[test]
fn endless_recursion_ends_with_a_reason() {
    let reason = refused("const again = () => again(); return again();");
    assert!(reason.contains("stack"), "{reason}");
}

#[test]
fn too_many_calls_are_stopped_even_when_the_script_catches_errors() {
    let limits = Limits { calls: 3, ..LIMITS };
    let ran = run(
        &built_in(),
        "for (;;) { try { await mozaic.git_branches(); } catch {} }",
        limits,
        Fake,
    );
    assert_eq!(
        ran.returned.unwrap_err(),
        "the script made more than 3 calls"
    );
    assert_eq!(ran.tools, [("git_branches".to_owned(), 3)]);
}

#[test]
fn a_script_has_no_way_to_a_file_the_environment_or_the_network() {
    assert_eq!(
        returned(
            "return ['process', 'require', 'fetch', 'XMLHttpRequest', 'WebSocket', 'std', 'os', 'Deno', '__call', 'console']
               .filter(name => typeof globalThis[name] !== 'undefined');"
        ),
        "[]"
    );
    assert!(refused("return await import('fs');").contains("fs"));
    assert!(refused("return await import('std');").contains("std"));
}

#[test]
fn the_engine_imports_no_files_or_network_and_one_thing_of_mozaics() {
    let Code { engine, component } = built_in();
    let imports: Vec<String> = component
        .component_type()
        .imports(&engine)
        .map(|(name, _)| name.to_owned())
        .collect();
    assert!(
        !imports
            .iter()
            .any(|name| name.contains("filesystem") || name.contains("sockets")),
        "{imports:?}"
    );
    let ours: Vec<&String> = imports
        .iter()
        .filter(|name| !name.starts_with("wasi:") && *name != "failure")
        .collect();
    assert_eq!(ours, ["call"]);
}

const LINES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/engines/lines.wasm"
));

fn added(wasm: &[u8]) -> Result<Code, String> {
    let cache = tempfile::tempdir().unwrap();
    Code::added(wasm, cache.path())
}

fn lines(script: &str, limits: Limits) -> Ran {
    run(&added(LINES).unwrap(), script, limits, Fake)
}

#[test]
fn a_second_language_calls_the_same_tools() {
    let ran = lines("git_branches\necho {\"a\":1}", LIMITS);
    assert_eq!(ran.returned.unwrap(), r#"{"a":1}"#);
    assert_eq!(
        ran.tools,
        [("git_branches".to_owned(), 1), ("echo".to_owned(), 1)]
    );
    assert_eq!(
        lines("\nfile_show", LIMITS).returned.unwrap_err(),
        "line 2: no tool named file_show"
    );
}

#[test]
fn an_added_engine_has_the_same_limits() {
    let quick = Limits {
        time: Duration::from_millis(500),
        ..LIMITS
    };
    for script in ["!loop", "!sleep"] {
        let began = Instant::now();
        assert_eq!(
            lines(script, quick).returned.unwrap_err(),
            "the script ran longer than 0.5 seconds",
            "{script}"
        );
        assert!(began.elapsed() < Duration::from_secs(5), "{script}");
    }
    assert_eq!(
        lines("!grow", LIMITS).returned.unwrap_err(),
        "the script used more than 128 MB of memory"
    );
    let few = Limits { calls: 2, ..LIMITS };
    let ran = lines("git_branches\ngit_branches\ngit_branches", few);
    assert_eq!(
        ran.returned.unwrap_err(),
        "the script made more than 2 calls"
    );
    assert_eq!(ran.tools, [("git_branches".to_owned(), 2)]);
}

#[test]
fn an_added_engine_gets_no_folders_network_or_environment() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    for script in ["!read /etc/hosts".to_owned(), format!("!connect {address}")] {
        let refused = lines(&script, LIMITS).returned;
        assert!(refused.is_err(), "{script}: {refused:?}");
    }
    assert_eq!(lines("!environment", LIMITS).returned.unwrap(), "0");
}

#[test]
fn memories_and_tables_are_counted_together() {
    let mut sandbox = Sandbox::new(&built_in().engine, LIMITS, Box::new(Fake));
    let guest = sandbox.store.data_mut();
    assert!(guest.memory_growing(0, 100 << 20, None).unwrap());
    assert!(guest.memory_growing(0, 20 << 20, None).unwrap());
    assert!(!guest.memory_growing(0, 20 << 20, None).unwrap());
    assert!(!guest.table_growing(0, 1 << 20, None).unwrap());
    assert!(guest.table_growing(0, 1 << 10, None).unwrap());
    assert!(guest.out_of_memory);
}

#[test]
fn an_engine_that_asks_for_more_is_refused() {
    let wants = wat::parse_str(r#"(component (import "mozaic:files/read" (func)))"#).unwrap();
    assert_eq!(
        added(&wants).err().unwrap(),
        "it asks for `mozaic:files/read`, and a script engine gets only Mozaic's `call`, and WASI with no folders, network or environment"
    );
}

#[test]
fn a_file_that_isnt_an_engine_says_so() {
    let broken = added(b"not wasm").err().unwrap();
    assert!(
        broken.starts_with("it isn't a wasm component: "),
        "{broken}"
    );
    let empty = wat::parse_str("(component)").unwrap();
    let ran = run(&added(&empty).unwrap(), "", LIMITS, Fake);
    let reason = ran.returned.unwrap_err();
    assert!(
        reason.starts_with("the script engine didn't start: "),
        "{reason}"
    );
}

#[test]
fn an_engine_is_compiled_once_into_mozaics_cache() {
    let cache = tempfile::tempdir().unwrap();
    let load = || Code::added(LINES, cache.path()).unwrap();
    let kept = || -> Vec<std::path::PathBuf> {
        std::fs::read_dir(cache.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    };
    load();
    let first = kept();
    assert_eq!(first.len(), 1, "{first:?}");
    let written = std::fs::metadata(&first[0]).unwrap().modified().unwrap();
    load();
    assert_eq!(kept(), first);
    assert_eq!(
        std::fs::metadata(&first[0]).unwrap().modified().unwrap(),
        written
    );
    std::fs::write(&first[0], "damaged").unwrap();
    let code = load();
    assert_eq!(run(&code, "echo", LIMITS, Fake).returned.unwrap(), "{}");
}
