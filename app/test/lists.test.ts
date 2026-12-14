import { EditorSelection, EditorState, type StateCommand } from "@codemirror/state"
import { describe, expect, it } from "vitest"
import { continueList, deleteListMarker } from "../src/renderer/lists.ts"

const pressed = (command: StateCommand, written: string) => {
  let state = EditorState.create({
    doc: written.replace("|", ""),
    selection: EditorSelection.cursor(written.indexOf("|")),
  })
  const ran = command({
    state,
    dispatch: (transaction) => {
      state = transaction.state
    },
  })
  if (!ran) return null
  const text = state.doc.toString()
  const { head } = state.selection.main
  return `${text.slice(0, head)}|${text.slice(head)}`
}

describe("continuing a list on Return", () => {
  it("starts the next item with the same marker and indent", () => {
    expect(pressed(continueList, "- milk|")).toBe("- milk\n- |")
    expect(pressed(continueList, "  * eggs|")).toBe("  * eggs\n  * |")
    expect(pressed(continueList, "+ flour|")).toBe("+ flour\n+ |")
  })

  it("counts a numbered list on", () => {
    expect(pressed(continueList, "9. nine|")).toBe("9. nine\n10. |")
    expect(pressed(continueList, "1) one|")).toBe("1) one\n2) |")
  })

  it("starts an unticked box after a checkbox item, ticked or not", () => {
    expect(pressed(continueList, "- [x] done|")).toBe("- [x] done\n- [ ] |")
    expect(pressed(continueList, "- [ ] todo|")).toBe("- [ ] todo\n- [ ] |")
  })

  it("moves the words after the cursor into the new item", () => {
    expect(pressed(continueList, "- milk| eggs")).toBe("- milk\n- |eggs")
  })

  it("ends the list on an empty item, keeping its indent", () => {
    expect(pressed(continueList, "- milk\n- |")).toBe("- milk\n|")
    expect(pressed(continueList, "- milk\n  - [ ] |")).toBe("- milk\n  |")
  })

  it("leaves Return alone outside a list, inside a marker, or with text selected", () => {
    expect(pressed(continueList, "plain|")).toBeNull()
    expect(pressed(continueList, "-milk|")).toBeNull()
    expect(pressed(continueList, "---|")).toBeNull()
    expect(pressed(continueList, "-| milk")).toBeNull()
    const selected = EditorState.create({ doc: "- milk", selection: EditorSelection.range(2, 6) })
    expect(continueList({ state: selected, dispatch: () => undefined })).toBe(false)
  })
})

describe("Backspace after a list marker", () => {
  it("takes the marker away and keeps the indent and the words", () => {
    expect(pressed(deleteListMarker, "- |milk")).toBe("|milk")
    expect(pressed(deleteListMarker, "  - [ ] |")).toBe("  |")
    expect(pressed(deleteListMarker, "3. |three")).toBe("|three")
  })

  it("deletes one character anywhere else", () => {
    expect(pressed(deleteListMarker, "- m|ilk")).toBeNull()
    expect(pressed(deleteListMarker, "plain|")).toBeNull()
  })
})
