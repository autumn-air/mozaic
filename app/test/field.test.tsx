// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { act, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, describe, expect, it } from "vitest"
import { Field, Input, inputClass } from "../src/renderer/kit/Field.tsx"

const roots: Root[] = []

afterEach(() => {
  for (const root of roots.splice(0)) act(() => root.unmount())
  document.body.innerHTML = ""
})

const drawn = (element: ReactNode) => {
  Reflect.set(globalThis, "IS_REACT_ACT_ENVIRONMENT", true)
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  roots.push(root)
  act(() => root.render(element))
  const field = host.querySelector(".kit-field")
  if (!(field instanceof HTMLElement)) throw new Error("no field")
  return field
}

const byId = (id: string | null | undefined) => (id ? document.getElementById(id) : null)

const describedBy = (element: Element | null) =>
  (element?.getAttribute("aria-describedby") ?? "").split(" ").map((id) => byId(id)?.textContent)

describe("a field", () => {
  it("labels the control it hands its id to, and describes it by its hint", () => {
    const field = drawn(
      <Field label="Port" hint="Where the server listens">
        {(control) => <Input {...control} size="short" />}
      </Field>,
    )
    const input = field.querySelector("input")
    const label = field.querySelector("label.kit-field-label")
    expect(label?.textContent).toBe("Port")
    expect(label?.getAttribute("for")).toBe(input?.id)
    expect(input?.id).not.toBe("")
    expect(describedBy(input)).toEqual(["Where the server listens"])
    expect(input?.hasAttribute("aria-invalid")).toBe(false)
    expect(field.className).toBe("kit-field stacked")
  })

  it("says a problem below the control and marks the control invalid", () => {
    const field = drawn(
      <Field label="Port" problem="Use a number from 1 to 65535">
        {(control) => <Input {...control} />}
      </Field>,
    )
    const input = field.querySelector("input")
    expect(field.querySelector(".kit-field-problem")?.textContent).toBe("Use a number from 1 to 65535")
    expect(input?.getAttribute("aria-invalid")).toBe("true")
    expect(describedBy(input)).toEqual(["Use a number from 1 to 65535"])
  })

  it("names a group of controls with its label and hint", () => {
    const field = drawn(
      <Field label="Font" hint="Family and size" layout="row" group>
        <button type="button">Menlo</button>
        <button type="button">13</button>
      </Field>,
    )
    expect(field.getAttribute("role")).toBe("group")
    expect(byId(field.getAttribute("aria-labelledby"))?.textContent).toBe("Font")
    expect(describedBy(field)).toEqual(["Family and size"])
    expect(field.querySelector(".kit-field-label")?.hasAttribute("aria-hidden")).toBe(false)
    expect(field.className).toBe("kit-field row")
  })

  it("only shows its label when the control says its own name", () => {
    const field = drawn(
      <Field label="Model" layout="inline">
        <button type="button" aria-label="Model: Opus">
          Opus
        </button>
      </Field>,
    )
    expect(field.hasAttribute("role")).toBe(false)
    expect(field.querySelector(".kit-field-label")?.getAttribute("aria-hidden")).toBe("true")
    expect(field.querySelector(".kit-field-control button")?.textContent).toBe("Opus")
    expect(field.className).toBe("kit-field inline")
  })

  it("keeps a class of its place's own", () => {
    const field = drawn(
      <Field label="Bold" layout="row" className="setting nested">
        On
      </Field>,
    )
    expect(field.className).toBe("kit-field row setting nested")
  })
})

describe("a field's text box", () => {
  it("is sized by name and drawn in code type when it holds code", () => {
    expect(inputClass()).toBe("kit-input regular")
    expect(inputClass("wide", true)).toBe("kit-input wide code")
    expect(inputClass("short", false, "name-field")).toBe("kit-input short name-field")
  })
})

describe("the field's styles", () => {
  const read = (file: string) => readFileSync(join(import.meta.dirname, "../src/renderer/styles", file), "utf8")

  it("are the kit's, and the settings rows' and forms' own copies are gone", () => {
    const field = read("kit/field.css")
    for (const rule of [
      ".kit-field {",
      ".kit-field.row {",
      ".kit-field.inline {",
      ".kit-field-label {",
      ".kit-input {",
    ])
      expect(field).toContain(rule)
    const base = read("base.css")
    for (const gone of [
      ".setting-text {",
      ".setting-label {",
      ".setting-control {",
      ".setting-field {",
      ".choice-label {",
    ])
      expect(base).not.toContain(gone)
    expect(read("kit/form.css")).not.toContain(".kit-form-field {")
  })
})
