import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"
import { decodeFrame, splitAttached } from "../src/renderer/frame.ts"

const fixture = JSON.parse(readFileSync(new URL("fixtures/frame.json", import.meta.url), "utf8"))
const bytes = new Uint8Array(Buffer.from(fixture.hex, "hex"))

describe("frames", () => {
  it("decodes the frame mozaic-vt encoded", () => {
    expect(decodeFrame(bytes)).toEqual(fixture.frame)
  })

  it("reads the attach id ahead of an attached frame", () => {
    const attached = new Uint8Array([7, 1, 0, 0, ...bytes])
    const { attach, frame } = splitAttached(attached)
    expect(attach).toBe(263)
    expect(decodeFrame(frame)).toEqual(fixture.frame)
  })

  it("refuses a frame that is cut short or runs long", () => {
    expect(() => decodeFrame(bytes.subarray(0, bytes.length - 1))).toThrow("ends 1 bytes early")
    expect(() => decodeFrame(new Uint8Array([...bytes, 0]))).toThrow("1 bytes after the frame")
  })

  it("refuses another version", () => {
    expect(() => decodeFrame(new Uint8Array([4, ...bytes.subarray(1)]))).toThrow("frame version 4, expected 3")
  })
})
