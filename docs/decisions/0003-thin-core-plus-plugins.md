# 0003 Thin core plus plugins

Status: accepted · Covers: D7, D8

## Context
ccx has to live within what cmux permits. I want to change large chunks of how the app behaves without forking it.

## Decision
- **D7:** **Agents are an extension, not core.** A rich agent UI is the goal, and it rides the same extension API as everything else.
- **D8:** **Core primitives + plugins.** Core ships:
  - terminal panel
  - document panel
  - layout host
  - command palette
  - signals (ADR 0007)

  Extensions add panels, commands, sidebar items, layout providers, and agents.

## Consequences
- The extension API has to be strong enough to build the agent UI. If agents can't be built on it, the API is too weak.
- Unlike the cmux sidebar sandbox, extensions get real power: filesystem, processes, network. The trust model is settled in architecture.

## Options considered
- **Kernel + everything plugin:** even the terminal and docs are swappable. More flexible, but more to design before anything works.
- **Opinionated app + hooks:** fastest, but recreates the cmux ceiling.

## Feedback log
- **Round 1, 2026-11-02: sharing policy belongs to the panel type.** Each extension that defines a panel type declares how it's shared, and users can override it per workspace:
  - `always-new`: terminals
  - `new-or-share`: agents, docs
  - `singleton`: the stack console, maybe one per slot

  Core uses the policy when a panel is created from the pool graph's right-click menu, a workspace's "Add panel…", or the palette. This is a concrete requirement for the extension API (see ADR 0011).
- **Round 1, 2026-11-02: scratch kinds are an extension point.** Extensions register scratch kinds: a name, an input shape, a run verb, and how "Keep" turns the result into a panel. Core owns only the picker and the floating sheet.
- **Round 1, 2026-11-03: sharing is a setting of the panel type.**
  > "The 'always new', etc. are settings of the type of panel that it is."
  - The New panel submenus list plain type names: Terminal, Claude, Doc, Stack console.
  - **Panel types…** (on both right-click menus) shows each type's rule: **Always new · New or include existing · One, shared**.
  - The extension sets the default, and you can override it.
  - The canvas and the pool graph both follow the same rule.
