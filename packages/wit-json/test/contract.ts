import { readFileSync, writeFileSync } from "node:fs"
import { toJson } from "@mozaic/wit-json"
import { Arbitrary, Effect, Schema } from "effect"
import { Event, Fixture, RunReply } from "./generated/mozaic_terminal.ts"

const runs = Number(process.env.MOZAIC_PROPERTY_RUNS ?? 1000)
const seed = Number(process.env.SEED ?? Date.now())
const decodeFixture = Schema.decodeUnknownSync(Fixture, { onExcessProperty: "error" })
const read = (path: string) => decodeFixture(JSON.parse(readFileSync(path, "utf8")))

const fail = (message: string): never => {
  console.error(`ts: FAIL ${message}`)
  process.exit(1)
}

const sample = (out: string) => {
  const [events, replies] = Effect.runSync(
    Effect.all([
      Arbitrary.sampleEffect(Arbitrary.schema(Event), { count: runs, seed }),
      Arbitrary.sampleEffect(Arbitrary.schema(RunReply), { count: Math.ceil(runs / 3), seed: seed + 1 }),
    ]),
  )
  writeFileSync(out, toJson(Schema.encodeSync(Fixture)({ events, replies })))
  const tags = new Set(events.map((event) => event._tag))
  console.log(`ts: sampled ${events.length} events (${tags.size} variants) and ${replies.length} replies, seed ${seed}`)
}

const compare = (sentPath: string, backPath: string) => {
  const sent = read(sentPath)
  const back = read(backPath)
  const sameEvent = Schema.toEquivalence(Event)
  const sameReply = Schema.toEquivalence(RunReply)
  const events = sent.events.filter((event, i) => !(back.events[i] && sameEvent(event, back.events[i])))
  const replies = sent.replies.filter((reply, i) => !(back.replies[i] && sameReply(reply, back.replies[i])))
  for (const event of events.slice(0, 5)) console.error("ts: changed", event)
  if (events.length > 0 || replies.length > 0) {
    fail(`${events.length} events and ${replies.length} replies changed through Rust`)
  }
  console.log(`ts: ${sent.events.length} events and ${sent.replies.length} replies survived TS → Rust → TS unchanged`)
}

const [command, first, second] = process.argv.slice(2)
if (command === "sample" && first) sample(first)
else if (command === "compare" && first && second) compare(first, second)
else fail("usage: contract.ts sample <out.json> | compare <sent.json> <back.json>")
