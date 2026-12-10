// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import type { Popover } from "../src/generated/mozaic_ui.ts"
import type { Connection } from "../src/renderer/connection.ts"
import { PopoverBlock } from "../src/renderer/PopoverBlock.tsx"
import { keyedMarks, RunMark } from "../src/renderer/RunMark.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
})

const drawn = (element: ReturnType<typeof createElement>) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  return host
}

const running: Popover = {
  text: "2 running",
  marks: ["working", "done", "cancelled", "working"],
  label: "Running in mozaic",
  detail: "2 running · 1 done · 1 stopped",
  query: "running",
}

describe("the running chip", () => {
  it("draws a mark for each item in its order, then its text, and reads out its label and tally", () => {
    const connection = {} as Connection
    const host = drawn(createElement(PopoverBlock, { connection, stream: "terminal:a", pkg: "x", popover: running }))
    const chip = host.querySelector("button.run-chip")
    const marks = [...host.querySelectorAll(".run-marks .run-mark")].map((mark) => mark.className)
    expect(marks).toEqual(["run-mark working", "run-mark done", "run-mark cancelled", "run-mark working"])
    expect(host.querySelector(".run-marks")?.getAttribute("aria-hidden")).toBe("true")
    expect(chip?.textContent).toBe("2 running▾")
    expect(chip?.getAttribute("aria-label")).toBe("Running in mozaic: 2 running · 1 done · 1 stopped")
    expect(chip?.getAttribute("data-tip")).toBe(chip?.getAttribute("aria-label"))
    expect(chip?.getAttribute("aria-haspopup")).toBe("dialog")
    expect(chip?.getAttribute("aria-expanded")).toBe("false")
  })
})

describe("a run mark", () => {
  it("names its state when it stands for a row, and hides when its text says it", () => {
    const said = drawn(createElement(RunMark, { state: "cancelled", said: true })).firstElementChild
    expect([said?.getAttribute("role"), said?.getAttribute("aria-label")]).toEqual(["img", "Stopped by you"])
    const hidden = drawn(createElement(RunMark, { state: "failed" })).firstElementChild
    expect(hidden?.getAttribute("aria-hidden")).toBe("true")
  })

  it("keys repeated states by how many came before", () => {
    expect(keyedMarks(["working", "done", "working"]).map(({ key }) => key)).toEqual([
      "working-1",
      "done-1",
      "working-2",
    ])
  })
})
