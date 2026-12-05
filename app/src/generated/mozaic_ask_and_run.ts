import { Schema } from "effect"
import { OptionalField, U64, WitBool, WitString } from "@mozaic/wit-json"
import { Entry, Printed } from "./mozaic_ui.ts"

export { Entry, Printed }

export const Scratch = Schema.Struct({
  panel: WitString,
  kind: WitString,
  cwd: WitString,
  used: WitBool,
  text: WitString,
  dismissed: OptionalField(U64),
})
export type Scratch = typeof Scratch.Type

export const RecentScratch = Schema.Struct({
  kind: WitString,
  text: WitString,
})
export type RecentScratch = typeof RecentScratch.Type

export const ScratchOpened = Schema.Struct({
  panel: WitString,
  kind: WitString,
  cwd: WitString,
})
export type ScratchOpened = typeof ScratchOpened.Type

export const ScratchChosen = Schema.Struct({
  panel: WitString,
  kind: WitString,
})
export type ScratchChosen = typeof ScratchChosen.Type

export const ScratchRan = Schema.Struct({
  panel: WitString,
  scratch: RecentScratch,
})
export type ScratchRan = typeof ScratchRan.Type

export const ScratchKept = Schema.Struct({
  panel: WitString,
})
export type ScratchKept = typeof ScratchKept.Type

export const ScratchDismissed = Schema.Struct({
  panel: WitString,
  at: U64,
})
export type ScratchDismissed = typeof ScratchDismissed.Type

export const ScratchRestored = Schema.Struct({
  panel: WitString,
})
export type ScratchRestored = typeof ScratchRestored.Type

export const ScratchClosed = Schema.Struct({
  panel: WitString,
})
export type ScratchClosed = typeof ScratchClosed.Type

export const Settings = Schema.Struct({
  warmSpare: WitBool,
})
export type Settings = typeof Settings.Type

export const StartScratch = Schema.Struct({
  kind: WitString,
  cwd: WitString,
})
export type StartScratch = typeof StartScratch.Type

export const StartScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type StartScratchReply = typeof StartScratchReply.Type

export const Ask = Schema.Struct({
  text: WitString,
  cwd: WitString,
})
export type Ask = typeof Ask.Type

export const AskReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type AskReply = typeof AskReply.Type

export const Run = Schema.Struct({
  command: WitString,
  cwd: WitString,
})
export type Run = typeof Run.Type

export const RunReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type RunReply = typeof RunReply.Type

export const SeatSpare = Schema.Struct({
  cwd: WitString,
})
export type SeatSpare = typeof SeatSpare.Type

export const SeatSpareReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SeatSpareReply = typeof SeatSpareReply.Type

export const SweepScratches = Schema.Struct({})
export type SweepScratches = typeof SweepScratches.Type

export const SweepScratchesReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SweepScratchesReply = typeof SweepScratchesReply.Type

export const OpenScratch = Schema.Struct({
  panel: WitString,
  kind: WitString,
  cwd: WitString,
})
export type OpenScratch = typeof OpenScratch.Type

export const OpenScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenScratchReply = typeof OpenScratchReply.Type

export const ChooseScratch = Schema.Struct({
  panel: WitString,
  kind: WitString,
})
export type ChooseScratch = typeof ChooseScratch.Type

export const ChooseScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ChooseScratchReply = typeof ChooseScratchReply.Type

export const RunScratch = Schema.Struct({
  panel: WitString,
  kind: WitString,
  text: WitString,
})
export type RunScratch = typeof RunScratch.Type

export const RunScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RunScratchReply = typeof RunScratchReply.Type

export const KeepScratch = Schema.Struct({
  panel: WitString,
})
export type KeepScratch = typeof KeepScratch.Type

export const KeepScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type KeepScratchReply = typeof KeepScratchReply.Type

export const CloseScratch = Schema.Struct({
  panel: WitString,
})
export type CloseScratch = typeof CloseScratch.Type

