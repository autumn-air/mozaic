// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { Skeleton } from "../src/renderer/kit/Skeleton.tsx"
import { loadingLabel, SKELETON_AFTER, skeletonRows } from "../src/renderer/waiting.ts"

const roots: Root[] = []

beforeEach(() => {
  vi.useFakeTimers()
})

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
  vi.useRealTimers()
})

const drawn = (element: React.ReactElement) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  return host
}

describe("a skeleton", () => {
  it("says what it waits for to screen readers at once and draws nothing for 300 ms", () => {
    const host = drawn(<Skeleton label="Loading Tune-ups…" />)
    const status = host.querySelector('[role="status"]')
    expect(status?.getAttribute("aria-label")).toBe("Loading Tune-ups…")
    expect(host.querySelectorAll(".kit-skeleton-row")).toHaveLength(0)
    act(() => vi.advanceTimersByTime(SKELETON_AFTER - 1))
    expect(host.querySelectorAll(".kit-skeleton-row")).toHaveLength(0)
  })

  it("then draws its rows, hidden from screen readers, and the words under them", () => {
    const host = drawn(<Skeleton label="Loading Tune-ups…" rows={3} />)
    act(() => vi.advanceTimersByTime(SKELETON_AFTER))
    const rows = host.querySelectorAll(".kit-skeleton-row")
    expect(rows).toHaveLength(3)
    expect([...rows].every((row) => row.getAttribute("aria-hidden") === "true")).toBe(true)
    expect(host.querySelector(".kit-skeleton-note")?.textContent).toBe("Loading Tune-ups…")
  })

  it("draws one bar in a line of text", () => {
    const host = drawn(<Skeleton label="Loading choices…" inline />)
    act(() => vi.advanceTimersByTime(SKELETON_AFTER))
    expect(host.querySelector("span.kit-skeleton.inline i")).not.toBeNull()
    expect(host.querySelectorAll(".kit-skeleton-row")).toHaveLength(0)
  })
})

describe("skeleton rows", () => {
  it("vary their lines so they read as text, the same each time", () => {
    const rows = skeletonRows(5)
    expect(rows.map(({ key }) => key)).toEqual([0, 1, 2, 3, 4])
    expect(new Set(rows.map(({ first }) => first)).size).toBeGreaterThan(1)
    expect(skeletonRows(5)).toEqual(rows)
    expect(skeletonRows(0)).toEqual([])
  })
})

describe("what a skeleton says", () => {
  it("names what it waits for when it knows", () => {
    expect(loadingLabel("Tune-ups")).toBe("Loading Tune-ups…")
    expect(loadingLabel(null)).toBe("Loading…")
    expect(loadingLabel(" ")).toBe("Loading…")
  })
})
