import { expect, test } from "vitest"
import { openAskKey } from "./askKey.ts"

test("two notes on different questions have different keys, so one never shows the other's text", () => {
  const request = "a/request"
  expect(openAskKey(request, '{"key":"layout"}')).not.toBe(openAskKey(request, '{"key":"extras"}'))
  expect(openAskKey(request, '{"key":"layout"}')).toBe(openAskKey(request, '{"key":"layout"}'))
})
