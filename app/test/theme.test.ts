// @vitest-environment jsdom
import { describe, expect, it } from "vitest"
import { Palette, Roles } from "../src/generated/mozaic_ui.ts"
import { applyTheme, chosenTheme, offeredThemes } from "../src/renderer/themes.ts"

const table = (id: string, appearance: "light" | "dark", roles: Record<string, string> | null = null) => ({
  pkg: "mozaic:canvas",
  table: JSON.stringify({
    id,
    name: id,
    appearance,
    palette: Object.fromEntries(Object.keys(Palette.fields).map((field) => [field, `${id}-${field}`])),
    roles:
      roles === null
        ? null
        : { ...Object.fromEntries(Object.keys(Roles.fields).map((field) => [field, null])), ...roles },
    terminal: {
      ansi: Array.from({ length: 16 }, () => "#111111"),
      foreground: "#eeeeee",
      background: `${id}-terminal`,
      cursor: "#ffffff",
      selection: "#333333",
      dimForeground: "#999999",
    },
  }),
})

const themes = offeredThemes([
  table("frappe", "dark", { syntaxKeyword: "#ff00ff" }),
  table("latte", "light"),
  { pkg: "mozaic:broken", table: "{}" },
])

describe("themes", () => {
  it("come from every extension's [[theme]] tables, leaving out one that doesn't decode", () => {
    expect(themes.map((theme) => theme.id)).toEqual(["frappe", "latte"])
  })

  it("are the one you chose, or follow macOS's light or dark", () => {
    const pick = (theme: string, dark: boolean) =>
      chosenTheme(themes, { theme, light: "latte", dark: "frappe" }, dark)?.id
    expect(pick("latte", true)).toBe("latte")
    expect(pick("system", true)).toBe("frappe")
    expect(pick("system", false)).toBe("latte")
    expect(pick("gone", false)).toBe("latte")
    expect(chosenTheme([], { theme: "frappe", light: "latte", dark: "frappe" }, true)).toBeUndefined()
  })

  it("set the palette and the roles they give, and clear a role the next one leaves out", () => {
    const root = document.createElement("div")
    const [frappe, latte] = themes
    if (!frappe || !latte) throw new Error("both themes decode")
    applyTheme(root, frappe)
    expect(root.style.getPropertyValue("--surface-sunken")).toBe("frappe-surfaceSunken")
    expect(root.style.getPropertyValue("--syntax-keyword")).toBe("#ff00ff")
    expect(root.style.getPropertyValue("--term-bg")).toBe("frappe-terminal")
    expect(root.dataset.theme).toBe("frappe")
    applyTheme(root, latte)
    expect(root.style.getPropertyValue("--syntax-keyword")).toBe("")
    expect(root.style.colorScheme).toBe("light")
  })
})
