import { describe, expect, it } from "vitest"
import type { Form, Picks } from "../src/generated/mozaic_ui.ts"
import {
  afterSending,
  currentValue,
  draftKey,
  draftValues,
  formPayload,
  mainLast,
  offWhy,
  pickedValues,
  previewPayload,
  startingValues,
  toggled,
} from "../src/renderer/forms.ts"

const SAVE = {
  label: "Save",
  request: "save",
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
}

const form: Form = {
  fields: [
    { name: "text", label: "What happened", input: { _tag: "lines", value: "Say it" }, value: "", segmented: null },
    {
      name: "about",
      label: "About",
      input: { _tag: "choice", value: [{ value: "git", label: "git" }] },
      value: "git",
      segmented: null,
    },
  ],
  buttons: [],
  off: null,
  preview: null,
  anchor: null,
}

const checks: Picks = {
  options: [
    { value: "Lint", label: "Lint", description: "Biome and clippy" },
    { value: "Tests", label: "Tests", description: null },
    { value: "Types", label: "Types", description: null },
  ],
  many: true,
}

const question: Form = {
  fields: [
    { name: "picked", label: "Which checks?", input: { _tag: "picks", ...checks }, value: "[]", segmented: null },
    { name: "other", label: "Other", input: { _tag: "line", value: "Your own answer" }, value: "", segmented: null },
  ],
  buttons: [
    {
      label: "Answer",
      request: "mozaic:agent/answer-question",
      payload: '{"question":"1-1-0","skip":false}',
      strm: null,
      confirm: null,
      emphasis: null,
      icon: null,
      hint: null,
    },
  ],
  off: null,
  preview: null,
  anchor: null,
}

