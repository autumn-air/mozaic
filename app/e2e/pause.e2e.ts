import { expect, test } from "@playwright/test"
import { openedInbox } from "./inbox.ts"
import { fakeClaude, inWindow, profile, removed } from "./mozaic.ts"

test("Pause: it sits right before Stop while a turn runs, the bar reads Paused with Resume in Stop's place once the running step finishes, and Resume carries on and clears the Inbox line", async () => {
  const claude = await fakeClaude(({ toolResults }) =>
    toolResults > 0 ? { text: "Done." } : { tool: "Bash", input: { command: "sleep 14", description: "wait" } },
  )
  const you = profile("pause", { api: claude.url })
  try {
    await inWindow(you, async (page) => {
      await page.getByRole("textbox", { name: "Terminal input" }).click()
      await page.keyboard.type("@")
      const field = page.getByRole("textbox", { name: "Claude" })
      await expect(field).toBeVisible({ timeout: 120_000 })
      await field.fill("Do the slow thing")
      await page.keyboard.press("Enter")

      const row = page.getByRole("toolbar", { name: /status/ }).first()
      const pause = row.getByRole("button", { name: "Pause", exact: true })
      const stop = row.getByRole("button", { name: /^Stop/ })
      await expect(pause).toBeVisible({ timeout: 240_000 })
      await expect(stop).toBeVisible()
      await expect
        .poll(async () => {
          const names = await row
            .getByRole("button")
            .evaluateAll((buttons) =>
              buttons.map((button) => button.getAttribute("aria-label") ?? button.textContent?.trim() ?? ""),
            )
          const at = names.findIndex((name) => name === "Pause")
          return at >= 0 && /^Stop/.test(names[at + 1] ?? "")
        })
        .toBe(true)

      await pause.click()
      await expect(row.getByText("Paused, you paused it")).toBeVisible({ timeout: 60_000 })
      const resume = row.getByRole("button", { name: "Resume", exact: true })
      await expect(resume).toBeVisible()
      await expect(stop).toHaveCount(0)
      await expect(pause).toHaveCount(0)

      const inbox = await openedInbox(page)
      await expect(inbox.getByText(/is paused, you paused it/)).toBeVisible({ timeout: 30_000 })
      await page.keyboard.press("Escape")

      await resume.click()
      await expect(page.getByText("Done.")).toBeVisible({ timeout: 240_000 })
      await expect(row.getByText(/^Paused/)).toHaveCount(0)
      const after = await openedInbox(page)
      await expect(after.getByText(/is paused, you paused it/)).toHaveCount(0)
    })
  } finally {
    await claude.close()
    removed(you)
  }
})
