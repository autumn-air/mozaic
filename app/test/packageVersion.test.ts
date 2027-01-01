import { describe, expect, it } from "vitest"
import { packageVersion } from "../../scripts/packageVersion.ts"

const commit = "ebc68aef1234"
const app = "0.1.0"

describe("the version a packaged Mozaic gets", () => {
  it("is the one asked for, with the commit it was built from", () => {
    expect(packageVersion({ asked: "0.2.0-rc.1", app, commit })).toBe("0.2.0-rc.1+ebc68aef1234")
  })

  it.each([undefined, ""])("is the app's own when none is asked for (%j)", (asked) => {
    expect(packageVersion({ asked, app, commit })).toBe("0.1.0+ebc68aef1234")
  })

  it("keeps build metadata that is already there", () => {
    expect(packageVersion({ asked: "0.2.0+mine", app, commit })).toBe("0.2.0+mine")
  })

  it("has no build metadata outside a git repository", () => {
    expect(packageVersion({ asked: "0.2.0", app, commit: null })).toBe("0.2.0")
  })

  it.each(["banana", "v0.2.0", "0.2"])("is refused when it isn't a version (%s)", (asked) => {
    expect(() => packageVersion({ asked, app, commit })).toThrow(
      `scripts/package: "${asked}" isn't a version like 0.2.0 or 0.2.0-rc.1`,
    )
  })
})
