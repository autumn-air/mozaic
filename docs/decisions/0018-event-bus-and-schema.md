# 0018 Event bus and schema

Status: accepted · Covers: D44–D48, D81, D88

## Context
ADR 0015 needs type safety across Rust, WASM guests, and TS/Effect, on a bus with a very large number of event types.

## Decision
- **D44:** **WIT is the single source of truth** for events (facts and requests), folds, and the declarative UI vocabulary.
  - **Revised in M3 planning:** event payloads cross the WASM boundary as **JSON strings** inside the D45 envelope (`emit(envelope)`, a fold's `apply(event)`). Capability imports (`spawn`, `watch`, …) stay typed WIT.
    - **The daemon and every Rust guest share the generator's Rust types** for event payloads. wit-bindgen generates only world functions and typed capability imports. (Amended in M3 slice 0. The first version had guests decode into wit-bindgen's own types.)
    - The daemon decodes only the core events it acts on. Extension events pass through as JSON.
    - The daemon validates every emitted event against the emitter's WIT before it's logged.
  - Effect Schemas come from a custom generator built on `wit-parser`.
  - MCP tool input schemas come from the Effect Schemas (`JSONSchema.make`).
  - Events are namespaced by WIT package (`mozaic:terminal`, `mozaic:agent`, `acme:slots`). An extension that reacts to another extension's events imports that extension's package. An extension that logs another package's facts lists them in `interface logs`; each one carries that package's version and names the logging extension as its `source` (D97).
  - Live updates are declared in `interface live` (D95). They're typed and checked like facts, but they aren't events: never logged, never upcast, and free to change between versions.
- **D45:** **Everything on the bus is an event, marked in WIT as a fact or a request.**
  - **Fact:** past tense (`mozaic:terminal/block-exited`). Any number of handlers.
  - **Request:** (`mozaic:terminal/run`). Exactly one handler, chosen at registration. It always gets a typed reply or a typed error, linked by `caused-by`. `bus.request(...)` reads like a function call.
  - Clients attach with a snapshot at sequence N, then the events after N. **Revised in slice 1 (D79, ADR 0019):** windows read fold state through live queries, since fold state is private (D49).
  - **Settled in M3 slice 0: WIT marks events by interface.**
    - Every record defined in `interface facts` is a fact.
    - Every function in `interface requests` is a request. Its parameters are the payload, and its `result<reply, error>` types the reply.
    - Helper types live in any other interface and are brought in with `use`.
    - Functions in `interface queries` read a fold's state (ADR 0019). They aren't events.
    - Facts brought into `interface folds` with `use` are the ones the package's fold folds (ADR 0019).
    - The envelope `type` is the package plus the name, without a version: `mozaic:terminal/block-exited`, `mozaic:terminal/run`.

