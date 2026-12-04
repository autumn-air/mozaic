import { isDeepStrictEqual } from "node:util"
import { Arbitrary, Effect, Schema } from "effect"
import { Event, Fixture, RunReply } from "../generated/terminal_events.ts"

const out = (name: string) => `${import.meta.dir}/../out/${name}`
const strict = { onExcessProperty: "error" } as const
const decodeFixture = Schema.decodeUnknownSync(Fixture, strict)
const encodeFixture = Schema.encodeSync(Fixture)
const decodeEvent = Schema.decodeUnknownSync(Event, strict)

const readJson = async (name: string): Promise<unknown> => JSON.parse(await Bun.file(out(name)).text())
const writeJson = (name: string, value: unknown) =>
  Bun.write(out(name), JSON.stringify(value, (_, v) => (typeof v === "bigint" ? v.toString() : v)))

const fail = (message: string): never => {
  console.error(`ts: FAIL ${message}`)
  process.exit(1)
}

const validBlockStarted = {
  _tag: "blockStarted",
  session: "s",
  block: "b",
  command: "ls",
  cwd: "/",
  startedAtMs: "1",
}
const validSample = {
  _tag: "sample",
  data: [1],
  ratio: 1.5,
  scale: 0.5,
  small: 1,
  medium: 1,
  first: "a",
  span: [1, 1],
  enabled: false,
}

const invalidEvents: Array<[string, unknown]> = [
  ["u64 as a JSON number", { ...validBlockStarted, startedAtMs: 1 }],
  ["u64 overflow", { ...validBlockStarted, startedAtMs: "18446744073709551616" }],
  ["negative u64", { ...validBlockStarted, startedAtMs: "-1" }],
  ["s32 overflow", { _tag: "blockExited", session: "s", block: "b", exitCode: 2147483648, durationMs: "1", flags: { collapsed: false, pinned: false, hasError: false } }],
  ["missing flag key", { _tag: "blockExited", session: "s", block: "b", exitCode: null, durationMs: "1", flags: { collapsed: false, pinned: false } }],
  ["unknown variant tag", { _tag: "exploded" }],
  ["missing record field", { _tag: "blockStarted", session: "s", block: "b", command: "ls", startedAtMs: "1" }],
  ["extra record field", { ...validBlockStarted, extra: true }],
  ["enum case in wrong case", { _tag: "output", block: "b", stream: "STDOUT", lines: [] }],
  ["list is null", { _tag: "output", block: "b", stream: "stdout", lines: null }],
  ["two-character char", { ...validSample, first: "ab" }],
  ["u8 out of range", { ...validSample, data: [256] }],
  ["f64 as a string", { ...validSample, ratio: "NaN" }],
  ["f32 beyond f32 range", { ...validSample, scale: 1e39 }],
  ["tuple too short", { ...validSample, span: [1] }],
  ["variant payload of the wrong type", { _tag: "renamed", value: 5 }],
  ["lone surrogate in a string", { ...validBlockStarted, command: "\ud800" }],
]

async function phase1() {
  const rustJson = await readJson("fixture.json")
  const decoded = decodeFixture(rustJson)
  const reencoded = encodeFixture(decoded)
  if (!isDeepStrictEqual(reencoded, rustJson)) fail("re-encoding Rust's fixture changed it")
  await writeJson("ts-encoded.json", reencoded)
  console.log(`ts: decoded Rust's fixture (${decoded.events.length} events, ${decoded.replies.length} replies) and re-encoded it identically`)

  const accepted = invalidEvents.filter(([, value]) => {
    try {
      decodeEvent(value)
      return true
    } catch {
      return false
    }
  })
  for (const [name] of accepted) console.error(`ts: ACCEPTED invalid case: ${name}`)
  console.log(`ts: rejected ${invalidEvents.length - accepted.length} of ${invalidEvents.length} invalid events`)
  await Bun.write(out("invalid.jsonl"), invalidEvents.map(([, value]) => JSON.stringify(value)).join("\n") + "\n")
  if (accepted.length > 0) fail("TS accepted invalid events")

  const [events, replies] = Effect.runSync(
    Effect.all([
      Arbitrary.sampleEffect(Arbitrary.schema(Event), { count: 1000, seed: Number(process.env.SEED ?? 42) }),
      Arbitrary.sampleEffect(Arbitrary.schema(RunReply), { count: 300, seed: 7 }),
    ])
  )
  await writeJson("random.json", encodeFixture({ events, replies }))
  const tags = new Set(events.map((e) => e._tag))
  console.log(`ts: generated ${events.length} random events (${tags.size} of 7 variants) and ${replies.length} replies`)
}

async function phase2() {
  const sent = decodeFixture(await readJson("random.json"))
  const back = decodeFixture(await readJson("random-rust.json"))
  const mismatches = sent.events.flatMap((event, i) => (isDeepStrictEqual(event, back.events[i]) ? [] : [{ i, sent: event, back: back.events[i] }]))
  const replyMismatches = sent.replies.filter((reply, i) => !isDeepStrictEqual(reply, back.replies[i])).length
  for (const m of mismatches.slice(0, 5)) console.error("ts: mismatch", m)
  if (mismatches.length > 0 || replyMismatches > 0) fail(`${mismatches.length} events and ${replyMismatches} replies changed through Rust`)
  console.log(`ts: all ${sent.events.length} random events and ${sent.replies.length} replies survived TS → Rust → TS unchanged`)
}

const phase = process.argv[2]
if (phase === "1") await phase1()
else if (phase === "2") await phase2()
else fail("usage: bun roundtrip.ts 1|2")
