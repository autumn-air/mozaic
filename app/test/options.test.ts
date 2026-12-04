import { describe, expect, it } from "vitest"
import { grouped } from "../src/renderer/options.ts"

describe("choices", () => {
  it("keep a run of choices from one group together under its heading", () => {
    const choice = (value: string, group: string | null) => ({ value, name: value, description: null, group })
    expect(
      grouped([choice("a", "Calm"), choice("b", "Calm"), choice("c", null)]).map((run) => [
        run.group,
        run.choices.map((c) => c.value),
      ]),
    ).toEqual([
      ["Calm", ["a", "b"]],
      [null, ["c"]],
    ])
  })
})
