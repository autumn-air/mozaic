import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { expect, type Page } from "@playwright/test"
import { mozaic, type Profile } from "./mozaic.ts"
import { showSketch } from "./tools.ts"

const graph = {
  label: "What the payee change did",
  nodes: [
    { id: "flyout", label: "Payee flyout", change: "changed" },
    { id: "judge", label: "API judges payee", shape: "rhombus", change: "added" },
    { id: "old", label: "Old lookup", change: "removed" },
    { id: "same", label: "Run's paydowns", shape: "cylinder" },
  ],
  edges: [
    { from: "flyout", to: "judge", label: "GET", change: "added" },
    { from: "flyout", to: "old", change: "removed" },
    { from: "judge", to: "same" },
  ],
}

const plain = {
  label: "Nothing changed here",
  nodes: [
    { id: "a", label: "One" },
    { id: "b", label: "Two" },
  ],
  edges: [{ from: "a", to: "b" }],
}

const choose = (you: Profile, value: string) =>
  mozaic(you, ["setting", "mozaic:canvas", "graph-changes", JSON.stringify(value)])

export const graphChangesShow = async (page: Page, you: Profile, shots?: string) => {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "mz-graph-changes-"))
  try {
    const file = path.join(folder, "changes.sketch.json")
    fs.writeFileSync(file, JSON.stringify({ sketch: 1, title: "Changes", blocks: [{ graph }, { graph: plain }] }))
    await showSketch(page, you, file)
    const figure = page.getByRole("figure", { name: graph.label })
    await expect(figure).toBeVisible({ timeout: 30_000 })
    const quiet = page.getByRole("figure", { name: plain.label })
    await expect(quiet.locator(".graph-key")).toHaveCount(0)
    await expect(figure.locator(".graph-key-item")).toHaveText(["Added", "Changed", "Removed"])
    await expect(figure).toHaveClass(/tint/)
    await expect(figure.locator(".graph-mark")).toHaveCount(0)
    const removedNode = figure.locator(".graph-node.change-removed .graph-label")
    await expect(removedNode).toHaveCSS("text-decoration-line", "line-through")
    const tinted = await figure
      .locator(".graph-node.change-added .graph-shape-fill")
      .evaluate((one) => getComputedStyle(one).fill)
    const untinted = await figure
      .locator(".graph-node.s-cylinder .graph-shape-fill")
      .evaluate((one) => getComputedStyle(one).fill)
    expect(tinted).not.toBe(untinted)
    if (shots) {
      fs.mkdirSync(shots, { recursive: true })
      await figure.screenshot({ path: path.join(shots, "graph-changes-tint.png") })
    }
    choose(you, "outlines")
    await expect(figure).toHaveClass(/outlines/)
    await expect(figure.locator(".graph-mark")).toHaveText(["~", "+", "−"])
    await expect(figure.locator(".graph-edge-label")).toHaveText(["+ GET", "−"])
    await expect(figure.locator(".graph-key-swatch")).toHaveText(["+", "~", "−"])
    await expect(removedNode).toHaveCSS("text-decoration-line", "line-through")
    if (shots) await figure.screenshot({ path: path.join(shots, "graph-changes-outlines.png") })
  } finally {
    choose(you, "tint")
    fs.rmSync(folder, { recursive: true, force: true })
  }
}
