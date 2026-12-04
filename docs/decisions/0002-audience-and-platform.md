# 0002 Audience and platform

Status: accepted · Covers: D3, D4

## Decision
- **D3:** **Me first, shareable.** Other people can install it, but no design is compromised to suit them.
- **D4:** **macOS only.** Native capabilities are used freely, with no cross-platform tax.

## Consequences
- Defaults encode my workflow (local service stacks, worktrees, Claude). Anything personal enough that others would want to change it belongs in an extension or in config.
- Architecture may rely on macOS-only APIs.

## Options considered
- Me + my team, open-source product: both would push the opinions out of the defaults.
- Cross-platform or web-accessible: both add cost now for no current need.

## Feedback log
- **2026-11-13: D152, the first release's audience.** Release 1 is for invited developers, teammates and friends on macOS (ADR 0026). D3 still holds: their arrival is why opinions move into extensions and settings, not a reason to soften them.
- **2026-12-04: D345, tinkerers and extension authors.** With the repository public, Mozaic is for tinkerers and extension authors rather than "me first". Principle 5 in the vision still holds: Autumn's way stays the default, and others' preferences arrive as settings with the default unchanged.
