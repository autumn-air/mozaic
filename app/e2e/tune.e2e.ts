import fs from "node:fs"
import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { inWindow, openPalette, type Profile, profile, removed } from "./mozaic.ts"
import { eventRow, seedLog } from "./seed.ts"

const SHOTS = process.env.TUNE_SHOTS
const DAY = 86_400_000
const NOW = Date.now()
const CONTENT = { hash: "aa", bytes: "1" }

const shot = async (page: Page, name: string) => {
  if (!SHOTS) return
  fs.mkdirSync(SHOTS, { recursive: true })
  await page.screenshot({ path: `${SHOTS}/${name}.png` })
}

const quote = (words: string) => ({
  moment: 0,
  words,
  verified: true,
  terminal: "terminal:a",
  folder: "/work/acme",
  at: String(NOW - DAY),
})

const proposal = (id: string, title: string, why: string, extra: object) => ({
  id,
  review: 1,
  title,
  why,
  scope: "~/.claude/CLAUDE.md",
  quotes: [quote("don't restart the stack")],
  days: 2,
  targetHash: "",
  size: 120,
  budget: 6000,
  evidence: null,
  ...extra,
})

const evidence = {
  id: "c1",
  kind: "pair",
  what: ["scripts/heavy scripts/build-wasm", "cargo test -p agent-extension"],
  folder: "/work/mozaic",
  runs: 9,
  days: 5,
  last: [String(NOW - 3_600_000), String(NOW - DAY)],
}

const facts = (home: string): ReadonlyArray<readonly [string, string, unknown]> => [
  [
    "mozaic:tune",
    "moment-noted",
    {
      moment: {
        kind: "prompt",
        terminal: "terminal:a",
        folder: "/work/acme",
        turn: 1,
        at: String(NOW - DAY),
        words: "no, stop, don't restart the stack without asking me first",
        before: null,
        marks: ["starts with a negation"],
      },
    },
  ],
  [
    "mozaic:tune",
    "moment-noted",
    {
      moment: {
        kind: "prompt",
        terminal: "terminal:b",
        folder: "/work/mozaic",
        turn: 1,
        at: String(NOW - 3_600_000),
        words: "run the wasm build and then the agent tests",
        before: null,
        marks: [],
      },
    },
  ],
  [
    "mozaic:tune",
    "review-finished",
    {
      review: 1,
      read: 1,
      note: "",
      dropped: [],
      prompt: CONTENT,
      answer: CONTENT,
      proposals: [
        proposal("r1-1", "Ask before restarting", "You stopped it and said so on 2 days.", {
          kind: "rule",
          change: {
            _tag: "edit",
            path: path.join(home, ".claude", "CLAUDE.md"),
            old: "",
            new: "- Ask before restarting the stack.\n- Tell me which service you'll restart.",
          },
        }),
        proposal("r1-2", "Use bun, not npm", "You corrected the package manager twice.", {
          kind: "rule",
          change: { _tag: "edit", path: path.join(home, ".claude", "CLAUDE.md"), old: "", new: "- Use bun, not npm." },
        }),
        proposal(
          "r1-3",
          "Make a skill for build then test",
          "You typed these two commands one after the other, again and again.",
          {
            kind: "skill",
            scope: "~/.claude/skills/wasm-build-then-test/SKILL.md",
            quotes: [],
            days: 5,
            size: null,
            budget: null,
            evidence,
            change: {
              _tag: "skill",
              name: "wasm-build-then-test",
              description: "Build the wasm extensions, then run one extension's tests.",
              body: "Run `scripts/heavy scripts/build-wasm`, then `cargo test -p <name>-extension`.",
            },
          },
        ),
        proposal(
          "r1-4",
          "Make a command for build then test",
          "You typed these two commands one after the other, again and again.",
          {
            kind: "task",
            scope: "Your agent",
            quotes: [],
            days: 5,
            size: null,
            budget: null,
            evidence,
            change: {
              _tag: "task",
              fix: "command",
              prompt:
                "Make a ⌘P command in my own extension that runs scripts/heavy scripts/build-wasm and then cargo test -p <name>-extension.",
            },
          },
        ),
      ],
    },
  ],
]

const seed = (you: Profile) => {
  const rows = facts(path.join(you.env.HOME as string)).map(([stream, type, payload], at) =>
    eventRow(String(at + 1).padStart(26, "0"), NOW - 60_000 + at, stream, type, payload),
  )
  const signal = {
    source: "mozaic:tune",
    key: "review-1",
    severity: "info",
    title: "4 tune-ups from today's review",
    panel: null,
    workspace: null,
    actions: [],
  }
  rows.push(eventRow("9".padStart(26, "0"), NOW - 30_000, "mozaic:attention", "signal-raised", signal))
  seedLog(you, rows)
}

const revision = {
  proposals: [
    {
      title: "Ask before restarting",
      why: "You stopped it and said so on 2 days.",
      kind: "rule",
      project: "",
      quotes: [{ moment: 0, words: "don't restart the stack" }],
      old: "",
      new: "- For sketches only: ask before restarting the stack.",
      name: "",
      description: "",
      body: "",
      extension: "",
      key: [],
      value: "",
      counter: "",
      fix: "",
      prompt: "",
    },
  ],
  note: "Limited the rule to sketches.",
}

