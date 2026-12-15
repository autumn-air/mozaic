import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { extensionRow, extensionsSidebar, focusedPanel, type Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const EXTENSIONS_APP = "app:mozaic:catalog/extensions"
const STEPS = "1. Open Extensions.\\n2. Pick the extension.\\n3. Read what it adds."

const standIn = (you: Profile, picture: string) => {
  const bin = path.join(you.root, "bin")
  const log = path.join(you.root, "claude.log")
  fs.rmSync(path.join(bin, "claude"), { force: true })
  fs.writeFileSync(
    path.join(bin, "claude"),
    `#!/bin/sh
printf '%s\\n' "$*" >> '${log}'
while [ "$#" -gt 0 ]; do [ "$1" = --allowedTools ] && allowed=$2; shift; done
file=/$(printf '%s' "$allowed" | sed -n 's/.*Edit(\\/\\/\\([^)]*\\)).*/\\1/p')
mkdir -p "$(dirname "$file")"
cat > "$file" <<'JSON'
{"sketch":1,"title":"x","blocks":[{"markdown":"${STEPS}"},{"image":{"path":"${picture}","alt":"Extensions as it draws now"}}]}
JSON
printf '%s' '{"is_error":false,"result":"Shows where to look."}'
`,
    { mode: 0o755 },
  )
  return log
}

const asked = (log: string) =>
  fs.existsSync(log)
    ? fs
        .readFileSync(log, "utf8")
        .split("\n")
        .filter((line) => line.includes("/show-me/")).length
    : 0

const inView = async (page: Page, panel: Locator) => {
  const [seen, view] = await Promise.all([panel.boundingBox(), page.locator(".canvas").boundingBox()])
  if (!seen || !view) throw new Error("the answer or the canvas isn't on screen")
  expect(seen.x).toBeGreaterThanOrEqual(view.x - 1)
  expect(seen.y).toBeGreaterThanOrEqual(view.y - 1)
  expect(seen.x + seen.width).toBeLessThanOrEqual(view.x + view.width + 1)
  expect(seen.y + seen.height).toBeLessThanOrEqual(view.y + view.height + 1)
}

const apart = async (beside: Locator, panel: Locator) => {
  const [near, seen] = await Promise.all([beside.boundingBox(), panel.boundingBox()])
  if (!near || !seen) throw new Error("a panel isn't on screen")
  const clear =
    seen.x >= near.x + near.width - 1 ||
    seen.x + seen.width <= near.x + 1 ||
    seen.y >= near.y + near.height - 1 ||
    seen.y + seen.height <= near.y + 1
  expect(clear).toBe(true)
}

export const showMe = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const picture = await tool(you, "reads", "sketch_see_panel", { panel: EXTENSIONS_APP, width: 320 })
  const log = standIn(you, picture)
  const terminal = page
    .locator("section.tp[data-panel]")
    .filter({ has: page.getByRole("textbox", { name: "Terminal input" }) })
    .first()
  await page.evaluate(() => window.resizeTo(1600, 900))
  await page.getByRole("button", { name: "Extensions", exact: true }).click()
  const extensions = extensionsSidebar(page)
  await extensionRow(extensions, "terminal").click({ timeout: 60_000 })
  const lines = extensions.getByRole("button", { name: /^Show me: / })
  await expect(lines.first()).toBeVisible()
  const count = await lines.count()
  expect(count).toBeGreaterThan(0)
  const first = lines.first()
  const label = (await first.getAttribute("aria-label"))?.replace(/^Show me: /, "") ?? ""
  await shot("show-me-lines")

  await terminal.getByRole("textbox", { name: "Terminal input" }).click({ timeout: 15_000 })
  await first.click({ timeout: 15_000 })
  const panel = page.locator("section.tp[data-panel]").filter({ hasText: `Show me · ${label}` })
  await expect(panel).toBeVisible({ timeout: 60_000 })
  await shot("show-me-answer-beside")
  await apart(terminal, panel)
  await expect(async () => inView(page, panel)).toPass({ timeout: 10_000 })
  await expect(panel.getByRole("button", { name: "Ask again" })).toBeVisible()
  await expect(panel.getByRole("img", { name: "Extensions as it draws now" })).toBeVisible()
  expect(asked(log)).toBe(1)
  const sent = fs.readFileSync(log, "utf8")
  for (const pinned of ["--permission-mode dontAsk", "--tools Read,Write", "--model sonnet", "--strict-mcp-config"])
    expect(sent).toContain(pinned)
  expect(sent).not.toContain("Bash(")
  await expect(extensions.getByText("Answered", { exact: true }).first()).toBeVisible()
  await shot("show-me-answer")

  await panel.getByRole("button", { name: /^Close/ }).click()
  await expect(panel).toHaveCount(0)
  await first.click()
  await expect(panel).toBeVisible({ timeout: 60_000 })
  expect(asked(log)).toBe(1)
  await shot("show-me-kept")

  await focusedPanel(page, panel)
  await panel.getByRole("button", { name: "Ask again" }).click()
  await expect.poll(() => asked(log)).toBe(2)
  await expect(panel).toBeVisible()
  await shot("show-me-asked-again")
}

export const whatsNewOpensIt = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  await page.getByRole("button", { name: "What's new", exact: false }).first().click()
  const open = page.getByRole("button", { name: /^Open it: / }).first()
  await expect(open).toBeVisible()
  await expect(open).toHaveText("Open it")
  await expect(page.getByRole("button", { name: /^Show me: / })).toHaveCount(0)
  await shot("whats-new-open-it")
}

export default async (page: Page, you: Profile) => {
  const shots = process.env.SHOW_ME_SHOTS ?? "/tmp/mozaic-shots-show-me"
  await showMe(page, you, shots)
  await whatsNewOpensIt(page, shots)
}