- **D88 (slice 2):** **The shell and windows reach a reactor through D45 requests.** A request's one handler is the reactor of the extension whose package declares it.
  ```wit
  interface requests {
    prompt: func(text: string) -> result<turn, prompt-error>;
    answer-permission: func(ask: u64, option: string) -> result<_, answer-error>;
    cancel: func() -> result<_, cancel-error>;
  }
  ```
  - **From the shell:** the zsh integration sends a line starting with `@` as an escape sequence instead of running it, and the daemon turns it into the agent's `prompt` request on that terminal's stream.
  - **From a window:** the window protocol gains a `request` message, answered by a `replied` message with the same id.
  - **To the reactor:** the daemon logs the request and delivers it in the handler's inbox (D86). It arrives as an `event` message, and the generated `react` routes it to the request's handler (settled when it was built). The reactor answers through a `reply` import, and the daemon logs the reply, linked by `caused-by`, and sends it back to whoever asked.
  - So a prompt and every answer you gave survive a restart, and a window learns whether its click took effect.
  - **Settled in slice 2: a reply is logged under its request's type plus `#reply`** (`mozaic:agent/prompt#reply`), caused by the request. Its payload is the request's `result`, checked with the catalog's reply validator, and it carries the package's version like any event. No WIT name can contain `#`, so a reply type never collides with a fact, and a reactor that hears a request by its type never hears the replies.
  - **Settled in slice 2: the daemon answers a request its reactor can't.** When the reactor crashes while a request waits, returns an error from handling it, gives an answer its WIT refuses, or is reinstalled, the daemon logs the request's `#reply` itself, with itself as the source and a third case only it may write: `{"_tag": "failed", "value": "mozaic:agent crashed: …"}`. So every request ends with exactly one reply. A request for a package with no running reactor, or with a payload its WIT refuses, is refused before it's logged. A request still waiting when the daemon stops gets its `failed` reply when its reactor next starts ("mozaicd stopped before mozaic:agent answered").
  - **Settled in slice 2: a request's handler either answers now or says how long it needs.** The generated handler returns `Answer::Now(reply)` or `Answer::Later(within)`, so it can't forget to answer. An answer given later goes through the `reply` import, and only for a request whose handler returned `Later`. When `within` passes first, the daemon writes the `failed` reply ("mozaic:agent said it would answer within 600 s and didn't"), and a late reply is refused. A request a window sends has `mozaic:window` as its source.
  Every event uses one envelope: `id` (ULID), `seq`, `ts`, `stream`, `source`, `caused-by`, `type`, `version`, `payload`.
  - **Settled in M3 slice 0: the envelope's JSON.**
    ```json
    {"id":"01JC…","seq":812,"ts":1793893530175,"stream":"session:3","source":"mozaic:blocks",
     "causedBy":null,"type":"mozaic:blocks/block-exited","version":"0.2.0","payload":{…}}
    ```
    Keys are camelCase. `seq` and `ts` (Unix milliseconds, stamped by the log) are plain JSON numbers, `causedBy` is the cause's `id` or null, and `payload` is the event's WIT-JSON object. Since its numbers don't follow WIT-JSON's rule that u64 is a decimal string, the envelope is written by hand in Rust (`mozaic_wit_json::Event`) and checked on its own. TS gets its envelope in slice 1, when windows first read events.
- **D46:** **One log, many streams.** A single append-only log; every event names a stream (session, panel, workspace). A pool panel shared by several workspaces keeps one history. Clients subscribe by stream.
- **D47:** **Upcast on read.** Stored events keep their version and are never rewritten. Old versions are converted to the current shape as they're read, so consumers only handle the latest.
  - **Settled in M3 slice 0: an event's version is its WIT package version.**
    - The envelope `version` is the version of the package the emitter was built with (`"0.1.0"`).
    - Each published version is kept beside the package as `wit/history/<package>@<version>.wit`, in the extension's own folder (`extensions/<name>/wit/history/`) since Release 1.
    - The generator diffs each version against the one before it. An event whose JSON shape is unchanged needs nothing. A changed one fails the build until it has an upcaster from the old generated type to the new one.
    - Upcasters are pure, so they're exported from `folds.wasm`. A stored event is upcast one version at a time, up to the current one.
    - **Every extension that publishes events ships a `folds.wasm`,** even one with no folds, so its upcasters have a home (settled in the slice 0 cleanup). The host refuses to make a `CurrentEvent` for a package with no `folds.wasm` installed, rather than passing an unconverted event along as current.
- **D48:** **JSON text frames for bus events, packed binary frames for terminal grid updates,** on the same WebSocket.
- **D81 (slice 1):** **The window protocol is defined in WIT.** A `mozaic:window` package describes what a window and the daemon send each other: subscribing to a query and its answers, keystrokes, resizes, and notices. Rust and TS use its generated types like any package's, so one schema source covers events, queries, and the protocol. A query's arguments and answers travel as JSON text, typed by the query's own package. Terminal frames stay binary, in `mozaic-vt`'s format (D48).

## Consequences
- WIT has no refinements (non-empty, ranges). Constraints come from a doc-comment convention that the generator reads.
- The generator is ours to build and maintain. It maps kebab-case to camelCase and variants to tagged unions.
- A breaking schema change surfaces as a build failure in every extension that imports the package.
- The daemon routes and stores events from extensions it was never compiled against, because payloads are JSON. Validation on emit is the only check, since the canonical ABI no longer types the payload.
- Each guest parses JSON for every event it handles. Events are small, and P5 showed that the per-event cost came from state, not from events.
- A non-Rust guest (M6) needs a Mozaic-JSON codec in its own language, as TS already has.

## Options considered
- **Rust-first** (serde + specta): fastest to start, but extensions would need a hand-kept WIT copy.
- **Effect-first:** best TS ergonomics and refinements, but the backend's types would be generated.