const fakeClaude = (you: Profile) => {
  const bin = path.join(you.env.HOME as string, "..", "bin", "claude")
  fs.rmSync(bin, { force: true })
  fs.writeFileSync(
    bin,
    `#!/bin/sh\ncat > /dev/null\ncat <<'EOF'\n${JSON.stringify({ is_error: false, result: "", structured_output: revision })}\nEOF\n`,
    { mode: 0o755 },
  )
}

test("Tune-ups: a card accepted with a comment shows what changed, not yet keeps a tune-up under watch, and an automation shows its counts", async () => {
  const you = profile("tune")
  seed(you)
  try {
    await inWindow(you, async (page) => {
      fakeClaude(you)
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Ask before restarting").first()).toBeVisible({ timeout: 60_000 })
      await shot(page, "1-open-cards")
      await page.getByRole("button", { name: "⋯" }).nth(2).click()
      await shot(page, "2-more-menu")
      await page.keyboard.press("Escape")
      await page.getByRole("button", { name: "Comment…" }).nth(2).click()
      await shot(page, "3-comment-box")
      await page.getByRole("textbox").last().fill("only for sketches")
      await shot(page, "3b-comment-typed")
      await page.keyboard.press("Meta+Enter")
      await expect(page.getByText("Revised").first()).toBeVisible({ timeout: 120_000 })
      await expect(page.getByText(/^Undo until /).first()).toBeVisible()
      await expect(page.getByRole("button", { name: /^Undo: Undo until / }).first()).toHaveAttribute(
        "data-tip",
        /back as it was, for 30 days, if nothing has changed it since\.$/,
      )
      await shot(page, "4-applied-revised")
      await page.getByRole("button", { name: "⋯" }).nth(2).click()
      await page.getByText("Not yet", { exact: true }).click()
      await expect(page.getByText("Watching").first()).toBeVisible({ timeout: 30_000 })
      await shot(page, "5-watching")
      await page.getByText("Make a skill for build then test").first().scrollIntoViewIfNeeded()
      await expect(page.getByText("< 2 min").first()).toBeVisible()
      await expect(page.getByText("Why:")).toHaveCount(0)
      await shot(page, "6-automation-skill")
      await page.getByText("Make a command for build then test").first().scrollIntoViewIfNeeded()
      await shot(page, "7-automation-task")
      await expect(page.getByText("Claude in").first()).toBeVisible()
      await page.getByText("Claude in acme", { exact: true }).first().click()
      await page.getByText("Ask your agent to make it").first().scrollIntoViewIfNeeded()
      await shot(page, "7b-task-claude-in")
      await page.getByRole("button", { name: /Inbox/ }).first().click()
      await expect(page.getByText("tune-ups from today's review").first()).toBeVisible({ timeout: 30_000 })
      await shot(page, "8-inbox")
    })
  } finally {
    removed(you)
  }
})

const flipCounter = {
  id: "c1",
  kind: "settingFlip",
  what: ["mozaic:agent", "quiet-reads"],
  folder: null,
  runs: 6,
  days: 4,
  last: [String(NOW - 3_600_000), String(NOW - DAY)],
  names: ["mozaic:agent", "Quiet reads"],
  place: null,
}

const setCounter = {
  id: "c2",
  kind: "panelSet",
  what: ["mozaic:file/file", "mozaic:git/changes", "mozaic:terminal/terminal"],
  folder: "workspace:acme",
  runs: 5,
  days: 5,
  last: [String(NOW - 3_600_000), String(NOW - DAY)],
  names: ["File", "Changes", "Terminal"],
  place: "acme",
}

const leftovers = (): ReadonlyArray<readonly [string, string, unknown]> => [
  [
    "mozaic:tune",
    "review-finished",
    {
      review: 3,
      read: 1,
      note: "",
      dropped: [],
      prompt: CONTENT,
      answer: CONTENT,
      proposals: [
        proposal(
          "r3-1",
          "Stop switching Quiet reads back and forth",
          "You changed Quiet reads 6 times over 4 days, always back to where it was.",
          {
            review: 3,
            kind: "setting",
            scope: "mozaic:agent · quiet-reads",
            quotes: [],
            days: 4,
            size: null,
            budget: null,
            evidence: flipCounter,
            change: {
              _tag: "setting",
              extension: "mozaic:agent",
              key: ["quiet-reads"],
              was: "false",
              becomes: "true",
            },
          },
        ),
        proposal(
          "r3-2",
          "Save your daily panels as a template",
          "You opened a terminal, your changes, and a file in acme on 5 days.",
          {
            review: 3,
            kind: "task",
            scope: "Workspaces · acme",
            quotes: [],
            days: 5,
            size: null,
            budget: null,
            evidence: setCounter,
            change: {
              _tag: "template",
              workspace: "workspace:acme",
              file: "acme",
              panels: setCounter.what,
            },
          },
        ),
      ],
    },
  ],
]

