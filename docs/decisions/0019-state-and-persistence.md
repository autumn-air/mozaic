# 0019 State and persistence

Status: accepted · Covers: D49, D77, D79, D87

## Context
ADR 0018 puts every event in one log. That leaves open whether the log is the source of truth or only a history beside stored state.

## Decision
- **D49:** **Event-sourced with snapshots.** The log is the source of truth. All state (blocks, chapters, badges, the inbox, workspaces, extension state) is folded from facts. Periodic snapshots per stream mean a restart loads the latest snapshot and folds only the events after it.
  - **Folds can't cause side effects.** Folds are a separate WIT world with no capability imports, so a fold can't spawn a process, touch the filesystem, or emit events. Replay calls folds only.
  - **Reactors** are handlers that do things (run commands, call git, emit events). They run only on live events, never during replay.
  - Requests are logged as history and never replayed (ADR 0018).
  - **Settled in M3 slice 0: a snapshot every N events, plus one on clean shutdown.** Each (stream, fold) pair is snapshotted after N of its events, with N starting at 500, and again when the daemon shuts down cleanly. For a stream that was loaded, a crash replays at most N events, and a clean restart replays none. A stream that wasn't loaded is never snapshotted, so when it's next read it replays every event since its last snapshot.
  - **Settled in M3 slice 0: the log's design (`mozaic-log`).**
    - **One `events` table** with the D45 envelope as columns (`seq`, `id`, `ts`, `stream`, `source`, `caused_by`, `type`, `version`, `payload`). `seq` is the global order, and an index on `(stream, seq)` serves each stream's replay.
    - **One snapshot per (stream, fold),** replaced each time it's written. A bad snapshot falls back to replaying from zero.
    - **A snapshot is stale when its `folds.wasm` hash changes** (as D57 says). The daemon hashes the component when it loads, and a mismatch rebuilds the state from the start of the log.
    - **`append` takes a parsed JSON value and writes the text itself,** so a guest's raw text never reaches the log (the duplicate-key case in ADR 0018). Stored payloads are canonical: the same event always gives the same bytes, with keys in alphabetical order.
    - **The log assigns `seq`, `id`, and `ts` on append and returns them,** and the bus delivers an event only after its write commits. A client never sees an event the log doesn't have. Every event waits for its commit, so append-to-delivery latency gets measured (slice 0).
    - **Consumers pull committed events from the log** (settled in the slice 0 audit). The writer signals each commit, and a consumer reads every row past the last `seq` it saw, in order, on its own read connection. The fold host does this first; windows and reactors follow the same shape. Live delivery is catch-up with a wake signal, so the two can't disagree, and a gap or a reorder can't happen. A slow consumer reads more rows on its next wake, so nothing queues. Building it needs a read across streams (`since(seq, types)`) and a wake signal.
      - **The wake signal is a hook on each commit** (settled in the slice 0 cleanup). The writer calls each registered hook right after a commit and before replying to the appenders. A hook only sends on a channel, and returning `false` unregisters it. The fold host's hook puts `Committed` on its own command queue, so its thread still waits on one queue, and a query sent after `append` returns is answered after the pull.
    - **One writer thread owns the write connection,** and each reading thread opens its own connection, which WAL allows. The writer commits everything queued in one transaction without waiting to fill a batch.
    - **Durability is WAL with `synchronous = FULL` and `fullfsync`,** so a committed event survives a power loss. A lone event waits about 3 ms for its commit. (Amended by D351: `fullfsync` now applies to checkpoints only, and the writer flushes the drive at most every 200 ms, so a committed event survives a crash and a kernel panic, and a power cut can lose at most the last 200 ms.)
    - **`append_all` commits several events from one caller in one transaction,** all or none. An emitter with a run of events pays for one drive flush instead of one per event.
    - **Schema changes use `PRAGMA user_version` and a hand-written list of migrations.** Pending migrations run in one transaction when the log opens, and a file from a newer build is refused. Migrations change tables, never stored events (D47). The `snapshots` table can always be dropped and rebuilt.
    - **Upcasting happens outside the log.** The log returns raw rows, and the daemon passes old versions through the owning extension's `upcast` export before anything else sees them. Two checks enforce that:
      - **Types:** folds and client delivery accept only `CurrentEvent`, which only the host makes, by upcasting a stored row (`read_current` and catch-up).
      - **A clippy ban:** `clippy.toml` lists the reader's raw-read methods under `disallowed-methods`. Each place that's allowed to read raw rows, like `read_current` and the inspector's raw view, carries `#[expect(clippy::disallowed_methods)]`, so every exception shows up in review and can't go stale.
    - **The health check is liveness only:** the writer answers a ping within a deadline and reports the last `seq` and commit time. `mozaicd` serves the endpoint (D76). An integrity scan (`PRAGMA quick_check`) runs only on request.
    - **The log lives in `~/Library/Application Support/Mozaic/`,** the macOS convention and the folder Electron uses for the app's data. `MOZAIC_DATA_DIR` overrides it, so tests and dev daemons can use their own directory. The log crate itself only takes a path.
  - **Settled in M3 slice 0: a fold keeps each stream's state inside its instance.** One instance per fold serves all of that fold's streams, and the host calls it by stream, alongside the `upcast` export:
    ```wit
    export apply: func(strm: string, event: string) -> result<_, string>;
    export query: func(strm: string, name: string, args: string) -> result<string, string>;
    export snapshot: func(strm: string) -> result<list<u8>, string>;
    export restore: func(strm: string, state: list<u8>) -> result<_, string>;
    export close: func(strm: string);
    export upcast: func(typ: string, version: string, payload: string) -> result<string, string>;
    ```
    `wit/fold.wit` is the world. A snapshot can refuse, which stops its stream like a refused event. Queries and upcasts pass JSON strings, typed by the generated code on each side.
    State crosses into the host only at snapshots and restores. When folds run is a separate choice, so the same world serves a fold that stays loaded and one that runs only when its state is read.
  - **Settled in M3 slice 0: state is read through typed queries.** An extension declares them in `interface queries`, beside `facts` and `requests` (ADR 0018), and its fold answers them for one stream:
    ```wit
    interface queries {
      session-busy: func() -> bool;
      last-blocks: func(count: u32) -> list<block>;
    }
    ```
    A query changes nothing, so it isn't an event and isn't logged. The fold's state and snapshot format stay private to the fold, and the queries are its contract.
  - **Settled in M3 slice 0: a fold loads on first read and unloads when idle.**
    - Nothing loads at startup. The first query for a (fold, stream) loads the fold if it isn't already loaded, restores that stream's snapshot, and applies the events since it, the same path a restart takes.
    - While a stream is loaded, its fold applies each new event as it commits. Events for streams that aren't loaded wait in the log.
    - A stream that hasn't been queried for the idle limit is snapshotted and closed. A fold with no loaded streams is dropped. The limit starts at 5 minutes, and tests drive it with a fake clock.
    - Loaded streams are also snapshotted every N events and on clean shutdown, as above.
  - **Settled in M3 slice 0: a fold sees one stream at a time.** State that spans streams, like the inbox or a workspace's badges, gets a stream of its own. A reactor reacts to the original facts and emits facts into that stream, linked by `caused_by`, and a fold folds that stream like any other.
  - **Settled in M3 slice 0: a fold lists the facts it folds in `interface folds`.**
    ```wit
    interface folds {
      use mozaic:terminal/facts.{block-started, block-exited};
    }
    ```
    Each handler gets the whole event: `Event<BlockStarted>` carries `seq`, `ts`, `id`, `caused_by`, `source`, and `stream` with the payload. The log stamps those once and stores them, so replays see the same values and folds still never read a clock.
    The host passes the fold only those types, and catching up reads and upcasts only them. The generated dispatch needs a handler for each listed type, or the fold doesn't compile. Facts from other packages will come in through `use`. For now the generator refuses them. Snapshots every N events count only listed types.
  - **D87 (slice 2): a reactor lists the facts it hears in `interface reacts`,** as a fold lists its facts in `interface folds`.
    ```wit
    interface reacts {
      use mozaic:terminal/facts.{cwd-changed};
      use facts.{agent-prompted, permission-answered};
    }
    ```
    The daemon delivers only those, from every stream, each as an `event` message in the reactor's inbox (D86), and the generator gives the reactor one typed handler per fact. Facts from other packages come in through `use`, so the generator's refusal of them is lifted for reactors: the agent hears the terminal's `cwd-changed` for D51's note. Changing what a reactor hears means rebuilding it.
    - **Built in slice 2:** the generator writes a `Reactor` trait with one handler per heard fact and one per request the package declares (D88), and a `react` function that routes an event to its handler, as `Fold` and `apply` do for folds. A foreign fact is named through the crate its package generates into (`mozaic_terminal::CwdChanged`). The catalog lists what a reactor hears. Folds still refuse other packages' facts, and so does any record that embeds another package's type.
  - **Settled in M3 slice 0: a failed event stops that stream in that fold** until a new `folds.wasm` loads.
    - An error from `apply` or a trap (a panic, running out of fuel, or hitting the memory cap alone) stops the stream at the event before. Its queries return `fold-failed { seq, reason }`, so readers, request checks included, handle a typed error.
    - A trap poisons the instance for every stream (P8), so the host drops it. The fold's other streams reload from their snapshots and the events after them on their next read.
    - A new `folds.wasm` rebuilds from the start of the log (D57), which clears the failure.
    - **A query that traps fails only that query** (settled in the slice 0 cleanup). Queries never change state, so the stream keeps working. Fuel makes a query deterministic, so the host remembers the failure by stream, query name, and arguments. It answers with the remembered failure without running the query again until the stream folds a new event or the fold changes.
  - **Settled in M3 slice 0: fuel alone limits a fold's work.** The host sets a fuel budget before every call. Fuel counts WebAssembly instructions, so a fold that runs out does so at the same point on every machine and every replay, and a stopped stream stops the same way after a restart. Folds get no epoch deadline: they have no imports to wait on, so fuel already counts all their work.
  - **Settled in M3 slice 0: fuel budgets are layered.** The budget in effect is the user's setting if there is one, else the extension's declaration in `mozaic.toml`, else the default.
    - **Defaults:** 100 million fuel per apply or query (about 10 ms on an M5 Pro) and 1 billion per snapshot or restore (about 100 ms). A snapshot that runs out stops the stream, like a failed apply. A restore that's refused or runs out falls back to replaying the stream from the start, like a bad snapshot.
    - **Declarations** are shown at install, like imports (D55). The user's setting can raise or lower any budget, so it can also cap an extension that asks for too much.
    - `fold-failed` and the inspector name the budget in effect and where it came from. The reason says which layer set it, for example "its budget of 1000 comes from your settings" (slice 1). When a stopped stream's budget changes, it retries from its last snapshot.
    - The default comes first. The declaration and the setting come with `mozaic.toml` loading and settings, since adding them breaks nothing.
  - **Settled in M3 slice 0: memory has a hard cap per fold and a soft cap for all folds.**
    - **Per fold:** an instance's memory cap is layered like fuel, 256 MB by default. One instance holds every loaded stream of its fold, so the cap is shared (settled in the slice 0 audit):
      - **Compaction:** when an instance passes 75% of its cap, the host snapshots its loaded streams one at a time and drops the instance. Each stream reloads from its fresh snapshot on its next read. This gives back the memory an instance never returns on its own. 75% is a starting guess, like N.
        - **At most once a minute per fold** (settled in the slice 0 cleanup). A fold that passes the mark again within a minute of compacting warns instead: the streams being read need a bigger budget.
      - **A call that hits the cap** drops the instance, and the call is retried on a fresh instance holding only its stream. That includes a snapshot taken while compacting. The stream stops with `fold-failed` only if it hits the cap alone, so the stop reproduces after a restart. The other streams rebuild from their snapshots on their next read.
      - **Loading past either line means something is wrong.**
        - **Warning:** a stream that passes the compaction mark while loading onto a fresh instance gets a warning. Compacting can't bring that instance under the mark, so the host doesn't try.
        - **Error:** a stream that hits the cap while loading alone stops with `fold-failed`.
        - Both are reported beside `FoldFailed`. How they show in the app belongs to slice 5 (attention).
    - **All folds:** when the loaded folds' memory (their instances plus compiled code) passes the global cap, the host snapshots and unloads the least recently used folds until the total is back under. Memory only comes back when an instance is dropped (P8), so whole folds unload, not single streams.
    - **Nothing fails for going over the global cap.** A fold read in the last minute isn't unloaded, so when the folds in use need more than the cap, the total stays over instead of reloading the same folds again and again.
    - The global cap is a setting, 512 MB to start.
  - **Settled in M3 slice 0: folds are compiled once and cached on disk.** Installing an extension, or a `mozaic ext link` rebuild, compiles `folds.wasm` once, off the fold thread, into `~/Library/Caches/Mozaic/folds/` (under `$MOZAIC_DATA_DIR` when that's set). A load maps the file with `deserialize_file`: 0.06–0.13 ms and 0.13–0.39 MB per fold in P7.
    - The cache key is the component's hash plus the wasmtime version and engine settings, so an upgrade or a settings change misses the cache and recompiles.
    - A `.cwasm` is native code that wasmtime trusts, so the daemon only loads files it wrote, and checks each file's hash before loading it.
    - **The check and the load read the file separately** (accepted in the slice 0 cleanup). Loading the bytes that were checked would lose `deserialize_file`'s copy-on-write mapping, and instantiation ran past a 1,000-fuel budget it fit in before. Anyone who can write to the cache can already change the app. Each write goes through its own temporary file, so racing installs can't mix two files.
    - `mozaicd` picks the cache and log locations (slice 1). The crates take paths from their caller.
- **D77 (slice 0 audit):** **A content store for large write-once data. Any other data belongs to the extension that keeps it.**
  - **The content store** keeps bytes by their hash, written once and never changed. A fact holds a `content-ref` to them, and a fold keeps only the reference. Readers fetch a range on demand, and the daemon caches recently read content.
    ```wit
    interface content {   // core and reactors write; folds only keep refs
      put: func(bytes: list<u8>, kind: string) -> content-ref;
      read: func(ref: content-ref, offset: u64, len: u64) -> result<list<u8>, gone>;
    }
    ```
  - **Retention is per kind and tunable,** layered like fuel budgets: the default, then the extension's declaration, then the user's setting. Content past its retention reads as `gone`, so a rewind shows "output trimmed".
  - **Block output is its first user.** The PTY reader stores a finished block's output, `block-finished` carries the reference, and opening a block reads the lines it shows. Collapsed blocks load no output. A `clear` starts a new session and deletes nothing; the old session's output follows the same retention as any other.
  - **Write-once keeps replay honest.** A fact names exact bytes, so a rewind sees what was there then, or `gone`.
  - **Settled in slice 2: reactors put content through `put-content(kind, bytes)`,** and the daemon names the kind after the reactor's package (`mozaic:agent/tool-output`), so retention can be set per extension. The agent is its first user, for tool input and output.
  - **Settled in slice 2: reactors read content through `read-content(content-ref)`** (D104), which refreshes its age like a window's read and answers an error once the content is gone. The agent is its first user, for a piped command's output.
  - **Extensions own the rest of their data.** Folds give state folded from facts, and the content store keeps large write-once data. An extension that needs anything else (an index, a cache, a database of its own) keeps it with its own capabilities (ADR 0003's full power), however it wants to optimize it. Mozaic doesn't replay, rewind, or trim that data.
  - **On disk: a second SQLite file, `content.sqlite`, next to the log, with its own writer thread** (settled in slice 1). One `content` table holds the hash, kind, bytes, size, and time stored. Readers fetch ranges with SQLite's incremental blob reads, so a large output is never loaded whole. Its durability is lighter than the log's: output lost in a power cut reads as `gone`. Retention is a SQL delete, and incremental vacuum gives the space back.
  - **Content whose event never committed** is left until retention ages it out. It's written before the event that names it, so a crash in between can leave one unreferenced row.
  - **Block output keeps for 30 days from when it was last opened, up to 2 GB in all** (settled in slice 1). Opening a block's output in a window refreshes its expiry; background reads by extensions don't. Over the size limit, the output opened least recently goes first. The `content` table records when each row was last read, updated at most once an hour.
    ```toml
    [retention.block-output]
    max-age = "30d"   # since it was last opened
    max-size = "2GB"
    ```
- **D79 (slice 1):** **Windows read state through live queries.** A window subscribes to a query on a stream, such as the last 50 blocks of a terminal. The daemon answers right away, then reruns the stream's watched queries after each event its fold applies, and pushes an answer only when it changed. Windows hold no fold logic; they render answers. The same subscription serves a second window, the CLI, and MCP later.
  ```ts
  const blocks = yield* daemon.watch(Terminal.queries.lastBlocks, { stream, args: { count: 50 } })
  ```
  - A changed answer is sent whole. Diffs can come later if an answer grows large.

## Consequences
- Rewind a chapter, undo, and time travel in the bus inspector come almost free.
- Snapshots are versioned like events. When a fold changes, its snapshot is rebuilt from the log.
- An extension that needs state folded from facts ships a fold. Large write-once data goes in the content store, and anything else is the extension's own to keep (D77).
- **A view across streams needs a reactor as well as a fold.** Each fact it copies is a second event and a second commit, about 3 ms more before the view sees it. Reactors never replay, so a newly installed view starts empty, and a change to what it counts applies only to new facts.
- **The log only grows.** Nothing deletes events, and snapshots bound replay, not size. Open:
  - **Retention.** A changed fold rebuilds from the start of the log, so trimming old events from a live stream would leave it nothing to rebuild from. Options that keep rebuilds working: delete a closed stream's events and snapshot together, or archive old events to separate files that replay can still read.
  - **Integrity checks beyond on-demand.** One idea to explore is a background check that runs every so often.

## Options considered
- **State tables + event history:** SQLite tables as the truth, each change written with its event in one transaction. No replay, but rewind and undo would need explicit design.

## Feedback log
- **M1 interview, 2026-11-03.** Replay was questioned first:
  > "the idea of replaying terminal commands, etc. sounds terrifying to me. Not to mention, wouldn't this take a lot of time?"

  After seeing that replay folds facts and never re-runs commands, and that snapshots bound restart time, event sourcing was chosen.
- **M3 slice 0, 2026-11-04: snapshot every N events, plus clean shutdown.** Chosen over two options:
  - **By fold work (fuel):** it bounds restart CPU directly, but snapshot points shift whenever a fold changes, which makes them harder to predict and test.
  - **Shutdown and idle only:** it writes the fewest snapshots, but replay after a crash has no upper bound, and a stream that's never idle never gets one.
  - A count keeps snapshot points predictable, so D69's "snapshot + tail = full replay" property can force one at any N. The cost is that N is a guess about event cost. Each snapshot serializes the whole state, so N stays large.
- **M3 slice 0, 2026-11-04: the log's design, chosen one question at a time.**
  - **Events table:** envelope as columns with a global `seq`. Chosen over the whole envelope in one JSON column, which would need expression indexes and lose column types, and over a table per stream, which loses the order across streams that `caused_by` needs.
  - **Snapshots kept:** only the latest per (stream, fold). Chosen over keeping every snapshot, which would speed up rewinds but grows by a full copy of the state each time, and over keeping the latest few, which bounds storage but prunes on every write.
  - **Snapshot staleness:** a hash of `folds.wasm`, as D57 already says. Chosen over a state version bumped by hand, which would keep snapshots across rebuilds that change nothing, but leaves the state silently wrong when someone forgets the bump.
  - **Log growth raised:** "is the log something that will ALWAYS expand?" Yes, as decided. Retention and block-output storage were added under Consequences as open questions, and neither blocks slice 0.
  - **Payloads:** `append` takes a parsed value. Chosen over taking the text as given, which would let a duplicate key through, and over a validator-only `Valid` type, which the compiler would enforce but which would make `mozaic-log` depend on the generator. Validation stays the daemon's job.
  - **Who stamps events:** the log, on append, with delivery after the commit. Chosen over the bus stamping `id` and `ts` and delivering without waiting, which is faster but lets a window show an event a crash then loses, and over guests assigning ids, which can't be trusted. Autumn asked for performance tests on how much waiting for the commit costs.
  - **Threads:** one writer thread plus a read connection per reading thread. Chosen over one thread for reads and writes, where a long replay would hold up every append, and over a shared pool, where writers contend for SQLite's lock and their order depends on who gets it.
  - **Schema changes:** `user_version` and a list in code. Chosen over `rusqlite_migration`, the same approach as a dependency that's tied to rusqlite's versions, and over `refinery`, which adds a history table and multi-database support that one local file doesn't need.
  - **Upcasting:** outside the log, in the daemon. Chosen over the log calling an upcaster on every read, where extension code could fail a read, and over storing upcast copies, which doubles storage and goes stale. Autumn asked whether one daemon function could be enforced as the only way in, and chose two checks together: a `CurrentEvent` type only `upcast` can create, and a clippy `disallowed-methods` ban on raw reads, with an `#[expect]` at each allowed place.
  - **Health check:** liveness on every call, with an integrity scan only on request. Chosen over a scan at every startup, which slows restarts as the log grows, and over a scan on every call. Autumn wants to explore other integrity checks later, such as a periodic background check, so it's listed under Consequences as open.
  - **File location:** `~/Library/Application Support/Mozaic/`. Chosen over `~/.local/share/mozaic/`, which pairs with `~/.config/mozaic/` (D54) but isn't the macOS convention, over `~/.config/mozaic/`, which would put a growing database next to config, and over deciding in slice 1.
  - **Location override:** the env var `MOZAIC_DATA_DIR`. Chosen over a `--data-dir` flag, which every launcher would have to pass along, over a config setting, which just moves the problem to the config directory, over a flag plus env var with a separate default for dev builds, and over named profiles. Child processes inherit the env var, and apps opened from Finder or the Dock don't see shell exports.
  - **Durability:** `synchronous = NORMAL` to start, to be revisited when the performance test reports. Chosen over starting with `FULL` + `fullfsync`, which survives a power loss but adds milliseconds before each lone event is delivered, over plain `FULL`, which on macOS costs time without guaranteeing anything, and over a setting.
- **M3 slice 0, 2026-11-04: `mozaic-log` is built, and the commit wait is measured.** `cargo run --release -p mozaic-log --example commit_wait` times each `append` from the call to its committed reply, on an Apple M5 Pro SSD. Autumn asked for more scenarios after the first run: one emitter sending many events in a row, more emitters, larger payloads, and a sustained rate.

  | Scenario | `NORMAL` p50 / p99 / max | `FULL` + `fullfsync` p50 / p99 / max | `fullfsync` total |
  |---|---|---|---|
  | One emitter, 200 in a row | 23 µs / 58 µs / 0.1 ms | 3.0 ms / 4.9 ms / 6.9 ms | 658 ms |
  | One emitter, `append_all` of 50, 20 calls (per call) | 109 µs / 125 µs / 0.1 ms | 3.1 ms / 4.1 ms / 4.9 ms | 69 ms for 1,000 |
  | 8 emitters × 100 | 63 µs / 129 µs / 0.8 ms | 7.1 ms / 10.2 ms / 14.9 ms | 724 ms |
  | 64 emitters × 20 | 269 µs / 414 µs / 0.4 ms | 3.9 ms / 6.9 ms / 7.0 ms | 81 ms |
  | One emitter, 200 in a row, 16 KB payloads | 42 µs / 89 µs / 2.6 ms | 3.0 ms / 7.0 ms / 9.1 ms | 675 ms |
  | One emitter while a reader replays 5,000 | 26 µs / 0.9 ms / 1.4 ms | 3.0 ms / 6.1 ms / 7.3 ms | 624 ms |
  | Sustained 200/s for 60 s, 2 KB payloads | 41 µs / 429 µs / 2.4 ms | 3.6 ms / 6.0 ms / 14.5 ms | — |

  - **Plain `FULL` lands within a few tens of microseconds of `NORMAL`,** because macOS's `fsync` doesn't flush the drive. It buys no power-loss safety.
  - **With `fullfsync`, the drive flush dominates.** A 16 KB payload costs the same as a small one.
  - **One emitter sending events in a row is the costly case:** about 3.3 ms each, so 50 startup registrations would take about 165 ms. Many emitters at once batch well: 1,280 events committed in 81 ms.
  - **The sustained run shows WAL checkpoint spikes:** the worst sample was 2.4 ms at `NORMAL` and 14.5 ms with `fullfsync`.
  - `Log::open_with` takes a `Durability` so the measurement can compare all three. It isn't a user setting.
- **M3 slice 0, 2026-11-04: durability revisited with the numbers, `fullfsync` plus `append_all`.** Chosen over keeping `NORMAL`, which is the fastest but can lose the last few seconds to a power loss, and over `fullfsync` alone, which leaves a run of events from one emitter at about 3.3 ms each. `append_all` also makes related events atomic. `Log::open` now uses `fullfsync`. The rerun added the `append_all` row above: 50 events from one emitter commit in about 3.1 ms, against about 155 ms one at a time.
- **M3 slice 0, 2026-11-05: the fold world keeps state inside the instance, keyed by stream.** Autumn wants 100 or more extensions, some big and some tiny, with no bloat for the small ones, and will trade speed and memory where folds aren't on the app's critical path. P7 measured the options first (`spike-m2.md`).
  - **Chosen over a pure batch `fold(state, events) -> state`,** which keeps guests stateless but decodes and re-encodes the whole state on every read: 0.04–3.8 ms per read in P7, growing with the state. Badges, the inbox, request checks like `session-busy`, and the contribution registry read state after nearly every event, so they'd pay that each time.
  - **Chosen over an instance per stream,** which P7 ruled out at 73–108 KB per instance, against 0.1–0.5 KB per stream inside a shared one.
  - Autumn asked why folds have to run on every live event. They don't: this world allows folding live, folding on read, or a mix.
  - **Correction after choosing:** keeping state inside makes applying an event cheap (0.6 µs), not reading. This world reads state only through `snapshot`, which encodes all of it. So how state is read comes next, then when folds run.
- **M3 slice 0, 2026-11-05: state is read through typed queries.** P8 measured the three options first (`spike-m2.md`), and Autumn asked for the pros and cons again with the numbers in mind.
  - **Chosen over reading the whole state through `snapshot`,** which needs nothing new but costs 0.4 ms per read at 1,000 blocks and 3.2–3.5 ms at 10,000. That holds up the fold thread for as long, and the state's shape becomes a public contract.
  - **Chosen over a view returned by each apply,** which reads in 0.05 µs but adds 0.3–0.4 µs to every apply whether anyone reads it or not. It can't take arguments, and it goes stale while its fold isn't running.
  - Queries answered in 0.6–6 µs at every state size, added nothing to apply, and added 18–33 KB of compiled code per extension. A cached view can still be built on top later, by re-running a watched query after each event.
  - **Correction after choosing:** windows were said to keep attaching with the whole snapshot. With the state private, what a window gets at attach is open (Consequences).
- **M3 slice 0, 2026-11-05: folds load on first read and unload when idle.** P7 first measured precompiled `.cwasm` loading, since it sets the cost of keeping folds loaded: 0.20–0.48 MB per extension with one live instance, about 20–50 MB for 100.
  - **Chosen over always loaded,** which answers every query in 0.6–6 µs with one code path. But its memory grows with installed extensions rather than used ones, every stream's state stays in memory, and startup restores every stream of every fold: about 0.2–4 s for 100 folds with 20 streams each.
  - **Chosen over loading only for each read,** where an unread extension costs nothing but every query pays 0.2–6 ms to load, restore, and catch up, about 1,000 times slower. Badges and `session-busy` would pay that on every read.
  - The first read after an unload pays the same 0.2–6 ms. Each unload writes a snapshot, and unloads that happen together share one commit.
- **M3 slice 0, 2026-11-05: a fold sees one stream at a time,** and state across streams comes from facts a reactor emits into a stream of its own. Autumn chose it over the recommendation:
  - **One state across all streams** (recommended) would build the inbox straight from the original facts and rebuild it from the whole log when it's installed or changed. It needs a second index for catching up across streams, and the D69 properties would cover two kinds of fold.
  - **A key the fold chooses per event** is the most general, but the host would call every fold on every event to learn the key, which undoes unloading idle folds.
- **M3 slice 0, 2026-11-05: a fold lists the facts it folds in `interface folds`.**
  - **Chosen over passing every event in the stream,** where every loaded fold pays about 1 µs per ignored event (estimated from P8), catching up reads and upcasts every event, and upcasting an ignored event can load another extension just to throw it away.
  - **Chosen over a `handles` export called at load,** which filters as well, but nothing checks the list against the handlers, and tooling would have to load every fold to see it.
- **M3 slice 0, 2026-11-05: a fold's handler gets the whole event, not just the payload.** Chosen over the payload alone, which is simpler but leaves a fold no way to know when something happened, or which event caused it, unless every emitter copies `ts` or `id` into its payloads.
- **M3 slice 0, 2026-11-05: a failed event stops that stream in that fold.** P8 first checked that a trap poisons the shared instance for every stream.
  - **Chosen over skipping the event,** which keeps the view working but serves state that's wrong in ways nobody can see, has to remember the skip or pay for a rebuild on every replay, and hides what D69's totality property is meant to catch.
  - **Chosen over stopping the whole fold,** which is the simplest, but one bad event in one session would take down the extension's views in every session.
- **M3 slice 0, 2026-11-05: fuel alone limits a fold's work.** P8 measured the options first: fuel and an epoch deadline each cost about 20% on heavy work, and both together about 35%. Autumn asked what fuel is: a counter of WebAssembly instructions, with about 10 million to 1 ms of heavy work on an M5 Pro.
  - **Chosen over an epoch deadline,** which measures real time and is slightly cheaper per apply, but a busy or throttled machine can fail an event that passed before, so a stopped stream couldn't be reproduced.
  - **Chosen over both,** which costs the most and adds a backstop that guards nothing here, since folds have no imports. Epoch deadlines stay a question for reactors, which wait on imports.
- **M3 slice 0, 2026-11-05: fuel budgets are layered: the user's setting, then the extension's declaration, then the default.** Three options were offered on their own: a fixed default for everyone, a budget the extension declares, and a setting the user raises. Autumn asked: "why cant we just do all of these? like, there's a fixed default, the extension can declare a bigger budget, but ultimately, the user can change it later in settings." Each layer covers the one below it. The setting also caps a declaration, which was the declared budget's main risk.
  - **Correction:** the setting was first said to cost determinism. It doesn't on one machine, since replays there use the same setting. Only two machines with different settings can fold differently, as with any setting.
- **M3 slice 0, 2026-11-05: a hard memory cap per fold, plus a soft cap for all folds.** P8 first measured that a fold's memory never shrinks until its instance is dropped. The options were no cap, a cap per fold layered like fuel (recommended), and one total budget enforced by unloading. Autumn chose the per-fold cap plus a soft total:
  > "b, but enforce a "global memory cap", where, if the memory is exceeded, it unloads more least-used extensions until the memory is within range. nothing fails if it exceeds the memory, but mozaic will try to keep a balance between high memory and high performance"
  - Added in recording it: a fold read in the last minute isn't unloaded, so a working set bigger than the cap doesn't keep reloading. The 512 MB starting value is a guess, like N and the idle limit.
- **M3 slice 0, 2026-11-05: folds are compiled once at install and cached on disk.** P7 measured loading a precompiled `.cwasm` first.
  - **Chosen over compiling at each load,** which needs no files but costs 4–21 ms per load on the fold thread and about three times the memory, and idle unloading makes loads frequent.
  - **Chosen over extensions shipping their own `.cwasm`,** which breaks with every wasmtime update and runs the author's native code outside the sandbox, skipping the zero-import check.
- **Slice 0 audit, 2026-11-05: consumers pull committed events from the log.** The audit found the fold host trusting whoever appends to deliver each row. Two appenders could deliver seq 11 before seq 10, and the host dropped 10. A live upcast that failed skipped its event, where catch-up stopped the stream. Three options were offered, and Autumn chose pulling:
  - **Chosen over the appender delivering through a sequencer,** which leaves `mozaic-log` alone but makes every appender remember to deliver. It also adds a second ordering mechanism beside the writer's, and keeps live and catch-up as two code paths.
  - **Chosen over the writer broadcasting committed rows,** which is ordered and needs no extra reads. But the writer would need a policy for slow subscribers: a bounded channel stalls every append, and an unbounded one grows memory. A stream that loads or a window that attaches still catches up from the log, so there are still two paths.
  - **The cost:** one extra read per wake, estimated at tens of microseconds next to the ~3 ms commit. It isn't measured yet.
- **Slice 0 audit, 2026-11-05: compaction at 75% of a fold's memory cap, a retry alone at the cap, and a warning or error when loading crosses either line.** The audit found that a stream was stopped for a memory cap its whole fold shares. On a fresh host the same stream answered fine, which broke the promise that a stop reproduces after a restart. Three options were offered: retry alone (recommended), stop the whole fold, or retry alone plus compacting before the cap. Autumn chose compacting:
  > "c. I would love if we baked in a warning or an error of some kind, where if LOADING a fold pushes it over the memory limit, than something is going wrong"

  - Recorded as two levels: crossing the compaction mark while loading onto a fresh instance is a warning, and hitting the cap while loading alone is an error. Without the warning, a stream already over the mark would be compacted again after every load.
  - **Chosen over retrying alone without compaction,** which stops only streams that are too big on their own, but rebuilds again and again when the streams read together need more than the cap.
  - **Chosen over stopping the whole fold,** which is simplest, but one oversized stream would stop every terminal's blocks, and it still wouldn't reproduce after a restart.
  - **The risk:** P8 measured a 2.5× peak while snapshotting, so compacting near the cap can hit it. That's why compaction snapshots one stream at a time, and a snapshot that hits the cap is retried alone like any other call.
  - This settles "compacting a fold that's in use", which was open under Consequences.
- **Slice 0 audit, 2026-11-05: D77, a content store, and extensions own the rest of their data.** Where block output lives was open for slice 1. The spike put every output line inside `block-finished`. Three options were offered: output inside the event, a separate store the event references (recommended), or output as its own events. Before choosing, Autumn asked what blocks are:
  > "are blocks... tied to a specific terminal? like there's a lot of design that i dont feel a part of here. like... I dont need to know every terminals output all the time, and if I *clear* something, I don't need it to be saved."

  Then about state:
  > "I want some retention that is tunable for the blocks. another bigger question: are extensions reponsible for maintaining ALL of its state in memory at once? I could imagine that if there are a lot of saved terminals, that they just get written to disk, and the extension is responsible for maintaining its own data. requested terminal output would read from it (or keep a handful in memory). hell, maybe even it lazy loads a terminal output, there's so many options here"

  State was already loaded per stream on first read. But opening a terminal loads all of that stream's state, so output in the fold would load every line a terminal ever printed. Output as core data read on demand was offered against a storage capability for extensions. Autumn asked for something shared:
  > "any way of having some sort of mozaic data core or something? storing and maintaining data is going to be very similar across a lot of stuff. thoughts?"

  A data core was offered: the log, snapshots, a content store, and one retention engine over all three (recommended). It was offered against the same core plus a store that extensions change in place, and against an output-only store. Autumn chose less:
  > "i like just doing a content store, and giving the rest of any data handling to the responsbility of the extensions themselves. I dont want to restrict extensions on whatever data optimization they need to do"

  - This replaces "an extension that needs state ships a fold; it doesn't get a separate key-value store." Folds stay pure, because replay depends on that, but they're no longer the only place an extension keeps data.
  - Retention of events, the log's own open question, is unchanged.
- **Slice 0 cleanup, 2026-11-05: the log signals each commit through a hook.** The fold host's thread waits on its command queue, and with pulling it also has to wake on commits. Two options were offered, and Autumn chose the hook:
  - **Chosen over the host checking the log's committed seq on a timer,** which keeps the log unaware of consumers. But live updates would trail by up to the timer interval (20 ms was offered), and the thread would wake 50 times a second when idle. A condition variable doesn't help: the host would still wait on its queue and the condition at once.
  - **The rule hooks follow:** a hook runs on the writer thread, so one that blocks stalls every append. Hooks only send on a channel, and a test holds them to it.
- **Slice 0 cleanup, 2026-11-05: a fold compacts at most once a minute, and warns when it passes the mark again sooner.** Recording the compaction decision missed a loop. If the streams being read need more than 75% of the cap together, every pair of reads compacts again. Two terminals at 40% each would snapshot and reload on every alternation. Three options were offered, and Autumn chose the limit:
  - **Chosen over compacting again only once memory passes where it settled plus a margin,** which adapts to the working set. But it's harder to test, the margin is one more guess, and it needs to know when a reload has settled.
  - **Chosen over dropping compaction for the warning alone,** which is simplest. But a fold that's always being read, like the terminals' blocks, would never give back memory from streams nobody reads anymore.
  - Within the minute, memory can still climb to the cap. Then the cap's rule applies: retry alone, and stop only a stream that's too big on its own.
- **Slice 0 cleanup, 2026-11-05: a query that traps fails only that query, and the failure is remembered until the stream changes.** The audit found that a trapping query dropped the fold's instance and answered "failed". Asking again rebuilt every stream and trapped again, so a badge polling a broken query would rebuild the fold on every poll. Three options were offered, and Autumn chose remembering:
  - **Chosen over stopping the stream like a failed event,** which is one rule for both. But one bad query would stop every query on that stream, including the terminal's busy check, though the state is fine.
  - **Chosen over keeping the rebuild,** which needs no code but keeps the loop.
  - The cost is one small map per fold. A caller that keeps changing its arguments still rebuilds the instance each time.
- **Slice 0 cleanup, 2026-11-06: decisions the code had made without a record.** The audit found these in the code. They're recorded as they are, and none changes behavior.
  - **`caused_by` is a foreign key,** so a cause has to be in the same log before the event it caused. Retention will have to delete causes after the events that name them.
  - **The engine canonicalizes NaNs and makes relaxed SIMD deterministic.** With fuel, that's what makes a fold give the same result on every machine.
  - **The global memory cap is checked on the tick,** so a load can stay over it for up to a minute.
  - **Installing a changed spec replaces the fold's record.** That clears every stream's failure and drops loaded streams without snapshotting them, and they reload from their last snapshots.
  - **`close`, `upcast`, and instantiating use the per-call budget** (100 million fuel).
  - **The host keeps one fold per WIT package,** keyed by the package name.
  - **Fold guests get a 64 KiB stack,** set when they're built, which limits how deep a fold can recurse before it traps.
  - **Timestamps never go backwards.** After the clock steps back, `ts` repeats the last value, and ids keep increasing.
  - **The health check reports a last commit time of 0 after the log reopens,** until the first new commit.
  - **The tick's interval comes from the caller** of `FoldHost::spawn`. `mozaicd` will pass one minute.
- **Slice 1, 2026-11-06: D79, windows read state through live queries.** What a window gets when it attaches was open: D45 said a snapshot at N and then the events, but D49 made fold state private. In the spike, the window got the fold's whole state and applied each new event with its own TypeScript, a shortcut that put the rules in two places. Four options were offered, and Autumn chose live queries:
  - **Chosen over answers at attach plus raw events the window applies,** which sends the least after attach, but keeps every fold's rules in Rust and TS, where they drift.
  - **Chosen over running the same `folds.wasm` in the window,** which needs a component runtime in the renderer, makes the snapshot format public against D49, and refolds in every window.
  - **Chosen over the daemon saying "stream changed" and the window asking again,** which needs no subscription table, but costs a round trip per change per query, even when nothing a window shows changed.
- **Slice 1, 2026-11-06: the content store is a second SQLite file.** Three options were offered, and Autumn chose a separate `content.sqlite` with its own writer:
  - **Chosen over one file per hash plus an index,** which makes big outputs plain files that free disk at once, but keeps two things consistent and makes thousands of tiny files for short outputs.
  - **Chosen over a table in the log's own file,** which commits content and its event together, but sends big outputs through the log's single writer and its ~3 ms flushes, and mixes output retention into the log file.
- **Slice 1, 2026-11-06: block output keeps 30 days from when it was last opened, up to 2 GB, and a clear deletes nothing.** Three default sets were offered: 7 days and 1 GB, 30 days and 2 GB (recommended), and 90 days and 5 GB, each deleting a session's output on `clear`. Autumn chose 30 days and 2 GB, and changed two things:
  > "b. why dont we refresh the date that it should be removed when the user accesses those blocks through Mozaic? I think a clear should start a new terminal session as opposed to just deleting the blocks immediately"
  - The expiry counts from the last time a window opened the output. Background reads by extensions don't refresh it, so an indexer can't keep everything forever. Over the size limit, the output opened least recently goes first.
  - `clear` starts a new session, as ADR 0012 says, and the old session's output stays under normal retention. This replaces the earlier note that a clear could delete output.
- **Slice 2, 2026-11-06: D87, a reactor lists the facts it hears in `interface reacts`.** No decision had said which events reach a reactor. Three options were offered, and Autumn chose declaring them in WIT:
  - **Chosen over every event, filtered inside the reactor,** which needs no declarations, but wakes every reactor for every event, arrives untyped, and can't show what an extension listens to.
  - **Chosen over subscribing at run time,** which can follow one terminal only while it matters, but is untyped, is known only once the reactor runs, and misses events that arrive before it subscribes.
