import fs from "node:fs"
import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { allow, fakeClaude, focusedPanel, inWindow, openPalette, profile, removed } from "./mozaic.ts"

const SHOTS = "/tmp/running-command-shots"
const TESTS = "Run the Angular tests"
const TODOS = [
  { content: "Read the pipe", status: "completed", activeForm: "Reading the pipe" },
  { content: "Edit the pipe", status: "completed", activeForm: "Editing the pipe" },
  { content: TESTS, status: "in_progress", activeForm: "Running the Angular tests" },
  { content: "Report back", status: "pending", activeForm: "Reporting back" },
]

const shot = (page: Page, name: string, of = page.locator("section[data-panel]").first()) =>
  of.screenshot({ path: `${SHOTS}/${name}.png` })

test("Running command: Claude's own command shows blue with its time after 5 seconds, its line names the step, and a command run in another terminal says Claude ran it", async () => {
  fs.mkdirSync(SHOTS, { recursive: true })
  let other = ""
  const claude = await fakeClaude(({ prompt, toolResults }) => {
    if (prompt.includes("OWN")) {
      if (toolResults === 0) return { tool: "TodoWrite", input: { todos: TODOS } }
      if (toolResults === 1)
        return { tool: "Bash", input: { command: "sleep 14; echo done", description: TESTS, timeout: 60_000 } }
      return { text: "The tests passed." }
    }
    if (prompt.includes("ELSEWHERE")) {
      if (toolResults === 0)
        return { tool: "mcp__mozaic-act__terminal_run", input: { terminal: other, command: "sleep 8; echo elsewhere" } }
      return { text: "Started it." }
    }
    return { text: "ok" }
  })
  const you = profile("runcmd", { api: claude.url })
  fs.writeFileSync(path.join(you.config, "settings.toml"), '[extensions."mozaic:agent"]\nopen-excerpts = false\n')
  try {
    await inWindow(you, async (page) => {
      const input = page.getByRole("textbox", { name: "Terminal input" })
      const claudes =
        (await page.locator("[data-panel]").filter({ has: input }).first().getAttribute("data-panel")) ?? ""
      const first = page.locator(`[data-panel="${claudes}"]`)
      await focusedPanel(page, first)
      await input.click()
      await page.keyboard.type("@")
      await page.getByRole("textbox", { name: "Claude" }).fill("OWN run the tests")

      await test.step("A command Claude runs itself is blue and counting once it has run 5 seconds", async () => {
        await page.keyboard.press("Enter")
        const status = page.getByRole("status").filter({ hasText: /Step 3 of 4: / })
        const step = page.locator(".tool.running")
        await expect(step.locator(".chip")).toHaveText(/^running · (5|6|7|8|9|1\d)s$/, { timeout: 30_000 })
        await expect(page.locator(".tool-title", { hasText: TESTS }).first()).toBeVisible()
        await shot(page, "running-step", page.locator(".tool-run").last())
        await expect(status.first()).toBeVisible()
        await shot(page, "status-line", status.first())
        await expect(page.locator(".tool.running")).toHaveCount(0, { timeout: 60_000 })
        await expect(page.locator(".tool", { hasText: TESTS }).locator(".chip")).toHaveText("✓")
      })

      await test.step("A command run in another terminal carries from Claude, which opens Claude's terminal", async () => {
        await openPalette(page)
        await page.keyboard.type("New terminal")
        await page.keyboard.press("Enter")
        await expect(page.locator("[data-panel]")).toHaveCount(2, { timeout: 30_000 })
        const panels = await page
          .locator("[data-panel]")
          .evaluateAll((all) => all.map((one) => one.getAttribute("data-panel")))
        other = panels.find((panel) => panel !== claudes) ?? ""
        await focusedPanel(page, first)
        await page.keyboard.type("@")
        await first.getByRole("textbox", { name: "Claude" }).fill("ELSEWHERE run it")
        await page.keyboard.press("Enter")
        await allow(page)
        const there = page.locator(`[data-panel="${other}"]`)
        const chip = there.locator(".from-claude")
        await expect(chip).toBeVisible({ timeout: 120_000 })
        await page.getByRole("button", { name: "Fit all panels" }).click()
        const block = await chip.locator("xpath=ancestor::article[1]").boundingBox()
        if (block) await page.screenshot({ path: `${SHOTS}/from-claude.png`, clip: block })
        await focusedPanel(page, other)
        await chip.click()
        await expect(page.locator(`[data-panel="${claudes}"]`)).toBeVisible()
      })
    })
  } finally {
    await claude.close()
    removed(you)
  }
})