## Feedback log
- **M1 interview, 2026-11-03.** WIT chosen after comparing snippets of all three.
- **M1 interview, 2026-11-03.** One log with many streams; upcast on read. D45 reopened:
  > "I kindwa want everything to be an event, as the events are how extensions talk to each other, no?"
- **M1 interview, 2026-11-03.** Facts and requests accepted; JSON + binary grid frames accepted. Replay questioned, so whether the log is the source of truth moved to ADR 0019:
  > "the idea of replaying terminal commands, etc. sounds terrifying to me. Not to mention, wouldn't this take a lot of time?"
- **M3 planning, 2026-11-03: D44 revised, JSON payloads at the WASM boundary.**
  - The question was whether to put serde on the bindgen types or convert at the boundary (P3's open item).
  - Both only cover events the daemon is compiled with. The daemon also has to route events from extensions it has never seen (D44 imports, D57 hot reload).
  - wasmtime 50's `bindgen!` takes only `additional_derives`, so it can't attach P3's encoding to host types.
  - Chosen over three typed options: serde impls on the bindgen types, conversion at the boundary, and a runtime `Val` codec.
- **M3 slice 0, 2026-11-03: `F32` keeps rounding on encode.** The new property test found that the TS `F32` type accepts any finite number, while encoding rounds it to f32, so `0.1` comes back as `0.10000000149…`.
  - Narrowing the type to exact f32 values was considered. It would have made the types honest, but it would have required `Math.fround(0.1)` at every call site and a custom Effect generator.
  - Kept as in P3: you can write `scale: 0.1` in TS, and it's rounded on the wire.
- **M3 slice 0, 2026-11-03: guests share the generator's Rust types; no serde attributes on wit-bindgen types.** A probe with wit-bindgen 0.63 on the fixture WIT showed:
  - **No event types are generated** for a world whose functions take JSON strings. wit-bindgen only emits them with `generate_unused_types`.
  - **Plain serde derives on its types give the wrong encoding:**
    - snake_case keys
    - u64 as a JSON number
    - externally tagged variants and `Result`s (`{"BlockExited":…}`, `{"Ok":…}`)
    - bare variant payloads (`{"Process":4242}`)
    - flags generated as bitflags, which won't derive at all
  - **Matching the encoding would need:** per-field attributes, serde_with adapters for u64/s64/f32 at any depth, hand-written impls for flags, and wrapped payloads.
  - **The generator's types already match Effect byte for byte,** the spike's fold ran them inside a guest, and `mozaic-wit-json` builds for both guest targets. The fast tier now checks that it still does.
- **M3 slice 0, 2026-11-04: `list<u8>` is padded standard base64,** replacing P3's array of numbers. Any list whose element resolves to `u8` qualifies, including through an alias.
  - Rust: a `Bytes` newtype on the `base64` crate's `STANDARD` engine, which already rejects non-canonical input.
  - TS: Effect's `Uint8ArrayFromBase64` accepts `AR==` and a trailing newline. `Bytes` adds a check that decoding and re-encoding gives back the same string.
  - Standard padded base64 was chosen over unpadded base64url because both runtimes and Effect's own JSON serializer use it.
  - Five invalid cases were added (22 in all), plus a plain `u8` field so the u8 range check stays covered.
- **M3 slice 0, 2026-11-04: validation on emit is `mozaic_witgen::Validator`.**
  - It compiles a WIT type once, when an extension loads, and refuses types with no JSON encoding at that point. Each emit is then checked against the compiled shape. Errors name the path, e.g. `` .events[7]: unknown key `extra` ``.
  - Primitives are checked with the `mozaic-wit-json` types, so the validator can't disagree with the generated Rust types about them.
  - It matches Effect, which is stricter than serde in three cases. Generated enums now set `deny_unknown_fields`, which closes one: an extra key on a value variant. serde still accepts an extra key on a unit variant and a missing `option` key, so `invalid.json` flags those two with `serdeAccepts`. The log only ever holds validated events, so Rust never reads either shape.
  - It lives in `mozaic-witgen`, next to the generator, so both share the naming and alias rules.
  - **The log has to store the parsed value re-serialized, not the guest's text.** A duplicate key passes validation (the last one wins, as in `JSON.parse`), but Rust's typed decode rejects it.
  - Still open: how the daemon finds the WIT type for an envelope's `type`. That comes with the envelope and the log.
- **M3 slice 0, 2026-11-04: events are marked by interface (D45), and an event's version is its package version (D47).**
  - Marking options: role interfaces, one `variant fact` and one `variant request` per package (as in the spike), or doc-comment markers (`/// @fact`). Role interfaces won because wit-parser checks all of it. A request's reply and error types come from its function's `result`, where the variant option would have linked them by name and the markers would go unchecked.
  - Version options: the package version, a per-event number computed from the same history, or old shapes kept beside the current one (`block-exited-v1`). The package version won because it's WIT's own versioning, and the diff catches a shape change that forgot to bump. A suffix can't catch that.
  - A probe with wit-parser 0.263 loaded `mozaic:terminal@0.1.0` and `@0.2.0` into one `Resolve` side by side, and read a request function's parameters and result.
  - The generator has to reject:
    - a type other than a record defined in `facts`
    - a fact and a request with the same name
    - a changed event without an upcaster
  - Still open, for the bus step: the `type` a reply's envelope carries (settled in slice 2, under D88), and what an upcaster does with an event removed in a later version.
- **M3 slice 0, 2026-11-04: the generator reads `facts` and `requests`.**
  - It writes one file per package, so a type brought in with `use` is defined once. A name defined in two interfaces is refused. So is a type from another package, until cross-package generation is needed.
  - A request has to return a `result`, which keeps D45's "a typed reply or a typed error". `clear: func() -> result` replies `{"_tag": "ok", "value": null}`.
  - Each request becomes a payload struct (`Run`) and a reply alias (`RunReply`). Facts and requests implement `mozaic_wit_json::Fact` and `Request`, which carry `TYPE`. TS gets `facts` and `requests` maps from type to schema.
  - **The daemon looks event types up in `mozaic_witgen::Catalog`,** which answers the open item above. Given a package, it holds a validator for each fact, and a payload and reply validator for each request, keyed by `type`. Guests don't stamp a version: the daemon stamps it from the catalog.
- **Slice 2, 2026-11-06: a package's WIT loads with the other packages in its folder,** so `use` can name them (`use mozaic:terminal/facts.{cwd-changed}`). A history file loads with the current packages, never another version of its own. A package's Rust types live in a crate named after it, `namespace_name` (`mozaic_terminal`), and generated code names another package's types through that crate.
- **M3 slice 0, 2026-11-04: the generator reads `wit/history/`.**
  - Each version loads into its own `Resolve`, and every file has to be a version of the same package.
  - Neighboring versions are compared through their catalogs, by JSON shape. Field and case order don't count, so reordering a record needs no upcaster.
  - **A changed event becomes a method on a generated `Upcasters` trait:** `fn block_exited_0_1_0(old: v0_1_0::BlockExited) -> BlockExited`. The old types come in `pub mod v0_1_0`, and `upcast::<U>(type, version, payload)` runs every step from the stored version to the current one. A request's payload is upcast the same way as a fact.
  - A guest that skips an upcaster doesn't compile. Checked in a scratch crate: rustc fails with E0046, "missing `block_exited_0_1_0`".
  - A current version that's already in history has to match it, or the build says to bump the package version.
  - Refused for now: removing an event, turning a fact into a request, changing a reply (a reply now has its own type, so it can get an upcaster like a fact once something reads stored replies), and a history version newer than the current one.
  - **Slice 1, 2026-11-06: a changed query needs no upcaster.** A query's answer is computed by the current fold each time and never stored, so there's nothing old to convert. Its callers are generated from the same WIT and change with it. Removing a query is still refused. The rule was lifted when `mozaic:terminal` 0.2.0 added the command's colors to `block`, which `last-blocks` returns.
  - **Slice 1, 2026-11-06: a package reads only its own history.** `wit/history/` is shared by every package in `wit/`, so the generator loads only files named `<package>@<version>.wit` for the package it's building.
- **M3 slice 0, 2026-11-05: the envelope's `seq` and `ts` are JSON numbers.** Raised while generating the fold dispatch, which parses the envelope. Chosen over WIT-JSON's decimal strings, which keep one encoding rule but make every TS client compare `seq` as a `bigint`. JS loses precision only above 2^53, which is 9 quadrillion events or the year 287,396 in milliseconds.
- **Slice 0 cleanup, 2026-11-05: every extension that publishes events ships a `folds.wasm`.** The audit found the host passing an event along as current, unconverted, when no `folds.wasm` was installed for its package. That bypassed the type meant to guarantee every event a reader sees is upcast. Three options were offered, and Autumn chose a `folds.wasm` for every extension that publishes events:
  - **Chosen over passing current-version events through and refusing only old ones,** which needs no `folds.wasm` until an event changes. But the host would need a second place to learn each package's version, and an extension would behave differently before and after its first change.
  - **Chosen over a separate `upcast.wasm`,** which keeps converting apart from folding, but adds a third file to every extension when `folds.wasm` already holds the upcasters and is already pure.
  - `mozaic build` already makes `folds.wasm` from the same crate as the reactor (D53), and the generator already puts `upcast` in it. An extension with only a reactor still ships about 100 KB.
- **Slice 0 cleanup, 2026-11-06: floats are finite on the wire, and 64-bit integers are canonical decimals.** The audit found two gaps between the runtimes.
  - **Floats:** Rust wrote a non-finite `f32` or `f64` as `null`, which every decoder rejects, so one bad emit would stop a stream for good. Encoding now refuses it. A generated `f64` is now the checked `F64` newtype, like `F32`. TS already refused.
  - **Integers:** Rust accepted the u64 and s64 strings `"+5"` and `"007"`, and TS accepted `"-0"` and `"-007"`. Both now take only `0`, or digits with no leading zero, with a `-` only for s64. Six invalid cases were added (31 in all).
- **Slice 0 cleanup, 2026-11-06: generated names.** The audit found WIT names that made Rust code that didn't compile, or JSON that TS read differently.
  - **JSON keys and tags are the WIT name in camelCase, keeping an uppercase word's case** (`URL-path` is `URLPath`), the same in TS, Rust, and the validator. Rust identifiers are lowercase snake case, and a field or case gets an explicit `#[serde(rename)]` when its key differs from what serde would derive.
  - **Rust keywords:** `self`, `super`, and `crate` become `self_` and so on, `Self` becomes `Self_`, and every other strict or reserved keyword through the 2024 edition (`gen`, `try`) becomes a raw identifier.
  - **A query's parameters can have any name.** The generated `query` reads them from one decoded value instead of destructuring into locals.
  - **Generated strategies name proptest's items in full,** so a WIT type named `any`, `just`, or `strategy` doesn't collide with them.
  - **A type whose name the generated code already uses is refused,** with a message to rename it: `Bytes`, `Schema`, `Fold`, `Upcasters`, `WitResult`, `WitBool`, `WitString`, `Serialize`, `Deserialize`, and `AnyFact`, `AnyFolded`, `AnyQuery`, and `AnyOldFact`. That was chosen over qualifying every import in the generated Rust and TS, which would make every generated file harder to read for a handful of names.
  - `tests/fixtures/naming/naming.wit` covers each of these, and its generated code is compiled and checked against the keys TS and the validator use.
- **Slice 1, 2026-11-06: D81, the window protocol in WIT.** Three options were offered, and Autumn chose WIT:
  - **Chosen over hand-written types on each side kept in sync by a test,** which can use any shape but keeps two copies, the thing generating from WIT exists to avoid.
  - **Chosen over JSON-RPC 2.0 with hand-written parameters,** a standard shape, but still hand-written, and live queries need notifications on top of request and response anyway.
- **Slice 2, 2026-11-06: D88, the shell and windows reach a reactor through requests.** No decision had said how an `@` prompt, a permission answer, or a cancel gets to the agent. Three options were offered, and Autumn chose D45 requests:
  - **Chosen over facts the reactor hears,** which reuses D87's delivery, but gives no answer back and records a "please cancel" as if it had happened.
  - **Chosen over direct, unlogged messages,** the fastest, but lost on a restart, with no record of what you approved, and the prompt has to be logged anyway for a turn to survive one (A4.3).
- **Slice 2, 2026-11-09: a reply's type is its request's type plus `#reply`.** ADR 0018 had left it open. Three options were offered, and Autumn chose the suffix:
  - **Chosen over one shared `mozaic:core/replied` type** holding the request's type and the reply, which finds every reply with one filter and fits a failure the daemon reports, but the type no longer tells the payload's shape, its version would be the replying package's on a core type (against D47), and it needs a core package.
  - **Chosen over the request's own type with a new `kind` field on the envelope,** which keeps the name the WIT author wrote, but changes the envelope and the log's table, and every reader that filters by type would also have to filter by kind, or the agent would hear its own replies as prompts.
- **Slice 2, 2026-11-09: the daemon answers a request its reactor can't, as the request's `#reply` with a `failed` case.** Three options were offered, and Autumn chose the `failed` reply:
  - **Chosen over a separate `#failed` type,** which keeps `#reply` exactly the WIT `result`, but a request then ends in one of two types and every reader checks both.
  - **Chosen over telling only the window that asked,** which adds nothing to the log or the generated types, but history can't say why a prompt went nowhere, and after a restart an unanswered request looks the same whether the agent crashed or the daemon stopped.
- **Slice 2, 2026-11-09: a request's handler answers now or says how long it needs.** A reactor that kept running and never replied would leave its asker waiting. Four options were offered, and Autumn chose `Answer::Now` or `Answer::Later(within)`:
  - **Chosen over a deadline declared on each request in its WIT,** which shows the limit where the request is defined and needs no handler code, but fixes one number for every call (a test run's length varies by project), needs the generator's first doc-comment rule, and a forgotten reply still waits it out.
  - **Chosen over replying only during the handling call,** with results as facts, which removes waiting entirely and fits all three slice 2 requests, but a request couldn't return a result that takes time, which MCP tools built from requests (D44) need.
  - **Chosen over no deadline, with the window showing the wait and a Withdraw button,** which lets a person decide, but needs UI that the shell and tests can't use, and alone leaves a forgotten reply open in the log forever. It combines with the choice and can be revisited with the window UI.
- **Slice 2, 2026-11-09: a name that's a WIT keyword is shortened, not escaped.**
  > "in general, if something is a WIT keyword, just use a shortening instead of the %. Like %package make more sense if it were just pkg, and %stream would be better off as strm. I want this change applied throughout the codebase"
  - Mozaic's WIT now says `strm`, `typ`, `pkg`, `chr`, and `flgs` where it said `%stream`, `%type`, `%package`, `%char`, and `%flags`. JSON keys and tags follow the WIT names.
  - Two of them were stored. `mozaic:agent` 0.5.0 upcasts 0.4.0's `provider-wanted`, and `mozaic:terminal` 0.4.0 upcasts 0.3.0's `block-started` colors. Block output pages already in the content store keep `flags`, so the window reads either key. The files in `wit/history/` stay as published, and a history file now finds the old packages it uses there too.
  - The generator still accepts `%` names, since they're valid WIT and its naming fixture covers them. A lint that refuses them in Mozaic's own packages is on the backlog, waiting for Autumn's yes.
- **Release 1, 2026-11-13: each package's WIT and history live in its extension's folder.** `extensions/<name>/wit/<name>.wit` and `wit/history/` beside it, matching D53; the shared `wit/` keeps only `reactor`, `fold`, `ui`, and `window`. Inside the repo, build scripts find the packages a WIT file uses in the shared folder and every extension's `wit/` and `wit/history/` (`mozaic_witgen::repo_build_script`), and a build reruns only when its own folder or a package it uses changes. The generated bindings and built components came out byte-identical.
- **Release 1, 2026-11-13: a package can use another package's types.** A type `use`d from another package is imported from that package's generated code (`use mozaic_ui::{Block};` in Rust, `import { Block } from "./mozaic_ui"` in TypeScript, and its strategy from `mozaic_ui::strategies`) instead of being refused, so the extension depends on that package's crate the way a reactor already did for the facts it hears. A use is told from a local alias by the owning interface, not its name, so `interface section { use mozaic:ui/section.{row} }` works. The daemon resolves packages from Mozaic's shared `wit/` folder (`MOZAIC_WIT`, by default `wit/` beside the app) as well as from each extension's folder.
- **Release 1, 2026-11-16: `mozaic:common` holds types every extension can use.** The first is `content-ref`, which terminal, file, and agent each declared for themselves; they now `use mozaic:common/types@0.1.0.{content-ref}`, and the encoding is unchanged, so no version moved. Generated code re-exports a type it takes from another package (`pub use mozaic_common::{ContentRef};`, and `export { ContentRef }` in TypeScript), so `mozaic_terminal::ContentRef` and the app's imports keep working. `mozaic_reactor::content::{put, read}` stores and reads content with it, replacing two hand-written conversions. The duplicated `new-panel` enum and the settings units are candidates for the same package.
