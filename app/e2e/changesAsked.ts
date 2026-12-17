import { execFileSync } from "node:child_process"
import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import {
  allow,
  bareUpstream,
  extensionRow,
  extensionsSidebar,
  fakeClaude,
  focusedPanel,
  type Profile,
  removed,
  sdkWithOwn,
} from "./mozaic.ts"

const PULL_REQUEST = "https://github.com/autumn-air/mozaic/pull/7"
const SHIPPED_LABEL = "Open a web page…"
const CLAUDES_LABEL = "Open a page on the web…"
const ASK = "Rename the web panel's menu entry to Open a page on the web"
const OFFER = "mozaic ext offer web --review"
const REVIEW =
  "### Found\\n- nothing\\n### Checked\\n- mozaic test: not run (a fake Claude)\\n### Fixed\\n- nothing\\n### Left\\n- nothing\\n"

const relabel = `sed -i '' 's/${SHIPPED_LABEL}/${CLAUDES_LABEL}/' mozaic.toml && git commit -qam 'Name the web panel ${CLAUDES_LABEL}'`

const reviewIn = (prompt: string) => /write the review to `([^`]+)`/.exec(prompt)?.[1] ?? ""

const reviewAnd = (command: string, review: string) => `printf '${REVIEW}' > '${review}' && ${command} '${review}'`

const reviews = JSON.stringify({
  url: PULL_REQUEST,
  reviews: [{ author: { login: "maintainer" }, state: "CHANGES_REQUESTED", body: "Two things" }],
  comments: [{ id: "IC_1", author: { login: "maintainer" }, body: "Thanks for this", url: `${PULL_REQUEST}#c1` }],
})

const inline = JSON.stringify([
  {
    id: 7,
    user: { login: "maintainer" },
    path: "mozaic.toml",
    line: 72,
    body: "Why this name?",
    html_url: `${PULL_REQUEST}#discussion_r7`,
  },
  {
    id: 8,
    user: { login: "maintainer" },
    path: "README.md",
    line: 3,
    body: "Is this a typo?",
    html_url: `${PULL_REQUEST}#discussion_r8`,
  },
])

const view = JSON.stringify({
  url: PULL_REQUEST,
  title: "Offered",
  state: "OPEN",
  isDraft: false,
  reviewDecision: "CHANGES_REQUESTED",
})

const DRAFTS: Record<string, string> = {
  "7": "Renamed it to match the other entries.",
  "8": "No, it is meant that way.",
}

const askingGh = (log: string) => `#!/bin/sh
printf '%s\\n' "$*" >> '${log}'
previous=
for each in "$@"; do
  case "$previous" in --body-file) cat "$each" >> '${log}.said' ;; esac
  case "$each" in body=@*) cat "\${each#body=@}" >> '${log}.said' ;; esac
  previous="$each"
done
case "$1 $2" in
  "pr comment") echo '${PULL_REQUEST}#c9' ;;
  "api --method") echo '${PULL_REQUEST}#discussion_r9' ;;
  "pr create") echo '${PULL_REQUEST}' ;;
  "pr view") case "$*" in *reviews*) echo '${reviews}' ;; *) echo '${view}' ;; esac ;;
  "api --paginate") echo '${inline}' ;;
  "repo view") echo '{"viewerPermission":"WRITE"}' ;;
  *) exit 1 ;;
esac
`

const drafting = (toolResults: number) => {
  const [comment, text] = Object.entries(DRAFTS)[toolResults] ?? []
  if (comment === undefined || text === undefined) return { text: "Drafted." }
  return {
    tool: "mcp__mozaic-act__devtools_draft_reply",
    input: { name: "web", comment, text },
  }
}

export const changesAskedFixture = async () => {
  const claude = await fakeClaude(({ prompt, toolResults }) => {
    if (prompt.includes("`draft-reply` tool")) return drafting(toolResults)
    if (toolResults > 0) return { text: "Done." }
    if (prompt.includes(OFFER))
      return {
        tool: "Bash",
        input: { command: reviewAnd(OFFER, reviewIn(prompt)), description: "Review the change and offer it" },
      }
    if (prompt.includes(ASK))
      return { tool: "Bash", input: { command: relabel, description: "Rename the panel's entry" } }
    return { text: "ok" }
  })
  const { sdk, own } = sdkWithOwn("web")
  const upstream = bareUpstream()
  execFileSync("git", ["-C", path.join(upstream.root, "mozaic.git"), "branch", "--force", "main", "HEAD"])
  const options = { api: claude.url, sdk, upstream: upstream.url }
  const cleanup = async (you: Profile) => {
    await claude.close()
    removed(you)
    fs.rmSync(path.dirname(path.dirname(own)), { recursive: true, force: true })
    fs.rmSync(upstream.root, { recursive: true, force: true })
  }
  return { options, cleanup }
}

