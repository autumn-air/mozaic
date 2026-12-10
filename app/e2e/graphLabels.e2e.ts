import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, test } from "@playwright/test"
import { inWindow, profile, removed } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const SHAPES = [
  "rectangle",
  "round-edges",
  "stadium",
  "subroutine",
  "cylinder",
  "circle",
  "asymmetric",
  "rhombus",
  "hexagon",
  "parallelogram",
  "parallelogram-alt",
  "trapezoid",
  "trapezoid-alt",
  "double-circle",
]

const LABELS = ["Bond Codes page", "Wide WWWW MMMM label", "Settings section page"]

const graph = {
  label: "Every shape",
  nodes: SHAPES.flatMap((shape) =>
    LABELS.map((label, at) => ({ id: `${shape}-${at}`, label, detail: at === 2 ? "reads open runs" : null, shape })),
  ),
  edges: [],
}

test("Graph labels: a label that fits a node's widest is drawn whole in every shape", async () => {
  const you = profile("labels")
  const folder = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "mz-labels-")))
  const file = path.join(folder, "labels.sketch.json")
  fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Labels", blocks: [{ graph }] }))
  try {
    await inWindow(you, async (page) => {
      await showSketch(page, you, file)
      const labels = page.locator(".graph .graph-node .graph-label, .graph .graph-node .graph-detail")
      await expect(labels).toHaveCount(SHAPES.length * LABELS.length + SHAPES.length)
      const cut = await labels.evaluateAll((all) =>
        all
          .filter((each) => each.scrollWidth > each.clientWidth + 1)
          .map((each) => `${each.closest(".graph-node")?.className}: ${each.textContent}`),
      )
      expect(cut).toEqual([])
    })
  } finally {
    removed(you)
    fs.rmSync(file, { force: true })
    fs.rmdirSync(folder)
  }
})