test("Tune-ups: a setting you keep switching and the panels you open every day are cards with their counts", async () => {
  const you = profile("tleft")
  seedLog(
    you,
    leftovers().map(([stream, type, payload], at) =>
      eventRow(String(at + 1).padStart(26, "0"), NOW - 60_000 + at, stream, type, payload),
    ),
  )
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      const template = page.getByText("Save your daily panels as a template").first()
      await expect(template).toBeVisible({ timeout: 60_000 })
      await expect(page.getByText("A workspace template").first()).toBeVisible()
      await expect(page.getByText(/File\s+Changes\s+Terminal/).first()).toBeVisible()
      await expect(page.getByText("workspace:acme")).toHaveCount(0)
      await expect(page.getByText("mozaic:git/changes")).toHaveCount(0)
      await expect(page.getByText("About 1 min a week · seen 5 times over 5 days").first()).toBeVisible()
      const save = page.getByRole("button", { name: "Save it as a template" })
      await save.scrollIntoViewIfNeeded()
      await expect(save).toBeVisible()
      await template.scrollIntoViewIfNeeded()
      await shot(page, "10-workspace-template")
      const flip = page.getByText("Stop switching Quiet reads back and forth").first()
      await flip.scrollIntoViewIfNeeded({ timeout: 30_000 })
      await expect(page.getByText("Switched back").first()).toBeVisible()
      await expect(page.getByText("Quiet reads · agent").first()).toBeVisible()
      await expect(page.getByText("Under a minute a week · seen 6 times over 4 days").first()).toBeVisible()
      await expect(page.getByText("Recurring · 4 days").first()).toBeVisible()
      await shot(page, "9-setting-flip")
    })
  } finally {
    removed(you)
  }
})

const hash = (text: string) => {
  let value = 0xcbf29ce484222325n
  for (const byte of new TextEncoder().encode(text)) {
    value ^= BigInt(byte)
    value = (value * 0x100000001b3n) & 0xffffffffffffffffn
  }
  return value.toString(16).padStart(16, "0")
}

type Source = "sessionOption" | "asked" | "parent" | "settings"
const SOURCE_NAMES: Readonly<Record<Source, string>> = {
  sessionOption: "session option",
  asked: "asked for",
  parent: "parent session",
  settings: "settings",
}

const thing = (kind: string, name: string, model: string, effort: string | null, source: Source, runs: number) => ({
  id: `m${hash(`${kind}|${name}|${model}|${effort ?? ""}|${SOURCE_NAMES[source]}`).slice(0, 8)}`,
  kind,
  name,
  model,
  effort,
  source,
  runs,
  days: 4,
  first: String(NOW - 20 * DAY),
  last: String(NOW - 3_600_000),
})

const ran = (row: ReturnType<typeof thing>): ReadonlyArray<readonly [string, string, unknown]> =>
  Array.from(
    { length: row.runs },
    () =>
      [
        "mozaic:tune",
        "model-seen",
        { kind: row.kind, name: row.name, model: row.model, effort: row.effort, source: row.source, session: null },
      ] as const,
  )

const verdict = (row: { id: string }, word: string, extra: object = {}) => ({
  row: row.id,
  verdict: word,
  model: null,
  effort: null,
  reason: "",
  ranInstead: null,
  ...extra,
})

