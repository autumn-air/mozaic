import { execFileSync } from "node:child_process"
import fs from "node:fs"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

type Nested = readonly [string, string, string]

export const nestedFolders = (home: string): Nested => {
  const outer = path.join(home, "source")
  const middle = path.join(outer, "Acme")
  const inner = path.join(middle, "Finance")
  fs.mkdirSync(inner, { recursive: true })
  fs.writeFileSync(path.join(inner, "Program.cs"), "class Program {}\n")
  for (const repo of [outer, middle, inner]) {
    execFileSync("git", ["init", "-q", "-b", "main"], { cwd: repo })
    execFileSync("git", ["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x"], {
      cwd: repo,
    })
  }
  return [outer, middle, inner]
}

const workspaceOf = async (you: Profile) => {
  const listed = await tool(you, "reads", "workspace_workspaces", {})
  const workspace = /"workspace"\s*:\s*"([^"]+)"/.exec(listed)?.[1]
  if (!workspace) throw new Error(`no workspace in ${listed}`)
  return workspace
}

const rootsOf = (page: Page) => page.locator(".explorer-root")

export const removeFolders = async (page: Page, you: Profile, folders: Nested) => {
  await expect(page.locator(".canvas")).toBeVisible()
  const workspace = await workspaceOf(you)
  for (const folder of folders) await tool(you, "acts", "workspace_add_folder", { workspace, folder })
  await page.getByRole("textbox", { name: "Terminal input" }).click()
  await page.keyboard.type(`cd '${folders[2]}'`)
  await page.keyboard.press("Enter")
  await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Files" }).click()
  await expect(rootsOf(page)).toHaveCount(folders.length)
  const [outer, middle, inner] = folders
  const removeFrom = async (row: Locator, folder: string, left: number) => {
    await row.click({ button: "right" })
    await page.getByRole("menuitem", { name: "Remove from Files" }).click()
    await expect(page.locator(`.explorer-root[data-tip="${folder}"]`)).toHaveCount(0)
    await expect(rootsOf(page)).toHaveCount(left)
  }
  const rootRow = (folder: string) => page.locator(`.explorer-root[data-tip="${folder}"] .root-name`)
  await removeFrom(page.locator(`.tree-entry[data-tip="${middle}"]`), middle, 2)
  await removeFrom(rootRow(outer), outer, 1)
  await removeFrom(rootRow(inner), inner, 0)
  await page.waitForTimeout(2000)
  await expect(rootsOf(page)).toHaveCount(0)
  expect(await tool(you, "reads", "workspace_workspaces", {})).not.toContain("source")
}

export default async (page: Page, you: Profile) => removeFolders(page, you, nestedFolders(path.join(you.root, "home")))