export const changesAsked = async (page: Page, you: Profile, shot?: (name: string) => Promise<void>) => {
  const sidebar = extensionsSidebar(page)
  const steps = sidebar.getByRole("list").filter({ hasText: "Copy made" })
  const copy = path.join(you.config, "extensions/web")
  await page.getByRole("button", { name: "Extensions", exact: true }).click()
  await extensionRow(sidebar, "web").click()
  await sidebar.getByRole("button", { name: "Change it with your agent…" }).click()
  await expect(steps.getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
  const input = page.getByRole("textbox", { name: "Terminal input" })
  await focusedPanel(page, page.locator("[data-panel]").filter({ has: input }))
  await input.click()
  await page.keyboard.type("@")
  await page.getByRole("textbox", { name: "Claude" }).fill(ASK)
  await page.keyboard.press("Enter")
  await allow(page)
  await expect
    .poll(() => fs.readFileSync(path.join(copy, "mozaic.toml"), "utf8").includes(CLAUDES_LABEL), {
      intervals: [50],
      timeout: 60_000,
    })
    .toBe(true)
  fs.writeFileSync(path.join(you.root, "bin", "gh"), askingGh(path.join(you.root, "gh.log")), { mode: 0o755 })
  await sidebar.getByRole("button", { name: "Test", exact: true }).click()
  await expect(sidebar.getByRole("button", { name: "Make a PR…" })).toBeVisible({ timeout: 300_000 })
  await sidebar.getByRole("button", { name: "Make a PR…" }).click()
  await allow(page)
  await expect(steps.getByText(/#7 on GitHub · 3 comments/)).toBeVisible({ timeout: 120_000 })
  await expect(sidebar.getByRole("button", { name: "Ask your agent to answer them" })).toBeVisible()
  await expect(sidebar.getByRole("button", { name: "Open on GitHub" })).toBeVisible()
  await shot?.("your-change")
  await page.getByRole("button", { name: /^Inbox/ }).click()
  const inbox = page.getByRole("dialog", { name: "Inbox", exact: true })
  await expect(inbox.getByText("Changes asked on your web PR")).toBeVisible({ timeout: 60_000 })
  await expect(inbox.getByText("3 comments from maintainer")).toBeVisible()
  await expect(inbox.getByRole("button", { name: "Open Your change" })).toBeVisible()
  await shot?.("inbox")
  await page.keyboard.press("Escape")
}

const said = (you: Profile) => {
  const file = path.join(you.root, "gh.log.said")
  return fs.existsSync(file) ? fs.readFileSync(file, "utf8") : ""
}

export const repliesDrafted = async (
  page: Page,
  you: Profile,
  shot?: (name: string, within?: Locator) => Promise<void>,
) => {
  const sidebar = extensionsSidebar(page)
  await sidebar.getByRole("button", { name: "Ask your agent to answer them" }).click()
  await allow(page)
  await allow(page)
  const panel = page.locator("[data-panel]").filter({ hasText: "Your change to web" }).last()
  const boxes = panel.getByRole("textbox", { name: "Your reply" })
  await expect(panel.getByText("Your agent's draft")).toHaveCount(2, { timeout: 40_000 })
  await expect(boxes).toHaveCount(2)
  await expect(boxes.first()).toHaveValue("Renamed it to match the other entries.")
  await expect(panel.getByText("No draft yet")).toBeVisible()
  await expect(panel.getByRole("button", { name: "Post", exact: true })).toHaveCount(2)
  await focusedPanel(page, panel)
  await shot?.("drafts", panel)
  expect(said(you)).toBe("")
  await boxes.first().fill("Renamed it, and the others to match.")
  await boxes.first().press("Enter")
  expect(said(you)).toBe("")
  await shot?.("edit", panel)
  await panel.getByRole("button", { name: "Post", exact: true }).first().click()
  await expect(panel.getByText("Posted")).toBeVisible({ timeout: 60_000 })
  expect(said(you)).toContain("Renamed it, and the others to match.")
  await panel.getByRole("button", { name: "Write a reply…" }).click()
  await expect(boxes).toHaveCount(2)
  await expect(boxes.first()).toHaveValue("")
  await boxes.first().fill("Thanks for looking.")
  await boxes.first().press("Enter")
  expect(said(you)).not.toContain("Thanks for looking.")
  await panel.getByRole("button", { name: "Post", exact: true }).first().click()
  await expect(panel.getByText("Posted")).toHaveCount(2, { timeout: 60_000 })
  expect(said(you)).toContain("Thanks for looking.")
  await panel.getByRole("button", { name: "Skip" }).click()
  await expect(panel.getByText("Skipped")).toBeVisible({ timeout: 60_000 })
  await expect(panel.getByRole("button", { name: "Post", exact: true })).toHaveCount(0)
  expect(said(you)).not.toContain("No, it is meant that way.")
  await shot?.("answered", panel)
}
