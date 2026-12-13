// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import type { Banner } from "../src/generated/mozaic_ui.ts"
import { BannerView } from "../src/renderer/KitPage.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const banner = (more: Partial<Banner>): Banner => ({
  tone: "bad",
  title: "queue didn't load",
  detail: "Its wit folder has no .wit files.",
  output: null,
  primary: null,
  actions: [],
  details: null,
  ...more,
})

const drawn = (value: Banner) => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(<BannerView banner={value} pending={undefined} onAct={vi.fn()} />))
  return host
}

describe("a banner's details", () => {
  it("fold behind their label, closed, with the text inside", () => {
    const host = drawn(banner({ details: { label: "Details", text: "your extension in /x didn't load" } }))
    const folded = host.querySelector("details")
    expect(folded?.querySelector("summary")?.textContent).toBe("Details")
    expect(folded?.hasAttribute("open")).toBe(false)
    expect(folded?.textContent).toContain("your extension in /x didn't load")
  })

  it("are left out when there are none", () => {
    expect(drawn(banner({})).querySelector("details")).toBeNull()
  })
})
