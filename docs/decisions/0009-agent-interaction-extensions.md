# 0009 Agent interaction extensions

Status: accepted · Covers: D12, D16

## Context
- **D12:** The typing I want to eliminate: prompting agents, git/branch/PR ops, and navigation. Stack management is less painful because the ccx stack console covers it.

## Decision
- **D16:** These ship as extensions, not core:
  - **clickable answers:** agent questions, plan approvals, and permissions as buttons and forms
  - **select → send** (loved): select text, a diff hunk, a log line, or a doc passage and send it to an agent
  - **prompt library:** saved prompts and skills as buttons with fill-in fields
  - **inline comments:** comment on a plan, doc, or diff; the comments become the agent's next instruction
  - **command palette repeat actions**

  > "A lot of information that I look at could be more visual."

## Consequences
- The extension API needs:
  - text selection access across panels
  - a way to target an agent
  - a way for one panel to contribute actions to another panel's content

## Feedback log
- **Round 1, 2026-11-02: plans.**
  > "I really want plans to be inline with when they were created."
  - Plans now render as cards inside the conversation, where they were proposed.
  - You comment on lines of the plan card itself.
  - Sending comments produces a new plan version below. The old version collapses, and you can still open it.
  - plan.md is an "Open as doc" link, not a side panel.
  - Open question: should step ticks show on the original card, or as progress notes where each step finished? The mock currently ticks them on the card.
- **Round 1, 2026-11-02: prompt library.**
  > "These buttons don't really make sense every time… some of these would be right click actions, some of them would be buttons."
  - The always-on prompt library row is gone.
  - Right-click a PR chip for /pr-tour and /pr-score.
  - Right-click the diff for /code-review, explain, or send.
  - Buttons appear only when they apply: "Run the tests" after edits land, "Commit + push" after tests pass.
  - Everything else is reached through `/` in the reply box and ⌘K.
- **Round 1, 2026-11-02: more right-click.**
  > "I like the interactions here a lot more… I'm hoping for more right click actions here."
  - Right-click menus now cover:
    - plan steps: comment, mark done, skip, move up or down
    - tool calls: open file, re-run, send as context
    - your messages: edit and resend, save as prompt, copy
    - Claude's replies: quote into reply, copy, branch from here
    - context chips: open source, remove
    - the diff's file name: open, stage, revert hunk
    - the existing diff and PR menus
  - Implication for core: panels need a shared context-menu contribution point, so extensions can add items to each other's content.
- **Round 1 (late), 2026-11-03: skills, not recipes.**
  > "If there isn't a way to have claude skills as well, what's the point?" · "I think this should just open to a new tab, where it's just a claude session that is writing the skill"
  - Saving a chapter means writing a normal Claude skill (`~/.claude/skills/<name>/SKILL.md`). **Save as skill…** opens a new tab with a Claude session that drafts it; you edit the draft or ask Claude for changes, then save.
  - The / menu is the skills library, grouped by category and searchable. Claude can also pick a skill up on its own.
- **M2 feel test, 2026-11-03: permission asks and tool output start collapsed.**
  > "The permissions I want to default be collapsed from view, only showing at most one permission at a time, with the option to show all of them. I also want to be asked at the bottom of the block, not the top"

  > "same with most tool-use output, I dont want to default see a lot of it"
  - Asks sit at the bottom of the agent block. Only the waiting ask shows. Answered asks collapse behind "Show N earlier requests". Long content, like a plan, sits behind "Show details".
  - Tool calls show only the latest row. Earlier rows hide behind "Show N earlier tool calls". Each row shows status, title, and a line count, and its output opens on click. Failed tools open by default.
- **M2 feel test, 2026-11-03: asks use the mock's design.**
  > "the buttons don't visually look good"
  - Asks are the mock's ask cards: a warm border, the question as a heading, and each option as a full-width row (the clickable answers from D16). Once answered, an ask collapses to a muted "✓ choice" line.
  - The "show earlier" toggles are the mock's small ghost buttons.
  - Option rows show only the agent's own option names. Hints guessed from the option kind were misleading for plan approval ("Yes, and auto-accept edits" read as "Don't ask again").
- **M2 feel test, 2026-11-03: agent output is rich and in order.**
  > "why are permissions at the top and tools calls on the bottom? Also, Claude's output isn't being formatted in aw ay that I'd like. It's visually showing the * and stuff."

  > "I suppose it to say, Claude's output isnt rich right now"
  - An agent block reads in the order things happened: text, the tool calls it made, more text, and the waiting ask at the end. Each run of consecutive tool calls shows only its latest call; the earlier ones sit behind "Show N earlier tool calls".
  - Agent text renders as full Markdown (headings, bold and italic, lists, tables, code blocks, quotes) with the same renderer as the doc panel.
  - Finished turns log their parts in order (`agent-turn-finished.parts`, optional so older turns still load), so a replayed turn looks the same as it did live.
