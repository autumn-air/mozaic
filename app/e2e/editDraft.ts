import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { focusedPanel, type Profile, REPO } from "./mozaic.ts"
import { tool } from "./tools.ts"

const TITLE = "Review of #412"
const DRAFT = "Should this ask the server whether the file arrived before sending it again?"
export const EDITED = "Ask the server first, then resend."

const review = () => ({
  sketch: 1,
  title: TITLE,
  terminal: REPO,
  blocks: [
    { markdown: "One finding on the upload retry." },
    { heading: "1. A retry can send the file twice" },
    { markdown: "A drop after the last byte sends it again." },
    {
      tabs: {
        state: "first",
        label: "Twice",
        options: [
          {
            value: "post",
            label: "Post as a comment (recommended)",
            blocks: [
              {
                ask: {
                  label: "Comment",
                  draft: true,
                  "open-text": DRAFT,
                  asked: { request: "mozaic:sketch/draft", payload: {}, field: "text", placeholder: "Your wording" },
                },
              },
            ],
          },
          { value: "leave", label: "Leave it" },
        ],
      },
    },
  ],
})

export const editDraft = async (page: Page, you: Profile, shots?: string) => {
  const shot = shotsTo(page, shots)
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-edit-draft-"))
  const file = path.join(folder, "review.sketch.json")
  try {
    fs.writeFileSync(file, JSON.stringify(review()))
    const terminal = await page.locator("section[data-panel]").first().getAttribute("data-panel")
    if (!terminal) throw new Error("the window has no panel")
    await tool(you, "acts", "sketch_show", { path: file, terminal })
    const sketch = page.locator("section[data-panel]").filter({ hasText: TITLE }).first()
    await expect(sketch.getByText(DRAFT)).toBeVisible({ timeout: 30_000 })
    await focusedPanel(page, sketch)
    await expect(sketch.getByRole("textbox", { name: "Comment" })).toHaveCount(0)
    await shot("before")

    await sketch.getByRole("button", { name: /^Comment:/ }).click()
    const box = sketch.getByRole("textbox", { name: "Comment" })
    await expect(box).toHaveValue(DRAFT)
    await expect(box).toBeFocused()
    await box.fill(EDITED)
    await shot("editing")

    await sketch.getByRole("heading", { name: /A retry can send/ }).click()
    await expect(sketch.getByRole("textbox", { name: "Comment" })).toHaveCount(0)
    await expect(sketch.getByText(EDITED)).toBeVisible()
    await shot("after")

    await sketch.getByRole("button", { name: "Review", exact: true }).last().click()
    await sketch.getByRole("button", { name: "Send my picks" }).click()
    await expect(sketch.getByText(/sent/i).first()).toBeVisible({ timeout: 30_000 })
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
