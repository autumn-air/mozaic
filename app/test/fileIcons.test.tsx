// @vitest-environment jsdom
import { RegistryContext } from "@effect/atom-react"
import { AtomRegistry } from "effect/reactivity"
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { aboutAtom } from "../src/renderer/atoms.ts"
import { lookOf, PathIcon } from "../src/renderer/fileIcons.tsx"
import { markdown } from "../src/renderer/markdown.ts"
import { panelType } from "../src/renderer/panelTypes.tsx"
import { withPathIcons } from "../src/renderer/pathIcons.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (element: ReturnType<typeof createElement>, registry = AtomRegistry.make()) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(createElement(RegistryContext.Provider, { value: registry }, element)))
  return host
}

describe("the icon chosen for a path", () => {
  it("picks a letter badge, a drawn shape, or the plain page from the name", () => {
    expect(lookOf("main.rs")).toEqual({ text: "RS", color: "orange" })
    expect(lookOf("App.tsx")).toEqual({ shape: "atom", color: "cyan" })
    expect(lookOf("README.md")).toEqual({ shape: "markdown", color: "blue" })
    expect(lookOf("Cargo.lock")).toEqual({ shape: "lock", color: "faint" })
    expect(lookOf("notes.unheardof")).toEqual({ shape: "file", color: "faint" })
    expect(lookOf("Makefile")).toEqual({ shape: "file", color: "faint" })
  })

  it("reads only the last part of a path", () => {
    const icon = drawn(createElement(PathIcon, { path: "/repo/src/main.rs" })).querySelector(".ft")
    expect(icon?.textContent).toBe("RS")
  })

  it("draws a folder for a path ending in a slash, and the plain page for an unknown type", () => {
    const folder = drawn(createElement(PathIcon, { path: "/repo/src/" })).querySelector(".ft")
    expect(folder?.classList.contains("dir")).toBe(true)
    const plain = drawn(createElement(PathIcon, { path: "/repo/data.zzz" })).querySelector(".ft svg path")
    expect(plain?.getAttribute("d")).toContain("M9 1.5H4")
  })
})

describe("a file panel's name", () => {
  const about = (key: string | null, name: string) =>
    AtomRegistry.make({ initialValues: [[aboutAtom, new Map([["file:1", { cwd: null, key, name }]])]] })

  it("starts with the icon for its file, in its title, tab, and List row", () => {
    const Name = panelType("mozaic:file").Name
    const host = drawn(createElement(Name, { panel: "file:1", kind: "mozaic:file" }), about("/repo/a.rs", "a.rs"))
    expect(host.querySelector(".ft")?.textContent).toBe("RS")
    expect(host.textContent).toContain("a.rs")
  })

  it("draws no icon for a panel that isn't a file", () => {
    const Name = panelType("mozaic:terminal").Name
    const host = drawn(createElement(Name, { panel: "file:1", kind: "mozaic:terminal" }), about("/repo/a.rs", "zsh"))
    expect(host.querySelector(".ft")).toBeNull()
  })
})

describe("file links in Markdown", () => {
  const shown = (text: string, links = true, codePaths = true) => {
    const holder = document.createElement("div")
    holder.append(markdown(text))
    withPathIcons(holder, { links, codePaths })
    return holder
  }

  it("get the icon before a linked path and before a path in code", () => {
    const holder = shown("See [the file](src/main.rs) and `docs/guide.md:12`.")
    const icons = [...holder.querySelectorAll(".ft")]
    expect(icons.map((each) => each.textContent)).toEqual(["RS", ""])
    expect(icons[0]?.nextElementSibling?.tagName).toBe("A")
    expect(icons[1]?.nextElementSibling?.classList.contains("path")).toBe(true)
  })

  it("leave web links and plain code alone, and follow the settings", () => {
    expect(shown("[site](https://example.com) and `npm`").querySelector(".ft")).toBeNull()
    expect(shown("[a](a.rs) `b.rs`", false, false).querySelector(".ft")).toBeNull()
    expect(shown("[a](a.rs) `b.rs`", true, false).querySelectorAll(".ft").length).toBe(1)
  })

  it("keeps the code's own text, so clicking it still opens the path", () => {
    expect(shown("`src/main.rs`").querySelector("code.path")?.textContent).toBe("src/main.rs")
  })
})
