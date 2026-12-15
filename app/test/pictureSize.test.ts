import { describe, expect, it } from "vitest"
import { cornerIsIcon, drawnSize, isRetina } from "../src/renderer/pictureSize.ts"

const chunk = (type: string, data: number[]) => [
  0,
  0,
  0,
  data.length,
  ...[...type].map((letter) => letter.charCodeAt(0)),
  ...data,
  0,
  0,
  0,
  0,
]

const png = (perMeter: number | undefined) => {
  const header = chunk("IHDR", [0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0])
  const be = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
  const physical = perMeter === undefined ? [] : chunk("pHYs", [...be(perMeter), ...be(perMeter), 1])
  return new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, ...header, ...physical, ...chunk("IDAT", [1])])
}

const jpeg = (units: number, density: number) =>
  new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0, 16, 0x4a, 0x46, 0x49, 0x46, 0, 1, 1, units, density >> 8, density & 255])

describe("telling a Retina picture", () => {
  it("is one whose PNG says 144 dpi, as macOS screenshots do", () => {
    expect(isRetina(png(5669), "Screenshot.png")).toBe(true)
  })

  it("is not one at 72 dpi, or with no density", () => {
    expect(isRetina(png(2835), "a.png")).toBe(false)
    expect(isRetina(png(undefined), "a.png")).toBe(false)
  })

  it("is one whose JPEG says 144 dots per inch", () => {
    expect(isRetina(jpeg(1, 144), "a.jpg")).toBe(true)
    expect(isRetina(jpeg(1, 72), "a.jpg")).toBe(false)
  })

  it("is one named @2x, whatever its bytes", () => {
    expect(isRetina(new Uint8Array([1, 2, 3]), "logo@2x.png")).toBe(true)
    expect(isRetina(new Uint8Array([1, 2, 3]), "logo.png")).toBe(false)
  })
})

describe("the size a picture draws at", () => {
  const room = { width: 800, height: 400 }

  it("is its pixels, halved when it is a Retina picture", () => {
    expect(drawnSize({ width: 600, height: 300 }, false, room)).toEqual({ width: 600, height: 300 })
    expect(drawnSize({ width: 1200, height: 600 }, true, room)).toEqual({ width: 600, height: 300 })
  })

  it("keeps its shape when the room is narrower or shorter", () => {
    expect(drawnSize({ width: 1600, height: 400 }, false, room)).toEqual({ width: 800, height: 200 })
    expect(drawnSize({ width: 400, height: 2000 }, false, room)).toEqual({ width: 80, height: 400 })
  })
})

describe("the corner button's label", () => {
  it("shrinks to the icon on a picture too narrow for the words, and waits for a size", () => {
    expect(cornerIsIcon(50)).toBe(true)
    expect(cornerIsIcon(159)).toBe(true)
    expect(cornerIsIcon(160)).toBe(false)
    expect(cornerIsIcon(undefined)).toBe(false)
  })
})
