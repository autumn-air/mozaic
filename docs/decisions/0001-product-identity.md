# 0001 Product identity

Status: accepted · Covers: D1, D2

## Context
I spend most of my day in terminals, mostly cmux. The terminal has turned into the place where everything happens, including things it is bad at.

## Decision
- **D1:** Mozaic is a **workbench**. A workspace holds panels of many kinds: terminals, documents, dashboards, agent views. The terminal is a guest, not the host.
- **D2:** It solves four pains, all equally:
  - reading long output
  - no rich interaction
  - losing track of state across sessions
  - visual fatigue

## Consequences
- The panel host is the center of the design. A terminal panel gets no special rank over a document or a custom panel.
- Each feature is checked against the four pains.

## Options considered
- **Agent cockpit:** built around supervising agents. Rejected as the core identity; agents become an extension (ADR 0003).
- **Better multiplexer:** terminal-first, nicer chrome. Rejected; it keeps the terminal as the host.
- **Personal OS shell:** a dashboard for the whole workday. Too broad for the core.

## Feedback log
- **2026-12-04: D345, an extensible tool host.** The headline is now what the vision says: an extensible tool host whose product is the extension model, not framed as replacing cmux or VS Code. D1's panels of many kinds and the terminal as a guest still hold.
