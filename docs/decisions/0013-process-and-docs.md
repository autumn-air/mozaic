# 0013 Process and docs

Status: accepted · Covers: D18, D22, D24, D31, D33, D34, D35, D36, D37

## Decision
- **D18:** **Prototype before architecture.** A quick, rough prototype; I give feedback on layout and interaction; we iterate; then architecture.
  > "I could imagine that there's a lot of small things that I would want to change as time goes on."
- **D22:** An HTML mock first, then a thin real spike to test the feel.
- **D24:** Docs live in this repo as short ADRs.
- **D31:** The name is **Mozaic**.
- **D33:** The mock uses my real world, with work names swapped for stand-ins: Finance UI 1234, Forms UI, Parrot, OcTournament, ccx, and the stack slots.
- **D34:** Mock scenes: workspace models, terminal models, rich agent panel, layout + chrome.
- **D35:** The mock is published as a private claude.ai artifact, and feedback comes as comments. Its source lives in `prototypes/mock/`.
- **D36:** Fidelity: clickable and styled, with fake logic.
- **D37:** ADR format: Status, Context, Decision, Consequences, Options considered.

## Consequences
After each feedback round:
- update the mock
- move ADR statuses from exploring to accepted
- update the log in `README.md`

## Feedback log

- **Round 2, 2026-11-03: first-pass review done.**
  > "everything seems okay for a first pass"
  - The scratch overlay, command palette and Home's Grouped view are accepted as they are for a first pass. Source control stays at what the mock has today (the branch dropdown and the git ⋮ submenu).
- **Round 2, 2026-11-03: architecture before the spike.**
  > Chose "Architecture, then spike".
  - D22 changes: after the HTML mock comes the architecture interview, then a thin spike on the chosen stack, so the spike isn't thrown away.
