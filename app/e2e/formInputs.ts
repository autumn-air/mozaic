import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const TITLE = "Form inputs page"
const OTHER = "Opened by a path field"

const field = (name: string, label: string, input: unknown, value: string) => ({ name, label, input, value })

const formOf = () => ({
  form: {
    fields: [
      field("jobs", "Jobs at once", { number: { min: 1, max: 8, suffix: "jobs" } }, "4"),
      field("loud", "Say it loudly", "toggle", "false"),
      field("where", "Folder", { path: "folder" }, ""),
      field(
        "editor",
        "Editor",
        {
          combo: [
            { value: "zed", label: "Zed" },
            { value: "helix", label: "Helix" },
          ],
        },
        "zed",
      ),
    ],
    buttons: [{ label: "Open it", request: "mozaic:sketch/show", payload: {} }],
  },
})

const pathForm = () => ({
  form: {
    fields: [field("path", "Sketch to open", { path: "file" }, "")],
    buttons: [{ label: "Open it", request: "mozaic:sketch/show", payload: {} }],
  },
})

const lookForm = () => ({
  form: {
    fields: [field("cwd", "Folder to look in", { path: "folder" }, "")],
    buttons: [{ label: "Look", request: "mozaic:sketch/look", payload: {} }],
  },
})

const sketch = (title: string, blocks: readonly object[]) =>
  JSON.stringify({ sketch: 1, title, terminal: REPO, blocks })

export const formInputs = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-form-"))
  const other = path.join(folder, "other.sketch.json")
  const file = path.join(folder, "inputs.sketch.json")
  fs.writeFileSync(other, sketch(OTHER, [{ headline: { title: OTHER } }]))
  fs.writeFileSync(file, sketch(TITLE, [{ headline: { title: TITLE } }, formOf()]))
  try {
    await showSketch(page, you, file)
    const panel = page.locator("section[data-panel]").filter({ hasText: "Say it loudly" }).first()
    await expect(panel).toBeVisible()
    await focusedPanel(page, panel)

    const jobs = panel.getByRole("spinbutton", { name: "Jobs at once" })
    await expect(jobs).toHaveValue("4")
    await panel.getByRole("button", { name: "More Jobs at once" }).click()
    await expect(jobs).toHaveValue("5")
    await jobs.fill("99")
    await jobs.press("Enter")
    await expect(jobs).toHaveValue("8")
    await expect(panel.getByRole("button", { name: "More Jobs at once" })).toBeDisabled()

    const loud = panel.getByRole("switch", { name: "Say it loudly" })
    await expect(loud).toHaveAttribute("aria-checked", "false")
    await loud.click()
    await expect(loud).toHaveAttribute("aria-checked", "true")

    await expect(panel.getByRole("button", { name: "Choose Folder" })).toBeVisible()
    const editor = panel.getByRole("combobox", { name: "Editor" })
    await expect(editor).toHaveValue("zed")
    await editor.fill("helix")
    await expect(page.getByRole("option", { name: /Helix/ })).toBeVisible()
    await editor.fill("my own")
    await editor.press("Enter")
    await expect(editor).toHaveValue("my own")
    await shot("form-inputs")

    await panel.getByRole("button", { name: "Open it" }).first().click()
    await expect(panel.getByText(/request isn't valid: .*unknown key/)).toBeVisible()

    const second = path.join(folder, "second.sketch.json")
    fs.writeFileSync(second, sketch("Path sender", [{ headline: { title: "Path sender" } }, pathForm()]))
    await showSketch(page, you, second)
    const sender = page.locator("section[data-panel]").filter({ hasText: "Path sender" }).last()
    await focusedPanel(page, sender)
    const where = sender.getByRole("combobox", { name: "Sketch to open" })
    await where.fill(other)
    await where.press("Enter")
    await sender.getByRole("button", { name: "Open it" }).last().click()
    await expect(page.locator("section[data-panel]").filter({ hasText: OTHER }).first()).toBeVisible()
    const third = path.join(folder, "third.sketch.json")
    fs.writeFileSync(third, sketch("Folder looker", [{ headline: { title: "Folder looker" } }, lookForm()]))
    await showSketch(page, you, third)
    const looker = page.locator("section[data-panel]").filter({ hasText: "Folder looker" }).last()
    await focusedPanel(page, looker)
    const folderBox = looker.getByRole("combobox", { name: "Folder to look in" })
    await folderBox.fill(folder)
    await folderBox.press("Enter")
    await looker.getByRole("button", { name: "Look", exact: true }).click()
    await expect(looker.getByRole("button", { name: "Look", exact: true })).toBeEnabled()
    await expect(folderBox).toHaveValue(folder)
    await shot("form-inputs-sent")
  } finally {
    fs.rmSync(file, { force: true })
    fs.rmSync(other, { force: true })
    fs.rmSync(path.join(folder, "third.sketch.json"), { force: true })
    fs.rmSync(path.join(folder, "second.sketch.json"), { force: true })
    fs.rmdirSync(folder)
  }
}

export default (page: Page, you: Profile) => formInputs(page, you, process.env.FORM_INPUTS_SHOTS)