test("Tune-ups: which model each thing runs on shows its rows, an inherited and a mismatched one, and a change as a card", async () => {
  const you = profile("tmodels")
  const sessions = thing("session", "Your sessions", "claude-opus-5-5", "high", "sessionOption", 12)
  const builders = thing("subagent", "build", "claude-opus-5-5", null, "parent", 8)
  const reviewers = thing("subagent", "review", "sonnet", null, "asked", 6)
  const own = thing("review", "Tune-ups' reviews", "opus", "high", "settings", 3)
  const rows = [sessions, builders, reviewers, own]
  const card = {
    id: "r2-m1",
    review: 2,
    title: "Run build on Sonnet, not Opus 5.5",
    why: "Build helpers asked for no model, so they ran on your session's Opus 5.5.",
    kind: "task",
    scope: "Your agent",
    quotes: [],
    days: builders.days,
    change: {
      _tag: "task",
      fix: "setting",
      prompt: "Tune-ups' weekly model check suggests: Run build on Sonnet, not Opus 5.5.",
    },
    targetHash: "",
    size: null,
    budget: null,
    evidence: null,
    observations: null,
    row: builders,
  }
  const ownCard = {
    ...card,
    id: "r2-m2",
    title: "Run Tune-ups' reviews on Sonnet, not Opus",
    why: "Reviews are short; Sonnet is enough.",
    kind: "setting",
    scope: "tune · model",
    days: own.days,
    change: { _tag: "setting", extension: "tune", key: ["model"], was: '"opus"', becomes: '"sonnet"' },
    row: own,
  }
  const finished = [
    "mozaic:tune",
    "review-finished",
    {
      review: 2,
      read: 0,
      note: "",
      dropped: [],
      prompt: CONTENT,
      answer: CONTENT,
      proposals: [card, ownCard],
      modelVerdicts: [
        verdict(sessions, "keep"),
        verdict(builders, "change", { model: "sonnet", reason: card.why }),
        verdict(reviewers, "keep", { ranInstead: "claude-opus-5-5" }),
        verdict(own, "notReviewed"),
      ],
    },
  ] as const
  const noted = [
    "mozaic:tune",
    "moment-noted",
    {
      moment: {
        kind: "prompt",
        terminal: "terminal:a",
        folder: "/work/acme",
        turn: 1,
        at: String(NOW - DAY),
        words: "run the wasm build and then the agent tests",
        before: null,
        marks: [],
      },
    },
  ] as const
  const all: ReadonlyArray<readonly [string, string, unknown]> = [noted, ...rows.flatMap(ran), finished]
  const rowsAt = all.map(([stream, type, payload], at) =>
    eventRow(String(at + 1).padStart(26, "0"), NOW - 60_000 + at, stream, type, payload),
  )
  seedLog(you, rowsAt)
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Run build on Sonnet, not Opus 5.5").first()).toBeVisible({ timeout: 60_000 })
      await expect(page.getByText("Which model each thing runs on").first()).toBeVisible()
      await expect(page.getByText("Inherited", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Mismatch", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Asked for no model, so ran on Opus 5.5 · 8 runs").first()).toBeVisible()
      await expect(page.getByText("Opus 5.5 · high effort · 12 runs in 30 days").first()).toBeVisible()
      await expect(page.getByText("Model check", { exact: true })).toHaveCount(2)
      await expect(page.getByText("A setting", { exact: true })).toHaveCount(1)
      await expect(page.getByRole("button", { name: /^Comment/ })).toHaveCount(0)
      await expect(page.getByText("weekly model check")).toHaveCount(0)
      await expect(page.getByRole("button", { name: /^Deny/ })).toHaveCount(2)
      const panel = page.getByRole("complementary", { name: "Right sidebar" })
      const look = async (text: string, name: string) => {
        await page
          .getByText(text)
          .first()
          .evaluate((node) => node.scrollIntoView({ block: "start" }))
        if (SHOTS) {
          fs.mkdirSync(SHOTS, { recursive: true })
          await panel.screenshot({ path: `${SHOTS}/${name}.png` })
        }
      }
      await look("Which model each thing runs on", "models-section")
      await look("Run build on Sonnet, not Opus 5.5", "models-card")
      await look("What it noticed", "other-fold")
    })
  } finally {
    removed(you)
  }
})

const FNV_START = 0xcbf29ce484222325n
const FNV_STEP = 0x100000001b3n

const rowId = (kind: string, unit: string | null, name: string) => {
  let hash = FNV_START
  for (const byte of new TextEncoder().encode(`${kind}|${unit ?? ""}|${name}`))
    hash = ((hash ^ BigInt(byte)) * FNV_STEP) & 0xffffffffffffffffn
  return `u${hash.toString(16).padStart(16, "0").slice(0, 8)}`
}

const offered = (name: string, unit: string | null = null) => ({ name, unit })

const counted = (kind: string, name: string, unit: string | null, you: number, claude: number) => ({
  by: [{ kind, name, unit, you, claude }],
})

