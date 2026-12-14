# Why Mozaic is built this way

The big decisions behind Mozaic, one page. [Vision](vision.md) says what Mozaic is for; this page says what was chosen and why. The longer history of each choice is kept by the maintainer outside this repository.

## 1. Everything beyond windows and shells is an extension

The core holds windows, runs shells, and hosts extensions. The terminal stream, the canvas, the agent's UI, git, and the command palette's contents are all extensions that use the same extension points a newcomer gets. This is what lets you read how a feature works, change it, and build your own. Opinions that might change live in extensions, not the core.

## 2. The agent is an extension too

The agent isn't part of the core. A rich agent UI is built on the same API as everything else, so it can be changed or replaced. Claude Code is the only agent supported for now, through an adapter, and the docs say "agent" wherever they can.

## 3. Layout is an extension

Tiling, fixed sidebars, an infinite canvas, and floating overlays are all reasonable, and which one suits you is a taste. The core says only that a region hosts panels. The canvas is the default layout, and another one can replace it.

## 4. A daemon owns the state; the window only draws it

`mozaicd`, a Rust daemon, owns every shell, terminal grid, agent session, workspace, and the event log. It keeps running when the window closes, so shells survive a restart of the window or an update. The window is Electron with React: it draws what the daemon streams and sends back what you ask for. It owns no state the daemon can't rebuild. They talk over a Unix socket only you can open, with no port and no token.

## 5. Extensions are WebAssembly components

Backend extensions are WebAssembly components run by wasmtime. A crash in one doesn't take down the daemon, and one can be rebuilt and reloaded while Mozaic runs. Extensions are reviewed, not sandboxed: they are granted file, network, and process access to do real work, so [the threat model](threat-model.md) says plainly what that means for you.

## 6. One interface definition describes everything

Events, requests, the shapes extensions draw with, and the tools your agent can call are all written once, in WIT files under `wit/`. Rust, the TypeScript in the window, and the test generators are made from them, so the pieces can't drift apart. Because extensions add facts that others read, shapes only grow: a change that breaks a shape needs a version bump and an upcaster so old records still read.

## 7. State is a log of facts, folded

Everything that happened is appended to one event log, and all state is folded from it: workspaces, panels, inbox items, extension data. Snapshots keep a restart fast. Folds are pure, with no way to touch the outside world, so replaying history is always safe. Reactors are the part that does things, and they run only on live events, never on replay.

## 8. Terminals are emulated in the daemon

The daemon parses each shell's output with a Rust terminal engine and keeps the grid, the scrollback, and where each command began and ended, using shell integration. That is what lets the window show commands as blocks and your agent read a command's output, instead of drawing a raw character stream.

## 9. Your own changes are the road to everyone's

You tune your own copy of an extension, usually by asking your agent. A change that proves itself can be sent upstream, and a change that is only a preference becomes a setting with today's default unchanged. So changes are additive: settings and requests aren't removed or renamed, and one extension with a setting beats two extensions.

## 10. Tests start from properties, and the real system is checked too

Folds get properties generated from the interface definitions, and every capability an extension uses can be faked, so most tests are fast and isolated. A slower tier loads the built extensions in a real daemon, because most past bugs were assumptions that typechecked. The full suite runs when you push; each commit runs only what its change needs.

## 11. macOS only, for now

Mozaic is built for one platform first, so it can follow the Mac's own conventions instead of settling for a lowest common denominator.
