// @vitest-environment jsdom
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import type { Action, Block } from "../src/generated/mozaic_ui.ts"
import { buttonNamed, click, closeKits, drawnKit, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(closeKits)

const take = (label: string, request: string): Action => ({
  label,
  request,
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const side = (label: string, text: string) => ({ label, text, language: null })

const conflict = (more: Partial<Extract<Block, { _tag: "conflict" }>> = {}): Block => ({
  _tag: "conflict",
  path: "src/paths.rs",
  index: 1,
  total: 2,
  ours: side("main", "let root = home"),
  theirs: side("fix-agent", "let root = xdg"),
  base: side("before", "let root = old"),
  take: [take("Take ours", "x/ours"), take("Take theirs", "x/theirs"), take("Edit by hand", "x/edit")],
  context: "fn data_dir() {",
  resolved: null,
  ...more,
})

describe("a merge conflict", () => {
  it("shows both sides by name, what was before folded, and where it is", () => {
    const { host } = drawnKit([conflict()])
    expect([...host.querySelectorAll("section")].map((each) => each.getAttribute("aria-label"))).toEqual([
      "Ours, main",
      "Theirs, fix-agent",
      "Before, before",
    ])
    expect(host.querySelector("details")?.open).toBe(false)
    expect(host.querySelector("article")?.getAttribute("aria-label")).toBe("Conflict 1 of 2 in src/paths.rs")
  })

  it("sends the take that was pressed, Edit by hand set apart", async () => {
    const { host, sent } = drawnKit([conflict()])
    expect(buttonNamed(host, "Edit by hand")?.className).toContain("quiet")
    click(buttonNamed(host, "Take theirs"))
    await settled()
    expect(sent.map(({ typ }) => typ)).toEqual(["x/theirs"])
  })

  it("folds to its result once resolved", () => {
    const { host } = drawnKit([conflict({ resolved: side("ours", "let root = home") })])
    expect(host.querySelector("summary")?.textContent).toBe("✓ Resolved: ours src/paths.rs")
    expect(buttonNamed(host, "Take ours")).toBeUndefined()
  })
})
