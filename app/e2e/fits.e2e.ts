import { expect, test } from "@playwright/test"
import {
  dockedRight,
  fitSketch,
  narrowFolds,
  narrowLeavesOut,
  narrowTables,
  narrowWraps,
  sizedTo,
  sketchGone,
  sketchPanel,
  wideKeepsAll,
  wideKeepsRows,
  wideShowsAll,
  wideTables,
} from "./fits.ts"
import { focusedPanel, inWindow, profile, removed } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

test("Fits: a panel lays its blocks out for its own width, on the canvas and in a sidebar", async () => {
  const you = profile("fits")
  const made = fitSketch()
  try {
    await inWindow(you, async (page) => {
      await showSketch(page, you, made.file)
      const sketch = sketchPanel(page, "Fits")
      await expect(sketch).toBeVisible()
      await page.getByRole("button", { name: "Fit all panels" }).click()
      await sizedTo(sketch, 800)
      await focusedPanel(page, sketch)
      await wideShowsAll(sketch)
      await wideTables(sketch)
      await wideKeepsRows(sketch)
      await wideKeepsAll(sketch)
      await sizedTo(sketch, 300)
      await narrowFolds(page, sketch)
      await narrowTables(sketch)
      await narrowWraps(sketch)
      await narrowLeavesOut(sketch)
      await sizedTo(sketch, 800)
      const docked = await dockedRight(page, sketch, 280)
      await narrowFolds(page, docked)
      await narrowTables(docked)
    })
  } finally {
    removed(you)
    sketchGone(made)
  }
})