test("Tune-ups: what you use, and what you don't lists each extension with its parts, marks the unused, keeps one with a reason, and a drop is a card", async () => {
  const you = profile("tusage")
  const dropRow = {
    id: rowId("skill", null, "old-skill"),
    kind: "skill",
    name: "old-skill",
    unit: null,
    status: "unused",
    days: 0,
    you: 0,
    claude: 0,
    last: null,
    since: String(NOW - 40 * DAY),
    kept: null,
  }
  const card = {
    id: "r2-u1",
    review: 2,
    title: "Drop the old-skill skill, unused for 30 days",
    why: "Nothing has used it in a month and it only adds noise.",
    kind: "task",
    scope: "Your agent",
    quotes: [],
    days: 0,
    change: {
      _tag: "task",
      fix: "setting",
      prompt: "Tune-ups' weekly usage check suggests: Drop the old-skill skill.",
    },
    targetHash: "",
    size: null,
    budget: null,
    evidence: null,
    observations: null,
    row: null,
    usage: dropRow,
  }
  const skills = ["pr-tour", "cmux-release", "old-skill"].map((name) => offered(name))
  const extensions = [offered("git"), offered("queue")]
  const tools = [offered("git_log", "git"), offered("git_pull", "git"), offered("queue_add", "queue")]
  const early = NOW - 40 * DAY
  const facts: ReadonlyArray<readonly [number, string, unknown]> = [
    [early, "availability-noted", { kind: "extension", names: extensions }],
    [early, "availability-noted", { kind: "tool", names: tools }],
    [early, "availability-noted", { kind: "skill", names: skills }],
    ...[4, 3, 2, 1].map(
      (back) => [NOW - back * DAY, "usage-counted", counted("tool", "git_log", "git", 0, 5)] as const,
    ),
    [NOW - 2 * DAY, "usage-counted", counted("tool", "Bash", null, 0, 40)],
    [NOW - 2 * DAY, "usage-counted", counted("skill", "pr-tour", null, 1, 0)],
    [NOW - 2 * DAY, "command-used", { pkg: "mozaic:git", id: "switch-branch" }],
    [NOW - 3_600_000, "availability-noted", { kind: "extension", names: extensions }],
    [NOW - 3_600_000, "availability-noted", { kind: "tool", names: tools }],
    [NOW - 3_600_000, "availability-noted", { kind: "skill", names: skills }],
    [NOW - 3_000_000, "usage-kept", { row: rowId("skill", null, "cmux-release"), reason: "for releases only" }],
    [
      NOW - 60_000,
      "review-finished",
      {
        review: 2,
        read: 0,
        note: "",
        dropped: [],
        prompt: CONTENT,
        answer: CONTENT,
        proposals: [card],
        usageVerdicts: [{ row: dropRow.id, verdict: "drop", reason: card.why }],
      },
    ],
  ]
  seedLog(
    you,
    facts.map(([ts, type, payload], at) =>
      eventRow(String(at + 1).padStart(26, "0"), ts, "mozaic:tune", type, payload),
    ),
  )
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Drop the old-skill skill, unused for 30 days").first()).toBeVisible({
        timeout: 60_000,
      })
      const panel = page.getByRole("complementary", { name: "Right sidebar" })
      const look = async (text: string, name: string, block: ScrollLogicalPosition = "start") => {
        await page
          .getByText(text)
          .first()
          .evaluate((node, where) => node.scrollIntoView({ block: where }), block)
        if (SHOTS) {
          fs.mkdirSync(SHOTS, { recursive: true })
          await panel.screenshot({ path: `${SHOTS}/${name}.png` })
        }
      }
      await expect(page.getByText("What you use, and what you don't").first()).toBeVisible()
      await expect(page.getByText("3 unused", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Tool git_pull")).toHaveCount(0)
      await look("What you use, and what you don't", "usage-section")
      await page.getByText(/^git · used on 4 of 30 days$/).click()
      await expect(page.getByText("Used on 4 of 30 days · 0 by you, 20 by Claude").first()).toBeVisible()
      await expect(page.getByText("Unused for 30 days").first()).toBeVisible()
      await look("Tool git_pull", "usage-group", "center")
      await page.getByRole("button", { name: "Keep…" }).first().click()
      await expect(page.getByRole("textbox", { name: /Why keep/ })).toBeVisible()
      await look("Why keep", "usage-reason", "center")
      await page.getByRole("textbox", { name: /Why keep/ }).fill("only for pulls")
      await page.getByRole("button", { name: "Keep", exact: true }).click()
      await expect(page.getByText("only for pulls", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Kept", { exact: true })).toHaveCount(1)
      await look("only for pulls", "usage-kept", "center")
      await page
        .getByText(/^Skills/)
        .first()
        .click()
      await expect(page.getByText("for releases only", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Kept", { exact: true })).toHaveCount(2)
      await expect(page.getByText("Usage check", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Not checked for helpers")).toHaveCount(0)
      await expect(page.getByRole("button", { name: /^Comment/ })).toHaveCount(0)
      await expect(page.getByRole("button", { name: "Ask your agent to remove it" })).toHaveCount(1)
      await look("Drop the old-skill skill, unused for 30 days", "usage-card")
    })
  } finally {
    removed(you)
  }
})

const ideaNote = (cite: string) => ({ cites: [cite], effort: "small", risk: "It adds one command." })

const ideaCard = (id: string, title: string, why: string, extra: object) => ({
  id,
  review: 3,
  title,
  why,
  kind: "task",
  scope: "Your agent",
  quotes: [],
  days: 14,
  targetHash: "",
  size: null,
  budget: null,
  evidence: null,
  observations: null,
  row: null,
  usage: null,
  ...extra,
})

const ideasSeed = (you: Profile, withVerdicts: boolean) => {
  const sessions = thing("session", "Your sessions", "claude-opus-5-5", "high", "sessionOption", 4)
  const builders = thing("subagent", "build", "sonnet", null, "asked", 3)
  const git = "e1 | git | 12 tools, 3 panels, 4 commands | used on 14 of 30 days | 41 by you, 128 by Claude"
  const task = ideaCard(
    "r3-i1",
    "Open the git log from ⌘P",
    "You and Claude use git on most days, and it has no ⌘P command for its log.",
    {
      change: {
        _tag: "task",
        fix: "extension",
        prompt: "Add a ⌘P command to the git extension that opens its log panel.",
      },
      idea: ideaNote(git),
    },
  )
  const setting = ideaCard(
    "r3-i2",
    "Poll git more often",
    "Branches change while you work, and git was used on 14 days.",
    {
      kind: "setting",
      scope: "git · poll",
      change: { _tag: "setting", extension: "git", key: ["poll"], was: "30", becomes: "10" },
      idea: ideaNote(git),
    },
  )
  const content = { hash: "aa", bytes: "1" }
  const modelCheck = [
    "mozaic:tune",
    "review-finished",
    {
      review: 2,
      read: 0,
      note: "",
      dropped: [],
      prompt: content,
      answer: content,
      proposals: [],
      ...(withVerdicts ? { modelVerdicts: [verdict(sessions, "keep"), verdict(builders, "keep")] } : {}),
    },
  ] as const
  const ideas = [
    "mozaic:tune",
    "review-finished",
    {
      review: 3,
      read: 0,
      note: "Two ideas.",
      dropped: [],
      prompt: content,
      answer: content,
      proposals: withVerdicts ? [task, setting] : [],
      kind: "ideas",
    },
  ] as const
  const noted = [
    "mozaic:tune",
    "moment-noted",
    {
      moment: {
        kind: "prompt",
        terminal: "terminal:a",
        folder: "/work/acme",
        turn: 1,
        at: String(NOW - DAY),
        words: "show me the git log",
        before: null,
        marks: [],
      },
    },
  ] as const
  const all: ReadonlyArray<readonly [string, string, unknown]> = [
    noted,
    ...[sessions, builders].flatMap(ran),
    modelCheck,
    ...(withVerdicts ? [ideas] : []),
  ]
  const lastAt = all.length - 1
  seedLog(
    you,
    all.map(([stream, type, payload], at) =>
      eventRow(
        String(at + 1).padStart(26, "0"),
        withVerdicts && at === lastAt ? NOW - 4 * DAY : NOW - 60_000 + at,
        stream,
        type,
        payload,
      ),
    ),
  )
}

const lookAt = async (page: Page, name: string) => {
  if (!SHOTS) return
  fs.mkdirSync(SHOTS, { recursive: true })
  await page.getByRole("complementary", { name: "Right sidebar" }).screenshot({ path: `${SHOTS}/${name}.png` })
}

test("Tune-ups: the Ideas tab counts its cards beside Friction, shows an idea as a card with its numbers, and says when it looked", async () => {
  const you = profile("tideas")
  ideasSeed(you, true)
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      const ideas = page.getByRole("tab", { name: "Ideas · 2" })
      await expect(ideas).toBeVisible({ timeout: 60_000 })
      await expect(page.getByRole("tab", { name: "Friction", exact: true })).toBeVisible()
      await expect(page.getByText("2 open").first()).toBeVisible()
      await expect(page.getByText("Open the git log from ⌘P")).toHaveCount(0)
      await lookAt(page, "ideas-1-friction-tab")
      await ideas.click()
      await expect(page.getByText("Open the git log from ⌘P").first()).toBeVisible({ timeout: 30_000 })
      await expect(page.getByText("Reviewed 4 days ago · next in 3 days")).toBeVisible()
      await expect(page.getByText("Idea", { exact: true })).toHaveCount(2)
      await expect(page.getByText("Ideas", { exact: true })).toHaveCount(0)
      await expect(page.getByText("A setting", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Evidence", { exact: true })).toHaveCount(2)
      await expect(page.getByRole("button", { name: "Ask your agent to build it" })).toHaveCount(1)
      await expect(page.getByRole("button", { name: "Change the setting" })).toHaveCount(1)
      await expect(page.getByRole("button", { name: /^Comment/ })).toHaveCount(0)
      await expect(page.getByRole("button", { name: /^Deny/ })).toHaveCount(2)
      await lookAt(page, "ideas-2-ideas-tab")
      await page.getByRole("tab", { name: "Friction", exact: true }).click()
      await expect(page.getByText("Nothing to tune yet")).toBeVisible()
      await page.getByRole("tab", { name: "Ideas · 2" }).click()
      await expect(page.getByText("Open the git log from ⌘P").first()).toBeVisible()
    })
  } finally {
    removed(you)
  }
})

test("Tune-ups: the Ideas tab waits for the model check and says so", async () => {
  const you = profile("tiwait")
  ideasSeed(you, false)
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      const ideas = page.getByRole("tab", { name: "Ideas", exact: true })
      await expect(ideas).toBeVisible({ timeout: 60_000 })
      await ideas.click()
      await expect(page.getByText("Waiting for the model check")).toBeVisible()
      await expect(page.getByText("Ideas come once every model has a verdict.")).toBeVisible()
      await lookAt(page, "ideas-3-waiting")
    })
  } finally {
    removed(you)
  }
})

