// @vitest-environment jsdom
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import type { Block } from "../src/generated/mozaic_ui.ts"
import { appPopoverAtom, appWantedAtom } from "../src/renderer/atoms.ts"
import { buttonNamed, click, closeKits, drawnKit, settled, stubBrowser } from "./kitHarness.ts"

beforeAll(stubBrowser)
afterEach(closeKits)

const button = (request: string): Block => ({
  _tag: "action",
  label: "Go",
  request,
  payload: "{}",
  strm: null,
  confirm: null,
  emphasis: null,
  icon: null,
  hint: null,
})

const afterPressing = async (pkg: string, request: string) => {
  const { host, sent, registry } = drawnKit([button(request)], () => null, pkg)
  registry.mount(appWantedAtom)
  registry.mount(appPopoverAtom)
  registry.set(appPopoverAtom, "mozaic:attention/inbox")
  click(buttonNamed(host, "Go"))
  await settled()
  expect(sent.map(({ typ }) => typ)).toEqual([request])
  return { wanted: registry.get(appWantedAtom), popover: registry.get(appPopoverAtom) }
}

const LEFT_ALONE = { wanted: null, popover: "mozaic:attention/inbox" }

describe("a button whose answer is a page in Extensions", () => {
  it("brings Extensions forward from the Inbox or any other app, out from under the popover", async () => {
    for (const request of ["mozaic:catalog/show", "mozaic:devtools/preview-extension-update"])
      expect(await afterPressing("mozaic:attention", request)).toEqual({
        wanted: "mozaic:catalog/extensions",
        popover: null,
      })
  })

  it("leaves Extensions as it is from its own pages, and other buttons leave it where it is", async () => {
    expect(await afterPressing("mozaic:catalog", "mozaic:catalog/show")).toEqual(LEFT_ALONE)
    expect(await afterPressing("mozaic:attention", "mozaic:devtools/fix-load")).toEqual(LEFT_ALONE)
  })
})
