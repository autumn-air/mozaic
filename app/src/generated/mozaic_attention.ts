import { Schema } from "effect"
import { OptionalField, S32, U32, U64, WitBool, WitString } from "@mozaic/wit-json"
import { Block, Count, Emphasis, Here, Item, Undo } from "./mozaic_ui.ts"

export { Block, Count, Emphasis, Here, Item, Undo }

export const Severity = Schema.Literals(["bad", "warn", "info", "ok"])
export type Severity = typeof Severity.Type

export const Kind = Schema.Literals(["approval", "question", "other"])
export type Kind = typeof Kind.Type

export const Outcome = Schema.Union([
  Schema.TaggedStruct("finished", {}),
  Schema.TaggedStruct("failed", { value: S32 }),
  Schema.TaggedStruct("stopped", {}),
])
export type Outcome = typeof Outcome.Type

export const Action = Schema.Struct({
  label: WitString,
  strm: WitString,
  request: WitString,
  payload: WitString,
  emphasis: OptionalField(Emphasis),
})
export type Action = typeof Action.Type

export const Signal = Schema.Struct({
  source: WitString,
  key: WitString,
  severity: Severity,
  title: WitString,
  detail: OptionalField(WitString),
  panel: OptionalField(WitString),
  workspace: OptionalField(WitString),
  actions: Schema.Array(Action),
  raisedAt: U64,
})
export type Signal = typeof Signal.Type

export const Dismissed = Schema.Struct({
  cleared: U32,
  undo: OptionalField(Undo),
})
export type Dismissed = typeof Dismissed.Type

export const SignalRaised = Schema.Struct({
  source: WitString,
  key: WitString,
  severity: Severity,
  title: WitString,
  detail: OptionalField(WitString),
  panel: OptionalField(WitString),
  workspace: OptionalField(WitString),
  actions: Schema.Array(Action),
})
export type SignalRaised = typeof SignalRaised.Type

export const SignalCleared = Schema.Struct({
  source: WitString,
  key: WitString,
})
export type SignalCleared = typeof SignalCleared.Type

export const SignalRestored = Schema.Struct({
  source: WitString,
  key: WitString,
})
export type SignalRestored = typeof SignalRestored.Type

export const Notify = Schema.Literals(["needsYou", "approvals", "off"])
export type Notify = typeof Notify.Type

export const Settings = Schema.Struct({
  notify: Notify,
  bounceDock: WitBool,
})
export type Settings = typeof Settings.Type

export const Raise = Schema.Struct({
  key: WitString,
  severity: Severity,
  title: WitString,
  detail: OptionalField(WitString),
  panel: OptionalField(WitString),
  workspace: OptionalField(WitString),
  actions: Schema.Array(Action),
})
export type Raise = typeof Raise.Type

export const RaiseReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RaiseReply = typeof RaiseReply.Type

export const RaiseAs = Schema.Struct({
  kind: Kind,
  key: WitString,
  severity: Severity,
  title: WitString,
  detail: OptionalField(WitString),
  panel: OptionalField(WitString),
  workspace: OptionalField(WitString),
  actions: Schema.Array(Action),
})
export type RaiseAs = typeof RaiseAs.Type

export const RaiseAsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RaiseAsReply = typeof RaiseAsReply.Type

export const RunFinished = Schema.Struct({
  key: WitString,
  what: WitString,
  outcome: Outcome,
  tookMs: U64,
  panel: OptionalField(WitString),
})
export type RunFinished = typeof RunFinished.Type

export const RunFinishedReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RunFinishedReply = typeof RunFinishedReply.Type

export const RunFinishedWith = Schema.Struct({
  key: WitString,
  what: WitString,
  outcome: Outcome,
  tookMs: U64,
  panel: OptionalField(WitString),
  actions: Schema.Array(Action),
})
export type RunFinishedWith = typeof RunFinishedWith.Type

export const RunFinishedWithReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RunFinishedWithReply = typeof RunFinishedWithReply.Type

export const Clear = Schema.Struct({
  key: WitString,
})
export type Clear = typeof Clear.Type

export const ClearReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ClearReply = typeof ClearReply.Type

export const Dismiss = Schema.Struct({
  source: WitString,
  key: WitString,
})
export type Dismiss = typeof Dismiss.Type

export const DismissReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type DismissReply = typeof DismissReply.Type

export const ClearNotices = Schema.Struct({})
export type ClearNotices = typeof ClearNotices.Type

export const ClearNoticesReply = Schema.Union([Schema.TaggedStruct("ok", { value: U32 }), Schema.TaggedStruct("err", { value: WitString })])
export type ClearNoticesReply = typeof ClearNoticesReply.Type

export const DismissRows = Schema.Struct({
  rows: Schema.Array(WitString),
})
export type DismissRows = typeof DismissRows.Type

export const DismissRowsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Dismissed }), Schema.TaggedStruct("err", { value: WitString })])
export type DismissRowsReply = typeof DismissRowsReply.Type

export const RestoreRows = Schema.Struct({
  rows: Schema.Array(WitString),
})
export type RestoreRows = typeof RestoreRows.Type

export const RestoreRowsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RestoreRowsReply = typeof RestoreRowsReply.Type

export const Signals = Schema.Struct({})
export type Signals = typeof Signals.Type

export const SignalsReply = Schema.Array(Signal)
export type SignalsReply = typeof SignalsReply.Type

export const Inbox = Schema.Struct({})
export type Inbox = typeof Inbox.Type

export const InboxReply = Schema.Array(Block)
export type InboxReply = typeof InboxReply.Type

export const Waiting = Schema.Struct({})
export type Waiting = typeof Waiting.Type

export const WaitingReply = Count
export type WaitingReply = typeof WaitingReply.Type

export const WaitingIn = Schema.Struct({
  here: Here,
})
export type WaitingIn = typeof WaitingIn.Type

export const WaitingInReply = Schema.NullOr(Item)
export type WaitingInReply = typeof WaitingInReply.Type

export const facts = {
  "mozaic:attention/signal-raised": SignalRaised,
  "mozaic:attention/signal-cleared": SignalCleared,
  "mozaic:attention/signal-restored": SignalRestored,
} as const

export const requests = {
  "mozaic:attention/raise": { payload: Raise, reply: RaiseReply },
  "mozaic:attention/raise-as": { payload: RaiseAs, reply: RaiseAsReply },
  "mozaic:attention/run-finished": { payload: RunFinished, reply: RunFinishedReply },
  "mozaic:attention/run-finished-with": { payload: RunFinishedWith, reply: RunFinishedWithReply },
  "mozaic:attention/clear": { payload: Clear, reply: ClearReply },
  "mozaic:attention/dismiss": { payload: Dismiss, reply: DismissReply },
  "mozaic:attention/clear-notices": { payload: ClearNotices, reply: ClearNoticesReply },
  "mozaic:attention/dismiss-rows": { payload: DismissRows, reply: DismissRowsReply },
  "mozaic:attention/restore-rows": { payload: RestoreRows, reply: RestoreRowsReply },
} as const

export const queries = {
  "mozaic:attention/signals": { args: Signals, reply: SignalsReply },
  "mozaic:attention/inbox": { args: Inbox, reply: InboxReply },
  "mozaic:attention/waiting": { args: Waiting, reply: WaitingReply },
  "mozaic:attention/waiting-in": { args: WaitingIn, reply: WaitingInReply },
} as const
