import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Locator, type Page } from "@playwright/test"
import type { Profile } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const LONG = "DocumentFor: split address, then lay out every line of the payee"

const graph = {
  label: "How does the payee flyout decide?",
  nodes: [
    { id: "flyout", label: "Payee flyout", shape: "round-edges" },
    { id: "judge", label: "API judges payee" },
    { id: "still", label: "Pays defendant?", shape: "rhombus" },
    { id: "again", label: "API judges again", shape: "subroutine" },
    { id: "paydowns", label: "Run's paydowns", shape: "cylinder" },
    { id: "start", label: "Start", shape: "circle" },
    { id: "prepare", label: "Prepare run", shape: "hexagon" },
    { id: "read", label: "Read the body", shape: "parallelogram" },
  ],
  edges: [
    { from: "start", to: "flyout" },
    { from: "flyout", to: "judge", label: "GET" },
    { from: "judge", to: "still" },
    { from: "still", to: "paydowns", label: "no" },
    { from: "still", to: "again", label: "yes, clerk confirms" },
    { from: "again", to: "paydowns", label: LONG },
    { from: "judge", to: "flyout", label: "cancel" },
    { from: "paydowns", to: "prepare", ends: "both" },
    { from: "prepare", to: "read", ends: "none" },
  ],
}

const overlap = (a: { x: number; y: number; width: number; height: number }, b: typeof a) =>
  a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height

const boxOf = async (locator: Locator) => {
  const found = await locator.boundingBox()
  if (!found) throw new Error("it isn't on screen")
  return found
}

export const graphShapes = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-graph-shapes-"))
  try {
    const file = path.join(folder, "shapes.sketch.json")
    fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Shapes", blocks: [{ graph }] }))
    await showSketch(page, you, file)
    const figure = page.getByRole("figure", { name: graph.label })
    await expect(figure).toBeVisible({ timeout: 30_000 })
    await expect(figure.locator(".graph-shape")).toHaveCount(graph.nodes.filter((node) => node.shape).length)
    await expect(figure.locator(".graph-node.s-rhombus")).toHaveCount(1)
    const chips = figure.locator(".graph-edge-label")
    await expect(chips).toHaveCount(5)
    const cut = figure.locator(`.graph-edge-label[data-tip="${LONG}"]`)
    await expect(cut).toHaveText(`${LONG.slice(0, 26)}…`)
    const nodes = await Promise.all((await figure.locator(".graph-node").all()).map(boxOf))
    for (const chip of await chips.all()) {
      const chipBox = await boxOf(chip)
      for (const node of nodes) expect(overlap(chipBox, node)).toBe(false)
    }
    const paths = await figure.locator("path.graph-edge").evaluateAll((all) => all.map((one) => one.getAttribute("d")))
    expect(new Set(paths).size).toBe(paths.length)
    const heads = await figure
      .locator("path.graph-edge")
      .evaluateAll((all) =>
        all.map((one) => [one.getAttribute("marker-start") !== null, one.getAttribute("marker-end") !== null]),
      )
    expect(heads).toContainEqual([true, true])
    expect(heads).toContainEqual([false, false])
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await figure.screenshot({ path: path.join(shots, "graph-shapes.png") })
    }
  } finally {
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
