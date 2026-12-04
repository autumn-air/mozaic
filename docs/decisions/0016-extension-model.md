# 0016 Extension model

Status: accepted · Covers: D41, D42, D119, D138

## Context
ADR 0003 makes nearly everything an extension, with real power. The agenda asks what an extension is made of and where it runs.

## Decision
- **D41:** **Backend extensions are WASM components** hosted by the daemon (wasmtime, component model). "Full power" from ADR 0003 means the host grants filesystem, network, and process-spawn imports. WASM still gives crash isolation and hot reload.
- **D42:** **Frontend extensions are hybrid.**
  - WASM extensions contribute declarative UI (commands, menu items, badges, simple block layouts) as typed data that the frontend renders. **Since D117 (slice 3)** the first of these is a sidebar section, drawn from `mozaic:ui` blocks.
  - TS/Effect bundles are the escape hatch for custom panels and block renderers.
  - One extension can ship both: `backend.wasm` plus an optional `frontend.js`.
- **D119 (slice 3):** **Panel types are open: a panel's kind names the extension that provides it.** `mozaic:workspace` 0.2.0 stores `kind` as a string (`mozaic:terminal`), and panels logged under 0.1.0's `terminal` are upcast to it. Each panel type is its own extension with its own WIT package. The window draws a panel through a registry keyed by kind: its name, its body, an optional hint, whether it's busy, and how to end it. For now the registry's entries ship in the app. They move to each extension's `frontend.js` once that runtime exists (D56), without the stored shape changing. A kind nothing installed draws shows "No installed extension draws … panels" instead of failing.

- **D138 (slice 3):** **Functionality goes on top of the extension that already does that job, not beside it.** Mozaic is a thin shell that lets people connect the functionality they want. When an extension already owns a job, a new capability for that job is contributed to it, through the extension point it offers or a change to it, so everyone gets it. For example, a new agent driver joins the agent extension as a provider (the way `mozaic:claude` does), rather than becoming a second agent extension.
  - **What each person wants differently becomes a setting** on the shared extension, not a fork of it ("settings settings settings", D127).
  - **For extension authors:** before starting a new extension, look for the one that owns the job. If it lacks the hook you need, adding that hook to it is the work. A new extension is for a job no extension owns yet.
  - **For Mozaic's own extensions:** each one offers extension points for the jobs others will want to add to: providers, settings, queries other extensions read, and the sections and buttons of D117.

## Consequences
- The declarative UI vocabulary is part of the typed contract and needs its own versioning.
- Two UI paths to maintain. The rich agent UI will almost certainly use the TS path; the declarative path has to stay small.
- Extension state belongs in the event log, so reloading a component loses nothing.

## Options considered
- **TS UI + WASM backend only:** full expressiveness, but even a one-item menu needs a JS bundle.
- **WASM only, declarative UI:** one language, but the agent UI would hit its ceiling.

## Feedback log
- **M1 interview, 2026-11-03.** Hybrid chosen.
- **Slice 3, 2026-11-10: D119, how panel types plug in.**
  > "How are you doing these as extensions, and are you making sure that things are extendable/integratable?"
  - Answered honestly first: workspaces and the canvas were real extensions, but panel kinds were a closed enum in the workspace WIT, and every panel's screen was built into the app. Three options were offered: open the kinds and keep the screens in the app for now, build the `frontend.js` runtime first, or keep a fixed list. Autumn chose opening the kinds ("a").
  - **Chosen over building `frontend.js` first,** which would prove extensibility end to end, screens included, but is a large piece of work before any new panel.
  - **Chosen over a fixed list,** the fastest, but no extension could ever add a panel type.
- **Slice 3, 2026-11-11: D138, build on what's there.**
  > "side note for extensions for future users: extensions are something that add functionality to Mozaic. This is just how mozaic functions. It's a thin shell that lets people connect functionality they want. However, the key of Mozaic is that there are times where functionality could be added on TOP of existing extensions. For example, if you want to use your own agent drivers, you shouldn't make your own extension, you should contribute to the agent extension. The goal is stop people from constantly making their tools that ONLY work for them, but at the same time, giving you the power to connect these tools and tune them to your own preferances."
  - Recorded as a principle in the vision and as the first rule of the extension guide in the backlog.