test("Tune-ups: what's new from Anthropic and research shows each finding with its link, dates, and takeaway, a Research-based card cites its page, and Settings lists sites with Add a site…", async () => {
  const you = profile("tnew")
  const found = (id: string, title: string, url: string, published: string, practice: string | null) => ({
    id,
    kind: "guidance",
    url,
    host: "www.anthropic.com",
    title,
    takeaway: "Short instruction files are followed more reliably than long ones.",
    practice,
    published,
    fetched: new Date(NOW).toISOString().slice(0, 10),
  })
  const first = found(
    "fabc",
    "Keep instruction files short",
    "https://www.anthropic.com/news/short-files",
    "2026-11-05",
    "Keep the always-loaded file to a screen and list the commands to run first.",
  )
  const second = found(
    "fdef",
    "How memory notes age",
    "https://www.anthropic.com/engineering/memory-notes",
    "2026-10",
    null,
  )
  const card = {
    id: "r3-1",
    review: 3,
    title: "Keep the rules file to a screen",
    why: "A page Tune-ups read says short instruction files are followed more reliably.",
    kind: "rule",
    scope: "~/.claude/CLAUDE.md",
    quotes: [],
    days: 0,
    change: {
      _tag: "edit",
      path: path.join(you.env.HOME as string, ".claude", "CLAUDE.md"),
      old: "",
      new: "- Keep this file to a screen, and move detail into linked notes so it stays quick to read.",
    },
    targetHash: "",
    size: 120,
    budget: 6000,
    evidence: null,
    observations: null,
    row: null,
    usage: null,
    research: "fabc",
  }
  const rows: ReadonlyArray<readonly [number, string, unknown]> = [
    [
      NOW - DAY,
      "moment-noted",
      {
        moment: {
          kind: "prompt",
          terminal: "terminal:a",
          folder: "/work/acme",
          turn: 1,
          at: String(NOW - DAY),
          words: "keep it short",
          before: null,
          marks: [],
        },
      },
    ],
    [
      NOW - 3_600_000,
      "research-finished",
      {
        read: [{ host: "www.anthropic.com", status: "read" }],
        findings: [first, second],
        dropped: [],
        prompt: CONTENT,
        answer: CONTENT,
      },
    ],
    [
      NOW - 60_000,
      "review-finished",
      { review: 3, read: 1, note: "", dropped: [], prompt: CONTENT, answer: CONTENT, proposals: [card] },
    ],
  ]
  seedLog(
    you,
    rows.map(([ts, type, payload], at) => eventRow(String(at + 1).padStart(26, "0"), ts, "mozaic:tune", type, payload)),
  )
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Keep the rules file to a screen").first()).toBeVisible({ timeout: 60_000 })
      const panel = page.getByRole("complementary", { name: "Right sidebar" })
      const look = async (text: string, name: string) => {
        await page
          .getByText(text)
          .first()
          .evaluate((node) => node.scrollIntoView({ block: "start" }))
        if (SHOTS) {
          fs.mkdirSync(SHOTS, { recursive: true })
          await panel.screenshot({ path: `${SHOTS}/${name}.png` })
        }
      }
      await expect(page.getByText("Research-based", { exact: true })).toHaveCount(1)
      await expect(page.getByText("Read on the web", { exact: true })).toHaveCount(0)
      await expect(page.getByText(/^Adds to .*CLAUDE.md:$/)).toHaveCount(1)
      await expect(page.getByRole("button", { name: /^Comment/ })).toHaveCount(0)
      await look("Keep the rules file to a screen", "research-card")
      await expect(page.getByText("What's new from Anthropic and research").first()).toBeVisible()
      await expect(page.getByRole("link", { name: "Keep instruction files short" }).first()).toBeVisible()
      await expect(page.getByText(/www.anthropic.com · published Nov 5 · checked /)).toHaveCount(1)
      await look("What's new from Anthropic and research", "whats-new-section")
      const typing = await openPalette(page)
      await typing.fill("settings")
      await page
        .getByRole("option", { name: /^Settings…/ })
        .first()
        .click()
      const dialog = page.getByRole("dialog", { name: "Settings" })
      await expect(dialog).toBeVisible()
      const search = dialog.getByRole("textbox", { name: "Search settings" })
      await expect(search).toBeVisible()
      await dialog.getByText("Tune", { exact: true }).click()
      await dialog.getByText("Read what's new").first().scrollIntoViewIfNeeded()
      await expect(dialog.getByText("Read what's new").first()).toBeVisible()
      await expect(dialog.getByText("Research model")).toHaveCount(0)
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/setting-off.png` })
      await expect(dialog.getByText("No sites added")).toBeVisible()
      await dialog.getByRole("button", { name: "Add a site…" }).click()
      await dialog.getByPlaceholder("blog.example.org").fill("blog.example.org")
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/add-a-site.png` })
      await page.keyboard.press("Enter")
      await expect(dialog.getByText("blog.example.org", { exact: true })).toBeVisible()
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/site-added.png` })
      await page.keyboard.press("Escape")
      await page.getByRole("link", { name: "How memory notes age" }).click()
      await page.waitForTimeout(500)
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/link-click.png` })
    })
  } finally {
    removed(you)
  }
})

