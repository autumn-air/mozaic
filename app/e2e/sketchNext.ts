import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import type { Page } from "@playwright/test"
import { expect } from "@playwright/test"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Next design"

const prototype = () => ({
  sketch: 1,
  title: TITLE,
  terminal: REPO,
  blocks: [
    { heading: "1. Layout" },
    {
      tabs: {
        state: "layout",
        label: "Layout",
        options: [
          {
            value: "one",
            label: "One at a time",
            blocks: [
              { text: "One app shows" },
              { action: { label: "Accept", request: "mozaic:sketch/noop", payload: "{}" } },
            ],
          },
          { value: "tiled", label: "Tiled", blocks: [{ text: "Apps tile" }] },
        ],
      },
    },
    { heading: "2. Extras" },
    {
      picks: {
        state: "extras",
        many: true,
        options: [{ value: "keys", label: "Keys", description: "A key per app" }],
      },
    },
    { heading: "3. More" },
    {
      picks: {
        state: "more",
        many: true,
        options: [{ value: "icons", label: "Icons", description: "An icon per app" }],
      },
    },
  ],
})

export const sketchNext = async (page: Page, you: Profile) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-sketch-next-"))
  const file = path.join(folder, "next.sketch.json")
  try {
    fs.writeFileSync(file, JSON.stringify(prototype()))
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    if (!terminal) throw new Error("the window has no panel")
    await tool(you, "acts", "sketch_show", { path: file, terminal })
    const sketch = page.locator("section[data-panel]").filter({ hasText: TITLE }).first()
    await expect(sketch.getByText("One app shows")).toBeVisible({ timeout: 30_000 })
    await focusedPanel(page, sketch)
    await expect(sketch.getByRole("tab", { name: "Layout", exact: true })).toBeVisible()

    await expect(sketch.getByText("Sample", { exact: true })).toBeVisible()
    await sketch.getByRole("button", { name: "Accept", exact: true }).click()
    await expect(sketch.getByText("Only a sample")).toBeVisible({ timeout: 30_000 })

    const note = sketch.getByRole("textbox", { name: "Note" })
    await expect(note).toHaveAttribute("rows", "3")
    await note.fill("only for terminals")

    await sketch.getByRole("button", { name: "Next", exact: true }).click()
    await expect(sketch.getByRole("tab", { name: "✓ Layout" })).toBeVisible({ timeout: 30_000 })
    await expect(sketch.getByRole("checkbox", { name: /Keys/ })).toBeVisible()
    await expect(sketch.getByRole("textbox", { name: "Note" })).toHaveValue("")
    await sketch.getByRole("textbox", { name: "Note" }).fill("a key per app, please")

    await sketch.getByRole("button", { name: "Next", exact: true }).click()
    await expect(sketch.getByRole("checkbox", { name: /Icons/ })).toBeVisible({ timeout: 30_000 })
    await expect(sketch.getByRole("textbox", { name: "Note" })).toHaveValue("")

    await sketch.getByRole("button", { name: "Review", exact: true }).last().click()
    await expect(sketch.getByRole("tab", { name: "✓ Extras" })).toBeVisible({ timeout: 30_000 })
    await expect(sketch.getByText("One at a time")).toBeVisible()
    await expect(sketch.getByText("· passed with Next").first()).toBeVisible()
    await sketch.getByText("Your note").first().click()
    await expect(sketch.getByText("only for terminals")).toBeVisible()
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
