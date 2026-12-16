import { describe, expect, it, vi } from "vitest"
import type { Action, Block } from "../src/generated/mozaic_ui.ts"
import { exactKey, failedIn, failureAfter, failureKey, looseKey, placedBeside } from "../src/renderer/actionFailure.ts"

const retry = vi.fn()

const action = (label: string, payload = "{}"): Action =>
  ({ label, request: "r", payload, strm: null, confirm: null, emphasis: null, icon: null, hint: null }) as Action

describe("what a failed action leaves", () => {
  it("keeps the failure with its key and a way to run it again", () => {
    const key = failureKey(action("Make PR"), false)
    expect(failureAfter(undefined, key, false, "boom", retry)).toEqual({ key, form: false, text: "boom", retry })
  })

  it("clears when the same action works", () => {
    const key = exactKey(action("Open"))
    const before = { key, form: false, text: "boom", retry }
    expect(failureAfter(before, key, false, undefined, retry)).toBeUndefined()
  })

  it("stays when another row's action works", () => {
    const before = { key: exactKey(action("Open", '{"a":1}')), form: false, text: "boom", retry }
    expect(failureAfter(before, exactKey(action("Open", '{"a":2}')), false, undefined, retry)).toBe(before)
  })

  it("is replaced by a newer failure", () => {
    const before = { key: exactKey(action("Open")), form: false, text: "boom", retry }
    expect(failureAfter(before, exactKey(action("Refresh")), false, "bang", retry)?.text).toBe("bang")
  })

  it("matches a form's button whatever the fields held", () => {
    const failure = { key: looseKey(action("Save")), form: true, text: "boom", retry }
    expect(failedIn(failure, [action("Save", '{"name":"x"}')])).toBe(true)
    expect(failedIn(failure, [action("Cancel")])).toBe(false)
  })

  it("matches only the row whose action failed", () => {
    const failure = { key: exactKey(action("Open", '{"a":1}')), form: false, text: "boom", retry }
    expect(failedIn(failure, [action("Open", '{"a":1}')])).toBe(true)
    expect(failedIn(failure, [action("Open", '{"a":2}')])).toBe(false)
  })
})

describe("where a failure is drawn", () => {
  const entry = (label: string, payload: string) => ({ actions: [action(label, payload)] })
  const blocks = [
    { _tag: "primary", ...action("Go") },
    { _tag: "listing", entries: [entry("Open", '{"a":1}')] },
    { _tag: "form", buttons: [action("Save")] },
    { _tag: "heading", value: "Hi" },
  ] as unknown as readonly Block[]

  it("is beside a button, a row or a form button that has the action", () => {
    const at = (a: Action, form = false) => ({ key: failureKey(a, form), form, text: "x", retry })
    expect(placedBeside(at(action("Go")), blocks)).toBe(true)
    expect(placedBeside(at(action("Open", '{"a":1}')), blocks)).toBe(true)
    expect(placedBeside(at(action("Save", '{"n":1}'), true), blocks)).toBe(true)
  })

  it("is at the panel's bottom when no block has it", () => {
    expect(placedBeside({ key: exactKey(action("Other")), form: false, text: "x", retry }, blocks)).toBe(false)
  })
})