- **M2 feel test, 2026-11-03: code is syntax-highlighted.**
  > "there isn't code syntax highlightingg"
  - Code blocks in agent text, plan details, and the doc panel are highlighted with highlight.js (common languages; untagged blocks are auto-detected), in a Catppuccin Latte theme matching ADR 0008.
- **M2 feel test, 2026-11-03: every language highlights, including WIT.**
  > "some things are getting highlighted, some arent. the .wit files arent"
  - Highlighting uses highlight.js's full language set, plus a small WIT grammar Mozaic registers. A block tagged with a language highlight.js doesn't know falls back to auto-detection. Auto-detection only considers about 20 everyday languages, because guessing across all ~190 picked `pf` for Rust.
- **M2 feel test, 2026-11-03: Explain mode for tool calls.**
  > "large tool calls don't really work for me. Maybe a toggle that replaces it with an "explain"?"
  - Setting **Tool calls: Explain / Raw**, default Explain. In Explain mode each tool row is one plain sentence, with no extra model call: the tool's own `description` when Claude wrote one (Bash), otherwise built from its input ("Read blocks.wit", "Write docs/sizes.md (12 lines)", "Search for “renderAgentBody” in app"). Raw shows the command or title, trimmed to one line.
  - Opening a row shows its full **Command/Input** and **Output** sections, so nothing large ever shows by default.
  - Tool input and explanation are part of the logged `agent-tool` (optional fields), so replays look the same.
- **M2 feel test, 2026-11-03: the ask lives in its tool row.**
  > "it does action and permission in the same breadth. maybe make it inline? with the top chip?"
  - A permission request for a tool call no longer adds a separate card. The tool row's top chip becomes **needs approval**, the row opens, and the options sit right under it (Allow is the accent button, Always allow plain, Reject quiet). Once answered, the chip goes back to the tool's status and the row notes **Allowed** or **Rejected**.
  - Requests that don't match a tool row fall back to the ask card at the bottom of the block.
- **M2 feel test, 2026-11-03: the approval bar never hides.**
  > "if I collapse the "needs approval", I can't *approve* the actual command without seeing the command"
  - The approval buttons sit in a bar attached under the tool row, outside the part that collapses. The row starts closed, showing its Explain sentence. Opening it shows the full command, and the bar stays visible either way.
- **M2 feel test, 2026-11-03: `command | @ question` sends a command's output to Claude.**
  > "not workinggg" (after `npm run db.ts | @ why is this giving an error`)

  > "syntax highlighting isnt working well here" (the first version piped through `tee`, so npm saw a pipe and dropped its colors)
  - **No real pipe.** The Enter widget recognizes a trailing `| @ question` (not `||`), emits `OSC 6973;agent-next;<question>`, and runs the command exactly as typed on the real terminal. Colors, prompts, progress bars, and the exit code are untouched. History and the block header keep the full line.
  - When that command's block finishes, the daemon sends Claude the question plus the command, its exit code, and the block's own captured output as plain text (wrapped rows joined). The agent block notes "told Claude: the output of `command` (exit N, M lines)".
  - Checked in a throwaway home: `ls -G / | @ how many entries start with a capital letter?` kept 16 colored entries in the block, and Claude answered 5 (correct).
  - **Settled when built (slice 2, 2026-11-09):** the `| @` needs something before the pipe other than spaces. zsh sends the question from `preexec`, so a line that never runs leaves nothing behind. How the output travels and how much is sent are D104 and D105 (ADR 0020).
- **Slice 2, 2026-11-09: inline code gets syntax colors from the turn's language.**
  > "I also noticed that this highlighting isnt exactly what I expect" (inline code such as `Math.max(removed.length, added.length)` showed as a plain pill)
  - Four looks were offered (colored text, syntax colors in the pill, a lighter pill, something else), and Autumn chose syntax colors. Inline code carries no language, and guessing each snippet misfires (`SELECT * FROM events` came out as CSS), so three sources were offered. Autumn chose the turn's own context, with a guess as the backup:
    > "a, with c as a backup"
  - The language is the most common one among the files the turn touched, else among its code blocks. Without one, a guess highlight.js has any confidence in is used. Paths and file names (`src/app.rs:48`, `app.toml`) stay plain.
- **Slice 5, 2026-11-12: answers are quieter by default.**
  > "color is still too much" (an answer with `hello from <path>` inline and a TypeScript block, after "okay this syntax highlighting is way too sensitive" on 2026-11-11)
  - The agent's new `code-colors` setting picks how much color an answer's code gets:
    - `quiet`, the default: inline code is plain, and only code blocks whose fence names a language are colored, with keywords and strings in color and comments dimmed.
    - `plain`: no syntax color at all.
    - `full`: the look before, with every token colored, untagged blocks guessed, and inline code in the turn's language.