test("Tune-ups: until something was read, what's new says how to switch it on", async () => {
  const you = profile("tnone")
  seedLog(you, [
    eventRow("00000000000000000000000001", NOW - DAY, "mozaic:tune", "moment-noted", {
      moment: {
        kind: "prompt",
        terminal: "terminal:a",
        folder: "/work/acme",
        turn: 1,
        at: String(NOW - DAY),
        words: "keep it short",
        before: null,
        marks: [],
      },
    }),
  ])
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Nothing read yet")).toBeVisible({ timeout: 60_000 })
      await expect(page.getByText(/It reads once a week while Read what's new is on/)).toBeVisible()
      await page.getByText("Nothing read yet").evaluate((node) => node.scrollIntoView({ block: "center" }))
      if (SHOTS) {
        fs.mkdirSync(SHOTS, { recursive: true })
        await page
          .getByRole("complementary", { name: "Right sidebar" })
          .screenshot({ path: `${SHOTS}/whats-new-empty.png` })
      }
    })
  } finally {
    removed(you)
  }
})

const tuneFour = (home: string): ReadonlyArray<readonly [string, string, unknown]> => {
  const rules = path.join(home, ".claude", "CLAUDE.md")
  const edit = (old: string, now: string) => ({ _tag: "edit", path: rules, old, new: now })
  const noted = (id: string, title: string, why: string, extra: object) =>
    proposal(id, title, why, { kind: "rule", change: edit("", `- ${title}.`), ...extra })
  return [
    [
      "mozaic:tune",
      "moment-noted",
      {
        moment: {
          kind: "prompt",
          terminal: "terminal:a",
          folder: "/work/acme",
          turn: 1,
          at: String(NOW - DAY),
          words: "no, stop, don't restart the stack without asking me first",
          before: null,
          marks: [],
        },
      },
    ],
    [
      "mozaic:tune",
      "review-finished",
      {
        review: 1,
        read: 1,
        note: "",
        dropped: [],
        prompt: CONTENT,
        answer: CONTENT,
        proposals: [
          noted("r1-1", "Ask before restarting", "You stopped it on 2 days.", {
            impact: { secondsAWeek: 20, seen: 2, days: 2 },
          }),
          noted("r1-2", "Use bun, not npm", "You corrected the package manager.", {
            impact: { secondsAWeek: 1200, seen: 9, days: 5 },
          }),
          noted("r1-3", "Keep commits small", "Seen once.", { impact: null }),
          noted("r1-4", "Always run the linter", "Applied a while ago.", { impact: null }),
          {
            ...proposal("r1-5", "Retire “Prefer tabs.”", "Nobody needed it.", {
              kind: "tidy",
              quotes: [],
              days: 0,
              change: edit("- Prefer tabs.", ""),
            }),
            tidy: { month: "2026-12", merge: false, reason: "Nobody needed it.", lastCited: null },
          },
        ],
      },
    ],
    [
      "mozaic:tune",
      "tune-up-applied",
      { id: "r1-4", applied: { at: String(NOW - 40 * DAY), files: [], setting: null, archive: null } },
    ],
    [
      "mozaic:tune",
      "review-finished",
      {
        review: 2,
        read: 1,
        note: "",
        dropped: [],
        prompt: CONTENT,
        answer: CONTENT,
        proposals: [],
        outcomes: [
          {
            id: "r1-4",
            outcome: {
              review: 2,
              at: String(NOW - 5_000),
              verdict: "helped",
              reason: "The linter ran before each commit.",
              quotes: [],
            },
          },
        ],
      },
    ],
  ]
}

