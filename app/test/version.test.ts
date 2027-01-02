import { describe, expect, it } from "vitest"
import { parseVersion } from "../src/main/version.ts"

const version = (numbers: readonly [number, number, number], prerelease: readonly string[] = [], build = "") => ({
  numbers,
  prerelease,
  build,
})

describe("reading a version", () => {
  it.each([
    ["0.2.0", version([0, 2, 0])],
    ["0.2.0-rc.1", version([0, 2, 0], ["rc", "1"])],
    ["0.2.0+abc", version([0, 2, 0], [], "abc")],
    ["0.2.0-rc.1+abc.01", version([0, 2, 0], ["rc", "1"], "abc.01")],
    ["10.20.30-alpha-1.x", version([10, 20, 30], ["alpha-1", "x"])],
  ])("reads %s", (text, parsed) => expect(parseVersion(text)).toEqual(parsed))

  it.each([
    "v0.2.0",
    "0.2",
    "01.2.0",
    "",
    "1.0.0-01",
    "1.0.0-",
    "1.0.0+",
    "1.0.0-rc..1",
    " 1.0.0",
    "1.0.0\n",
    `1.0.0-${"a".repeat(251)}`,
  ])("refuses %j", (text) => expect(parseVersion(text)).toBeNull())

  it("reads 256 characters and no more", () => {
    expect(parseVersion(`1.0.0-${"a".repeat(250)}`)).not.toBeNull()
  })
})
