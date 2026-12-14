import { mkdtempSync, rmSync, writeFileSync } from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { DEFAULT_SIZE, keepOnScreen, MIN_SIZE, readBounds, writeBounds } from "../src/main/bounds.ts"

const folders: string[] = []

const profile = () => {
  const folder = mkdtempSync(path.join(os.tmpdir(), "mozaic-bounds-"))
  folders.push(folder)
  return folder
}

afterEach(() => {
  for (const folder of folders.splice(0)) rmSync(folder, { recursive: true, force: true })
})

const laptop = { x: 0, y: 25, width: 1440, height: 875 }
const beside = { x: 1440, y: 0, width: 1920, height: 1080 }

describe("where the window opens", () => {
  it("opens at the default size when nothing was remembered", () => {
    expect(keepOnScreen(null, [laptop])).toEqual(DEFAULT_SIZE)
  })

  it("puts the window back at the same size and place", () => {
    const saved = { x: 120, y: 80, width: 900, height: 700 }
    expect(keepOnScreen(saved, [laptop])).toEqual(saved)
    expect(keepOnScreen({ ...saved, x: 1600 }, [laptop, beside])).toEqual({ ...saved, x: 1600 })
  })

  it("moves a window back inside the screen it mostly sits on", () => {
    expect(keepOnScreen({ x: 1200, y: 600, width: 900, height: 700 }, [laptop])).toEqual({
      x: 540,
      y: 200,
      width: 900,
      height: 700,
    })
  })

  it("shrinks a window bigger than its screen", () => {
    expect(keepOnScreen({ x: 0, y: 0, width: 3000, height: 2000 }, [laptop])).toEqual({
      x: 0,
      y: 25,
      width: 1440,
      height: 875,
    })
  })

  it("is never smaller than 720 by 480, even from a smaller saved window", () => {
    expect(MIN_SIZE).toEqual({ width: 720, height: 480 })
    expect(keepOnScreen({ x: 10, y: 40, width: 500, height: 300 }, [laptop])).toEqual({
      x: 10,
      y: 40,
      width: 720,
      height: 480,
    })
  })

  it("keeps only the size when its screen is gone, so the system places it", () => {
    expect(keepOnScreen({ x: 2000, y: 100, width: 900, height: 700 }, [laptop])).toEqual({ width: 900, height: 700 })
  })
})

describe("remembering the window", () => {
  it("reads back what was written", () => {
    const folder = profile()
    const bounds = { x: 10, y: 20, width: 900, height: 700 }
    writeBounds(folder, bounds)
    expect(readBounds(folder)).toEqual(bounds)
  })

  it("remembers nothing from a missing, broken, or wrong file", () => {
    const folder = profile()
    expect(readBounds(folder)).toBeNull()
    writeFileSync(path.join(folder, "window-bounds.json"), "{")
    expect(readBounds(folder)).toBeNull()
    writeFileSync(path.join(folder, "window-bounds.json"), '{"x":1,"y":2,"width":"wide","height":4}')
    expect(readBounds(folder)).toBeNull()
  })
})
