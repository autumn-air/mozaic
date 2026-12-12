import path from "node:path"
import { expect, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { menuCommand } from "./mozaic.ts"
import { filesIn } from "./paletteFiles.ts"
import { tool } from "./tools.ts"

const field = (page: Page) => page.getByPlaceholder(/^Type a command/)

const summon = async (page: Page) => {
  await menuCommand(page, "find-anything")
  await expect(field(page)).toBeVisible()
  await expect(field(page)).toBeFocused()
  return field(page)
}

const dismissWithEscape = async (page: Page) => {
  await (await summon(page)).press("Escape")
  await expect(field(page)).toHaveCount(0)
}

const addFolder = async (you: Profile, folder: string) => {
  const listed = await tool(you, "reads", "workspace_workspaces", {})
  const workspace = /"workspace"\s*:\s*"([^"]+)"/.exec(listed)?.[1]
  if (!workspace) throw new Error(`no workspace in ${listed}`)
  await tool(you, "acts", "workspace_add_folder", { workspace, folder })
}

const pickFile = async (page: Page) => {
  const typing = await summon(page)
  await typing.fill("/authts")
  await expect(page.getByRole("option", { name: /authorize\.ts/ })).toBeVisible()
  await typing.press("Enter")
  await expect(field(page)).toHaveCount(0)
}

const pickCommand = async (page: Page) => {
  const typing = await summon(page)
  await typing.fill("settings")
  await page
    .getByRole("option", { name: /^Settings…/ })
    .first()
    .click()
  await expect(field(page)).toHaveCount(0)
  await page.keyboard.press("Escape")
}

const keepAnswer = async (page: Page) => {
  const typing = await summon(page)
  await typing.fill("echo reopen kept")
  await page.getByRole("option", { name: "Run in a shell: echo reopen kept" }).click()
  await page.getByRole("button", { name: /^Keep in / }).click()
  await expect(field(page)).toHaveCount(0)
}

export const paletteReopens = async (page: Page, you: Profile, folder: string) => {
  await expect(page.locator(".canvas")).toBeVisible()
  await addFolder(you, folder)
  for (let again = 0; again < 5; again++) await dismissWithEscape(page)
  await pickFile(page)
  await dismissWithEscape(page)
  await pickCommand(page)
  await dismissWithEscape(page)
  await keepAnswer(page)
  for (let again = 0; again < 3; again++) await dismissWithEscape(page)
}

export default async (page: Page, you: Profile) => {
  const folder = path.join(you.root, "home")
  filesIn(folder)
  await paletteReopens(page, you, folder)
}
