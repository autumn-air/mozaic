import { Schema } from "effect"
import { describe, expect, it } from "vitest"
import { WindowHook } from "../src/generated/mozaic_ui.ts"
import { hooksAt } from "../src/renderer/windowHooks.ts"

const hook = (pkg: string, when: string, request: string) => ({
  pkg,
  value: Schema.decodeUnknownSync(WindowHook)({ when, request }),
})

describe("window hooks", () => {
  it("are sent to the extension that declares them, at the moment they name", () => {
    const hooks = [
      hook("mozaic:ask-and-run", "started", "sweep-scratches"),
      hook("mozaic:ask-and-run", "folderChanged", "seat-spare"),
      hook("me:notes", "started", "warm"),
    ]
    expect(hooksAt(hooks, "started")).toEqual([
      { stream: "mozaic:ask-and-run", request: "mozaic:ask-and-run/sweep-scratches" },
      { stream: "me:notes", request: "me:notes/warm" },
    ])
    expect(hooksAt(hooks, "folderChanged")).toEqual([
      { stream: "mozaic:ask-and-run", request: "mozaic:ask-and-run/seat-spare" },
    ])
  })
})