export const CloseScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CloseScratchReply = typeof CloseScratchReply.Type

export const DismissScratch = Schema.Struct({
  panel: WitString,
})
export type DismissScratch = typeof DismissScratch.Type

export const DismissScratchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type DismissScratchReply = typeof DismissScratchReply.Type

export const BringBack = Schema.Struct({
  panel: WitString,
})
export type BringBack = typeof BringBack.Type

export const BringBackReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type BringBackReply = typeof BringBackReply.Type

export const RecentScratchMenu = Schema.Struct({})
export type RecentScratchMenu = typeof RecentScratchMenu.Type

export const RecentScratchMenuReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Entry) }), Schema.TaggedStruct("err", { value: WitString })])
export type RecentScratchMenuReply = typeof RecentScratchMenuReply.Type

export const NewScratchMenu = Schema.Struct({})
export type NewScratchMenu = typeof NewScratchMenu.Type

export const NewScratchMenuReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Entry) }), Schema.TaggedStruct("err", { value: WitString })])
export type NewScratchMenuReply = typeof NewScratchMenuReply.Type

export const Http = Schema.Struct({
  args: Schema.Array(WitString),
  cwd: WitString,
  colored: WitBool,
})
export type Http = typeof Http.Type

export const HttpReply = Schema.Union([Schema.TaggedStruct("ok", { value: Printed }), Schema.TaggedStruct("err", { value: WitString })])
export type HttpReply = typeof HttpReply.Type

export const Open = Schema.Struct({})
export type Open = typeof Open.Type

export const OpenReply = Schema.Array(Scratch)
export type OpenReply = typeof OpenReply.Type

export const facts = {
  "mozaic:ask-and-run/scratch-opened": ScratchOpened,
  "mozaic:ask-and-run/scratch-chosen": ScratchChosen,
  "mozaic:ask-and-run/scratch-ran": ScratchRan,
  "mozaic:ask-and-run/scratch-kept": ScratchKept,
  "mozaic:ask-and-run/scratch-dismissed": ScratchDismissed,
  "mozaic:ask-and-run/scratch-restored": ScratchRestored,
  "mozaic:ask-and-run/scratch-closed": ScratchClosed,
} as const

export const requests = {
  "mozaic:ask-and-run/start-scratch": { payload: StartScratch, reply: StartScratchReply },
  "mozaic:ask-and-run/ask": { payload: Ask, reply: AskReply },
  "mozaic:ask-and-run/run": { payload: Run, reply: RunReply },
  "mozaic:ask-and-run/seat-spare": { payload: SeatSpare, reply: SeatSpareReply },
  "mozaic:ask-and-run/sweep-scratches": { payload: SweepScratches, reply: SweepScratchesReply },
  "mozaic:ask-and-run/open-scratch": { payload: OpenScratch, reply: OpenScratchReply },
  "mozaic:ask-and-run/choose-scratch": { payload: ChooseScratch, reply: ChooseScratchReply },
  "mozaic:ask-and-run/run-scratch": { payload: RunScratch, reply: RunScratchReply },
  "mozaic:ask-and-run/keep-scratch": { payload: KeepScratch, reply: KeepScratchReply },
  "mozaic:ask-and-run/close-scratch": { payload: CloseScratch, reply: CloseScratchReply },
  "mozaic:ask-and-run/dismiss-scratch": { payload: DismissScratch, reply: DismissScratchReply },
  "mozaic:ask-and-run/bring-back": { payload: BringBack, reply: BringBackReply },
  "mozaic:ask-and-run/recent-scratch-menu": { payload: RecentScratchMenu, reply: RecentScratchMenuReply },
  "mozaic:ask-and-run/new-scratch-menu": { payload: NewScratchMenu, reply: NewScratchMenuReply },
  "mozaic:ask-and-run/http": { payload: Http, reply: HttpReply },
} as const

export const queries = {
  "mozaic:ask-and-run/open": { args: Open, reply: OpenReply },
} as const
