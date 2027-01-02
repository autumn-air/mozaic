import { readFileSync } from "node:fs"
import { isDeepStrictEqual } from "node:util"
import { F32, fieldKey, OptionalField, toJson, WitString } from "@mozaic/wit-json"
import { Arbitrary, Effect, Schema } from "effect"
import { describe, expect, it } from "vitest"
import { Event, Fixture } from "./generated/mozaic_terminal.ts"

const fixtures = new URL("../../../crates/mozaic-witgen/tests/fixtures/", import.meta.url)
const readFixture = (name: string): unknown => JSON.parse(readFileSync(new URL(name, fixtures), "utf8"))
const strict = { onExcessProperty: "error" } as const
const withoutNulls = (json: unknown): unknown => JSON.parse(JSON.stringify(json), (_, value) => value ?? undefined)
const runs = Number(process.env.MOZAIC_PROPERTY_RUNS ?? 100)

describe("WIT-JSON encoding", () => {
  it("decodes Rust's fixture and re-encodes it identically, except for the null keys Rust leaves out", () => {
    const rustJson = readFixture("fixture.json")
    const decoded = Schema.decodeUnknownSync(Fixture, strict)(rustJson)
    expect(withoutNulls(Schema.encodeSync(Fixture)(decoded))).toStrictEqual(withoutNulls(rustJson))
  })

  it("keys a field by its WIT name in camel case, as the generated types do", () => {
    expect(fieldKey("explain-tools")).toBe("explainTools")
    expect(fieldKey("rail-icon-active")).toBe("railIconActive")
    expect(fieldKey("theme")).toBe("theme")
  })

  it("rounds an f32 on encode and writes its shortest form", () => {
    expect(Schema.encodeSync(F32)(0.1)).toBe(0.1)
    expect(Schema.decodeUnknownSync(F32)(0.1)).toBe(Math.fround(0.1))
    expect(Schema.encodeSync(F32)(Math.fround(0.1))).toBe(0.1)
  })

  it("rejects every invalid event", () => {
    const cases = readFixture("invalid.json") as Array<{ case: string; event: unknown; effectAccepts?: boolean }>
    const decode = Schema.decodeUnknownSync(Event, strict)
    const accepted = cases
      .filter(({ event }) => {
        try {
          decode(event)
          return true
        } catch {
          return false
        }
      })
      .map(({ case: name }) => name)
    expect(cases).toHaveLength(30)
    expect(accepted).toStrictEqual(cases.filter(({ effectAccepts }) => effectAccepts).map(({ case: name }) => name))
  })

  it("re-encodes random events to the same JSON", () => {
    const encode = Schema.encodeSync(Event)
    const decode = Schema.decodeUnknownSync(Event, strict)
    const wire = (event: Event): unknown => JSON.parse(toJson(encode(event)))
    const result = Effect.runSync(
      Arbitrary.checkEffect(
        Arbitrary.schema(Event),
        (event) => {
          const json = wire(event)
          return isDeepStrictEqual(wire(decode(json)), json)
        },
        { runs },
      ),
    )
    expect(Arbitrary.formatCheckFailure(result)).toBeUndefined()
  })
})

describe("an optional field", () => {
  const Row = Schema.Struct({ label: WitString, panel: OptionalField(WitString) })

  it("reads as null when an older writer left it out, so adding one breaks no one", () => {
    expect(Schema.decodeUnknownSync(Row)({ label: "x" })).toEqual({ label: "x", panel: null })
    expect(Schema.decodeUnknownSync(Row)({ label: "x", panel: "terminal:1" })).toEqual({
      label: "x",
      panel: "terminal:1",
    })
  })

  it("is still written as null, since requests name every field", () => {
    expect(Schema.encodeSync(Row)({ label: "x", panel: null })).toEqual({ label: "x", panel: null })
  })
})
