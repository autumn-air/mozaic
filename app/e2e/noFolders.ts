import fs from "node:fs"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { folderWith } from "./folderPanel.ts"
import type { Profile } from "./mozaic.ts"
import { tool } from "./tools.ts"

const workspaceOf = async (you: Profile) => {
  const listed = await tool(you, "reads", "workspace_workspaces", {})
  const workspace = /"workspace"\s*:\s*"([^"]+)"/.exec(listed)?.[1]
  if (!workspace) throw new Error(`no workspace in ${listed}`)
  return { workspace, folders: [...listed.matchAll(/"(\/[^"]+)"/g)].map((found) => found[1]) }
}

export default async (page: Page, you: Profile, shots?: string) => {
  await expect(page.locator(".canvas")).toBeVisible()
  const { workspace, folders } = await workspaceOf(you)
  for (const folder of folders) await tool(you, "acts", "workspace_remove_folder", { workspace, folder })
  await page.getByRole("navigation", { name: "Left rail" }).getByRole("button", { name: "Files" }).click()
  const files = page.getByRole("complementary", { name: "Left sidebar" })
  await expect(files.getByText("No folders yet")).toBeVisible()
  await expect(files.getByText("Add a folder…")).toHaveCount(0)
  const add = files.getByRole("button", { name: "Add folder" })
  await expect(add).toBeDisabled()
  await expect(files.getByRole("button", { name: "Choose Folder" })).toBeVisible()
  if (shots) {
    fs.mkdirSync(shots, { recursive: true })
    await files.screenshot({ path: path.join(shots, "no-folders.png") })
  }
  const repo = folderWith(path.join(you.root, "home"))
  await files.getByRole("combobox", { name: "Folder" }).fill(repo)
  await files.getByRole("combobox", { name: "Folder" }).press("Enter")
  await add.click()
  await expect(page.locator(`.explorer-root[data-tip="${repo}"]`)).toBeVisible()
  await expect(files.getByText("No folders yet")).toHaveCount(0)
  await expect(files.getByText("Add a folder…")).toBeVisible()
}
