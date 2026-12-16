import { execFileSync } from "node:child_process"
import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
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
])

const view = JSON.stringify({
  url: PULL_REQUEST,
  title: "Offered",
  state: "OPEN",
  isDraft: false,
  reviewDecision: "CHANGES_REQUESTED",
})

const askingGh = (log: string) => `#!/bin/sh
printf '%s\\n' "$*" >> '${log}'
case "$1 $2" in
  "pr create") echo '${PULL_REQUEST}' ;;
  "pr view") case "$*" in *reviews*) echo '${reviews}' ;; *) echo '${view}' ;; esac ;;
  "api --paginate") echo '${inline}' ;;
  "repo view") echo '{"viewerPermission":"WRITE"}' ;;
  *) exit 1 ;;
esac
`

export const changesAskedFixture = async () => {
  const claude = await fakeClaude(({ prompt, toolResults }) => {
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
  await expect(steps.getByText(/#7 on GitHub · 2 comments/)).toBeVisible({ timeout: 120_000 })
  await expect(sidebar.getByRole("button", { name: "Ask your agent to answer them" })).toBeVisible()
  await expect(sidebar.getByRole("button", { name: "Open on GitHub" })).toBeVisible()
  await shot?.("your-change")
  await page.getByRole("button", { name: /^Inbox/ }).click()
  const inbox = page.getByRole("dialog", { name: "Inbox", exact: true })
  await expect(inbox.getByText("Changes asked on your web PR")).toBeVisible({ timeout: 60_000 })
  await expect(inbox.getByText("2 comments from maintainer")).toBeVisible()
  await expect(inbox.getByRole("button", { name: "Open Your change" })).toBeVisible()
  await shot?.("inbox")
  await page.keyboard.press("Escape")
}