describe("a form", () => {
  it("starts with each field's value and sends them all on top of a button's payload", () => {
    const values = { ...startingValues(form), text: "Show ahead counts" }
    expect(startingValues(form)).toEqual({ text: "", about: "git" })
    expect(JSON.parse(formPayload(form, '{"kind":"issue","text":"old"}', values))).toEqual({
      kind: "issue",
      text: "Show ahead counts",
      about: "git",
    })
  })

  it("sends a number as a number within its range, a switch as a bool, and a path or combo as text", () => {
    const typed: Form = {
      fields: [
        {
          name: "jobs",
          label: "Jobs",
          input: { _tag: "number", min: 1, max: 8, step: null, suffix: null },
          value: "4",
          segmented: null,
        },
        { name: "loud", label: "Loud", input: { _tag: "toggle" }, value: "false", segmented: null },
        { name: "where", label: "Where", input: { _tag: "path", value: "folder" }, value: "", segmented: null },
        {
          name: "model",
          label: "Model",
          input: { _tag: "combo", value: [{ value: "opus", label: "Opus" }] },
          value: "opus",
          segmented: null,
        },
      ],
      buttons: [],
      off: null,
      preview: null,
      anchor: null,
    }
    const values = { ...startingValues(typed), jobs: "99", loud: "true", where: "/tmp/a", model: "mine" }
    expect(JSON.parse(formPayload(typed, "{}", startingValues(typed)))).toEqual({
      jobs: 4,
      loud: false,
      where: "",
      model: "opus",
    })
    expect(JSON.parse(formPayload(typed, "{}", values))).toEqual({
      jobs: 8,
      loud: true,
      where: "/tmp/a",
      model: "mine",
    })
  })

  it("keeps what you set in a number, a switch, a path, and a combo once it's sent", () => {
    const typed: Form = {
      fields: [
        { name: "text", label: "Text", input: { _tag: "line", value: "" }, value: "", segmented: null },
        {
          name: "jobs",
          label: "Jobs",
          input: { _tag: "number", min: null, max: null, step: null, suffix: null },
          value: "4",
          segmented: null,
        },
        { name: "loud", label: "Loud", input: { _tag: "toggle" }, value: "false", segmented: null },
        { name: "where", label: "Where", input: { _tag: "path", value: "folder" }, value: "", segmented: null },
        { name: "model", label: "Model", input: { _tag: "combo", value: [] }, value: "", segmented: null },
      ],
      buttons: [],
      off: null,
      preview: null,
      anchor: null,
    }
    const values = { text: "words", jobs: "6", loud: "true", where: "/tmp/a", model: "mine" }
    expect(afterSending(typed, values)).toEqual({ jobs: "6", loud: "true", where: "/tmp/a", model: "mine" })
  })

  it("empties what you typed once it's sent, keeping what you picked", () => {
    const sent = afterSending(form, { text: "Show ahead counts", about: "terminal" })
    expect(sent).toEqual({ about: "terminal" })
    expect(form.fields.map((field) => currentValue(field, sent))).toEqual(["", "terminal"])
  })

  it("checks and unchecks options in their own order, or picks one alone", () => {
    const lint = toggled(checks, "[]", "Lint")
    const both = toggled(checks, toggled(checks, lint, "Types"), "Tests")
    expect(pickedValues(both)).toEqual(["Lint", "Tests", "Types"])
    expect(pickedValues(toggled(checks, both, "Lint"))).toEqual(["Tests", "Types"])
    expect(pickedValues(toggled({ ...checks, many: false }, '["Tests"]', "Lint"))).toEqual(["Lint"])
    expect(pickedValues("not json")).toEqual([])
  })

  it("clears a one-choice list when its picked option is picked again, and picks another alone", () => {
    const one = { ...checks, many: false }
    expect(toggled(one, '["Lint"]', "Lint")).toBe("[]")
    expect(pickedValues(toggled(one, '["Lint"]', "Tests"))).toEqual(["Tests"])
    expect(pickedValues(toggled(one, "[]", "Lint"))).toEqual(["Lint"])
  })

  it("sends what's picked as a list of the form's own options, and forgets it once sent", () => {
    const values = { picked: '["Tests","Gone"]', other: "and docs" }
    expect(JSON.parse(formPayload(question, question.buttons[0]?.payload ?? "{}", values))).toEqual({
      question: "1-1-0",
      skip: false,
      picked: ["Tests"],
      other: "and docs",
    })
    expect(afterSending(question, values)).toEqual({})
  })

  it("shows what the form now holds once it's sent, such as an answer picked when you go back to it", () => {
    const sent = afterSending(question, { picked: '["Tests"]', other: "" })
    const answered: Form = {
      ...question,
      fields: question.fields.map((field) => (field.name === "picked" ? { ...field, value: '["Tests"]' } : field)),
    }
    expect(answered.fields.map((field) => currentValue(field, sent))).toEqual(['["Tests"]', ""])
  })

  it("keeps a draft for each form by where it is and what its buttons send", () => {
    const other: Form = {
      ...question,
      buttons: question.buttons.map((button) => ({ ...button, payload: '{"question":"2-1-0","skip":false}' })),
    }
    expect(draftKey("terminal:a", "form:1", question)).not.toEqual(draftKey("terminal:a", "form:1", other))
    expect(draftKey("terminal:a", "form:1", question)).toEqual(draftKey("terminal:a", "form:1", question))
  })

  it("greys a button while a field holds the value that rules it out, saying why", () => {
    const send = {
      label: "Send as an issue",
      request: "send",
      payload: "{}",
      strm: null,
      confirm: null,
      emphasis: null,
      icon: null,
      hint: null,
    }
    const change = {
      label: "Change it with your agent",
      request: "change",
      payload: "{}",
      strm: null,
      confirm: null,
      emphasis: null,
      icon: null,
      hint: null,
    }
    const ruled: Form = {
      ...form,
      buttons: [send, change],
      off: [{ request: "change", field: "about", value: "window", why: "Claude changes extensions" }],
    }
    expect(offWhy(ruled, startingValues(ruled), "change")).toBeNull()
    expect(offWhy(ruled, { about: "window" }, "change")).toBe("Claude changes extensions")
    expect(offWhy(ruled, { about: "window" }, "send")).toBeNull()
    expect(offWhy({ ...ruled, fields: [], off: ruled.off }, {}, "change")).toBeNull()
    expect(mainLast(ruled.buttons)).toEqual([change, send])
  })

  it("asks for the preview with the same fields a button would send, and only when it has one", () => {
    const preview = {
      label: "What's sent",
      request: "preview",
      payload: '{"kept":1}',
      strm: null,
      confirm: null,
      emphasis: null,
      icon: null,
      hint: null,
    }
    const previewed: Form = { ...form, preview }
    expect(previewPayload(form, {})).toBeNull()
    expect(JSON.parse(previewPayload(previewed, { text: "Hi" }) ?? "")).toEqual({ kept: 1, text: "Hi", about: "git" })
  })
})

describe("a form whose buttons and values change once it's sent", () => {
  const save = { ...form, buttons: [{ ...SAVE, payload: '{"kind":"file"}' }] }
  const held = { ...save, buttons: [...save.buttons, { ...SAVE, label: "Follow", payload: '{"follow":true}' }] }
  const later = { ...save, fields: save.fields.map((field) => ({ ...field, value: "new" })) }

  it("keeps one draft when a button comes or goes after the first", () => {
    expect(draftKey("s", "form:1", held)).toEqual(draftKey("s", "form:1", save))
  })

  it("shows what you sent while the form's own values stay as they were", () => {
    const draft = { values: { about: "terminal" }, sentFrom: startingValues(save) }
    expect(draftValues(draft, held)).toEqual({ about: "terminal" })
  })

  it("shows the form's own values once they change after sending", () => {
    const draft = { values: { about: "terminal" }, sentFrom: startingValues(save) }
    expect(draftValues(draft, later)).toBeNull()
  })

  it("keeps what you're typing when the values change under it", () => {
    expect(draftValues({ values: { text: "half" }, sentFrom: null }, later)).toEqual({ text: "half" })
    expect(draftValues(null, later)).toBeNull()
  })
})
