import path from "node:path"
import { expect, type Page, test } from "@playwright/test"
import { extensionRow, extensionsSidebar, inWindow, type Profile, profile, removed } from "./mozaic.ts"

const NAME = "pr-watch"

const opened = async (page: Page) => {
  await page.getByRole("button", { name: "Extensions", exact: true }).click()
  const sidebar = extensionsSidebar(page)
  await expect(sidebar).toBeVisible()
  return sidebar
}

const makes = (you: Profile) =>
  inWindow(you, async (page) => {
    const extensions = await opened(page)
    await extensions.getByRole("button", { name: "New extension" }).click()
    await extensions.getByRole("textbox", { name: "Name" }).fill(NAME)
    await extensions.getByRole("button", { name: "Create" }).click()

    const its = extensionsSidebar(page)
    const steps = its.getByRole("list").filter({ hasText: "Ready to share" })
    await expect(steps.getByText(/^Built in/)).toBeVisible({ timeout: 240_000 })
    await expect(its.getByRole("heading", { name: NAME, exact: true })).toBeVisible()
    await expect(its.getByRole("button", { name: /^On its way to the store/ })).toHaveAttribute("aria-expanded", "true")
    await its.getByRole("button", { name: "Test", exact: true }).first().click()
    await expect(steps.getByText(/passed/)).toBeVisible({ timeout: 300_000 })
    await expect(its.getByRole("button", { name: "List it in the store…" })).toBeVisible()
    await expect(steps.getByText(/^Missing:|^Not checked yet/)).toBeVisible({ timeout: 120_000 })
  })

const installs = (them: Profile, from: string) =>
  inWindow(them, async (page) => {
    const extensions = await opened(page)
    await extensions.getByRole("button", { name: "New extension" }).click()
    await extensions.getByRole("button", { name: "Add from a git URL…" }).click()
    await extensions.getByRole("textbox", { name: "Its git URL" }).fill(`file://${from}`)
    await extensions.getByRole("button", { name: "Check it" }).click()
    await extensions.getByRole("button", { name: "Build and review" }).click({ timeout: 60_000 })
    await extensions.getByRole("button", { name: "Add it" }).click({ timeout: 240_000 })
    await expect(extensions.getByText(/^Added from/)).toBeVisible({ timeout: 60_000 })
    await extensions.getByRole("button", { name: "All extensions" }).click()
    await extensionRow(extensions, NAME).click({ timeout: 60_000 })
    await expect(extensions.getByRole("heading", { name: NAME, exact: true })).toBeVisible()
  })

test("Build: a new extension from a template shows in the app, passes mozaic test, and another developer installs it from its git URL", async () => {
  const you = profile("build")
  const them = profile("install")
  try {
    await makes(you)
    await installs(them, path.join(you.config, "extensions", NAME))
  } finally {
    removed(you)
    removed(them)
  }
})
