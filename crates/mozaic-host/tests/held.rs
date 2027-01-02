use std::collections::BTreeMap;

use wit_parser::{Function, Resolve, Type, TypeDefKind, WorldItem};

const HELD_FOLD: &str = include_str!("held/fold.wit");
const HELD_REACTOR: &str = include_str!("held/reactor.wit");
const HOST_FUNCTION: &str = "host func ";

type Described = BTreeMap<String, String>;

fn named(resolve: &Resolve, ty: &Type) -> String {
    let Type::Id(id) = ty else {
        return format!("{ty:?}");
    };
    let ty = &resolve.types[*id];
    ty.name.clone().unwrap_or_else(|| kind(resolve, &ty.kind))
}

fn perhaps(resolve: &Resolve, ty: Option<&Type>) -> String {
    ty.map_or_else(|| "_".to_owned(), |ty| named(resolve, ty))
}

fn kind(resolve: &Resolve, kind: &TypeDefKind) -> String {
    match kind {
        TypeDefKind::Record(record) => {
            let fields: Vec<String> = record
                .fields
                .iter()
                .map(|field| format!("{}: {}", field.name, named(resolve, &field.ty)))
                .collect();
            format!("record {{{}}}", fields.join(", "))
        }
        TypeDefKind::Variant(variant) => {
            let cases: Vec<String> = variant
                .cases
                .iter()
                .map(|case| format!("{}({})", case.name, perhaps(resolve, case.ty.as_ref())))
                .collect();
            format!("variant {{{}}}", cases.join(", "))
        }
        TypeDefKind::Tuple(tuple) => {
            let types: Vec<String> = tuple.types.iter().map(|ty| named(resolve, ty)).collect();
            format!("tuple<{}>", types.join(", "))
        }
        TypeDefKind::Option(ty) => format!("option<{}>", named(resolve, ty)),
        TypeDefKind::List(ty) => format!("list<{}>", named(resolve, ty)),
        TypeDefKind::Result(result) => format!(
            "result<{}, {}>",
            perhaps(resolve, result.ok.as_ref()),
            perhaps(resolve, result.err.as_ref())
        ),
        TypeDefKind::Type(ty) => format!("type {}", named(resolve, ty)),
        other => format!("{other:?}"),
    }
}

fn signature(resolve: &Resolve, function: &Function) -> String {
    let params: Vec<String> = function
        .params
        .iter()
        .map(|param| format!("{}: {}", param.name, named(resolve, &param.ty)))
        .collect();
    format!(
        "{:?} ({}) -> {}",
        function.kind,
        params.join(", "),
        perhaps(resolve, function.result.as_ref())
    )
}

fn world_item(resolve: &Resolve, item: &WorldItem) -> String {
    match item {
        WorldItem::Interface { .. } => "interface".to_owned(),
        WorldItem::Function(function) => signature(resolve, function),
        WorldItem::Type { id, .. } => kind(resolve, &resolve.types[*id].kind),
    }
}

fn described(wit: &str) -> Described {
    let mut resolve = Resolve::default();
    let package = resolve.push_source("held.wit", wit).unwrap();
    let package = &resolve.packages[package];
    let mut items = Described::from([("package".to_owned(), package.name.to_string())]);
    for (name, id) in &package.interfaces {
        let interface = &resolve.interfaces[*id];
        items.insert(name.clone(), "interface".to_owned());
        for (ty, id) in &interface.types {
            let ty = format!("{name} type {ty}");
            items.insert(ty, kind(&resolve, &resolve.types[*id].kind));
        }
        for (function, item) in &interface.functions {
            let function = format!("{name} func {function}");
            items.insert(function, signature(&resolve, item));
        }
    }
    for (name, id) in &package.worlds {
        let world = &resolve.worlds[*id];
        items.insert(name.clone(), "world".to_owned());
        for (way, all) in [("import", &world.imports), ("export", &world.exports)] {
            for (key, item) in all {
                let key = resolve.name_world_key(key);
                items.insert(format!("{name} {way} {key}"), world_item(&resolve, item));
            }
        }
    }
    items
}

fn fold_differs(now: &str) -> bool {
    described(now) != described(HELD_FOLD)
}

fn reactor_without_new_host_functions(now: &str) -> Described {
    let held = described(HELD_REACTOR);
    let mut now = described(now);
    now.retain(|item, _| held.contains_key(item) || !item.starts_with(HOST_FUNCTION));
    now
}

fn reactor_differs(now: &str) -> bool {
    reactor_without_new_host_functions(now) != described(HELD_REACTOR)
}

fn edited(wit: &str, from: &str, to: &str) -> String {
    assert!(wit.contains(from), "{from}");
    wit.replacen(from, to, 1)
}

#[test]
fn the_fold_interface_is_the_one_built_folds_were_made_for() {
    assert_eq!(
        described(include_str!("../../../wit/fold.wit")),
        described(HELD_FOLD),
        "wit/fold.wit changed, so folds built before it no longer load"
    );
}

#[test]
fn the_reactor_interface_is_the_one_built_reactors_were_made_for_with_only_host_functions_added() {
    assert_eq!(
        reactor_without_new_host_functions(include_str!("../../../wit/reactor.wit")),
        described(HELD_REACTOR),
        "wit/reactor.wit changed by more than a new function in `interface host`, so reactors built before it no longer load"
    );
}

#[test]
fn a_comment_or_a_new_host_function_is_no_difference() {
    let commented = edited(
        HELD_REACTOR,
        "  record command {",
        "  /// New.\n  record command {",
    );
    assert!(!reactor_differs(&commented));
    let added = edited(
        HELD_REACTOR,
        "interface host {\n  use types.{asked, command, content-ref, panel-wanted, process, setting-change, timer, watcher};\n",
        "interface host {\n  use types.{asked, command, content-ref, panel-wanted, process, setting-change, timer, watcher};\n  fly: func(to: option<list<string>>) -> result<command, u32>;\n",
    );
    assert!(!reactor_differs(&added));
    assert!(!fold_differs(&format!("// New.\n{HELD_FOLD}")));
}

#[test]
fn any_other_change_is_a_difference() {
    for (from, to) in [
        ("kill: func(process: process);", ""),
        (
            "kill: func(process: process);",
            "kill: func(process: string);",
        ),
        (
            "kill: func(process: process);",
            "kill: func(process: process) -> bool;",
        ),
        (
            "line: option<u32>,",
            "line: option<u32>, column: option<u32>,",
        ),
        ("bytes: u64,", "bytes: u32,"),
        ("later(u32),", "later(u32), never,"),
        ("type asked = u32;", "type asked = u32; type extra = u32;"),
        (
            "import host;",
            "import host; import types;  import more: func();",
        ),
        (
            "world reactor {",
            "interface more { go: func(); }\n\nworld reactor {",
        ),
        ("reactor@0.1.0", "reactor@0.2.0"),
    ] {
        assert!(reactor_differs(&edited(HELD_REACTOR, from, to)), "{to}");
    }
    for (from, to) in [
        ("world fold {", "world fold {\n  export more: func();"),
        ("state: list<u8>", "state: string"),
    ] {
        assert!(fold_differs(&edited(HELD_FOLD, from, to)), "{to}");
    }
}
