import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { sectionRole } from "../src/renderer/section.ts"

const ROLES = ["title", "section", "subsection", "body", "detail", "label", "code"] as const

const kit = (name: string) => readFileSync(new URL(`../src/renderer/styles/kit/${name}`, import.meta.url), "utf8")

const declared = (css: string) =>
  new Map([...css.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map(([, name = "", value = ""]) => [name, value.trim()]))

const resolved = (tokens: ReadonlyMap<string, string>, value: string): string =>
  value.replace(/var\((--[\w-]+)\)/g, (whole, name: string) => {
    const found = tokens.get(name)
    return found === undefined ? whole : resolved(tokens, found)
  })

describe("the text roles", () => {
  const tokens = declared(kit("tokens.css"))

  it("sit on the 18 / 15 / 13 / 12 ramp", () => {
    expect(Object.fromEntries(ROLES.map((role) => [role, resolved(tokens, `var(--role-${role})`)]))).toEqual({
      title: "600 18px / 1.3 var(--font-ui)",
      section: "600 15px / 1.35 var(--font-ui)",
      subsection: "600 13px / 1.4 var(--font-ui)",
      body: "400 13px / 1.5 var(--font-ui)",
      detail: "400 12px / 1.45 var(--font-ui)",
      label: "600 12px / 1.3 var(--font-ui)",
      code: "400 12px / 1.5 var(--font-mono)",
    })
  })

  it("each have a class that draws in it", () => {
    const classes = kit("roles.css")
    for (const role of ROLES)
      expect(classes).toMatch(new RegExp(`\\.role-${role} \\{[^}]*font: var\\(--role-${role}\\);`))
  })
})

describe("a section's heading", () => {
  it("draws as a section at the top of a page and one level down inside another section's fold", () => {
    expect(sectionRole(0)).toBe("role-section")
    expect(sectionRole(1)).toBe("role-subsection")
    expect(sectionRole(3)).toBe("role-subsection")
  })
})