test("Tune-ups: most time saved first with its line, a verdict on an accepted card, a tidy-up card, and the Applied section folds and remembers", async () => {
  const you = profile("tune-four")
  seedLog(
    you,
    tuneFour(you.env.HOME as string).map(([stream, type, payload], at) =>
      eventRow(String(at + 1).padStart(26, "0"), NOW - 60_000 + at, stream, type, payload),
    ),
  )
  try {
    await inWindow(you, async (page) => {
      await page
        .getByRole("button", { name: /Tune-ups/ })
        .first()
        .click()
      await expect(page.getByText("Use bun, not npm").first()).toBeVisible({ timeout: 60_000 })
      const titles = await page
        .getByText(/^(Use bun, not npm|Ask before restarting|Keep commits small|Retire “Prefer tabs.”)$/)
        .allTextContents()
      expect(titles).toEqual([
        "Use bun, not npm",
        "Ask before restarting",
        "Keep commits small",
        "Retire “Prefer tabs.”",
      ])
      await expect(page.getByText("About 20 min a week · seen 9 times over 5 days")).toBeVisible()
      await expect(page.getByText("Under a minute a week · seen 2 times over 2 days")).toBeVisible()
      await expect(page.getByText("December's tidy-up")).toBeVisible()
      await expect(page.getByRole("button", { name: "Remove it" })).toBeVisible()
      await shot(page, "9-impact-order-and-tidy")
      await page.getByText("The linter ran before each commit.").scrollIntoViewIfNeeded()
      await expect(page.getByText("The linter ran before each commit.")).toBeVisible()
      await expect(page.getByText("Helped", { exact: true }).first()).toBeVisible()
      await shot(page, "10-verdict-on-applied")
      const heading = page.getByRole("button", { name: /Applied/ }).first()
      await heading.click()
      await expect(page.getByText("The linter ran before each commit.")).toBeHidden()
      await shot(page, "11-applied-folded")
      await heading.click()
      await expect(page.getByText("The linter ran before each commit.")).toBeVisible()
    })
  } finally {
    removed(you)
  }
})
