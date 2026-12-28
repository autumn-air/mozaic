import { Schema } from "effect"
import { Bytes, Char, OptionalField, U16, U32, U64, U8, WitBool, WitString } from "@mozaic/wit-json"

export const KeyName = Schema.Literals(["enter", "tab", "backspace", "escape", "up", "down", "left", "right", "home", "end", "pageUp", "pageDown", "insert", "delete"])
export type KeyName = typeof KeyName.Type

export const Key = Schema.Union([
  Schema.TaggedStruct("named", { value: KeyName }),
  Schema.TaggedStruct("chr", { value: Char }),
  Schema.TaggedStruct("function", { value: U8 }),
])
export type Key = typeof Key.Type

export const Mods = Schema.Struct({
  shift: WitBool,
  alt: WitBool,
  ctrl: WitBool,
})
export type Mods = typeof Mods.Type

export const Button = Schema.Literals(["left", "middle", "right", "wheelUp", "wheelDown"])
export type Button = typeof Button.Type

export const MouseAction = Schema.Union([
  Schema.TaggedStruct("press", { value: Button }),
  Schema.TaggedStruct("release", { value: Button }),
  Schema.TaggedStruct("motion", { value: Schema.NullOr(Button) }),
])
export type MouseAction = typeof MouseAction.Type

export const Watch = Schema.Struct({
  id: U32,
  strm: WitString,
  query: WitString,
  args: WitString,
})
export type Watch = typeof Watch.Type

export const WatchSettings = Schema.Struct({
  id: U32,
  pkg: WitString,
})
export type WatchSettings = typeof WatchSettings.Type

export const ActivityShows = Schema.Literals(["records", "log"])
export type ActivityShows = typeof ActivityShows.Type

export const WatchActivity = Schema.Struct({
  id: U32,
  pkg: WitString,
  shows: ActivityShows,
  count: U32,
})
export type WatchActivity = typeof WatchActivity.Type

export const SaveSetting = Schema.Struct({
  id: U32,
  pkg: WitString,
  key: Schema.Array(WitString),
  value: WitString,
})
export type SaveSetting = typeof SaveSetting.Type

export const AppOpens = Schema.Literals(["sidebar", "dialog", "panel", "popover"])
export type AppOpens = typeof AppOpens.Type

export const Rail = Schema.Literals(["left", "top", "right"])
export type Rail = typeof Rail.Type

export const OfferedSection = Schema.Struct({
  pkg: WitString,
  section: WitString,
  title: WitString,
  icon: WitString,
  query: WitString,
  strm: WitString,
  opens: AppOpens,
  badge: OptionalField(WitString),
  status: OptionalField(WitString),
  rail: OptionalField(Rail),
  here: WitBool,
})
export type OfferedSection = typeof OfferedSection.Type

export const ListContributions = Schema.Struct({
  id: U32,
  kind: WitString,
})
export type ListContributions = typeof ListContributions.Type

export const OfferedContribution = Schema.Struct({
  pkg: WitString,
  table: WitString,
})
export type OfferedContribution = typeof OfferedContribution.Type

export const ApplyPreset = Schema.Struct({
  id: U32,
  pkg: WitString,
  preset: WitString,
})
export type ApplyPreset = typeof ApplyPreset.Type

export const SavePreset = Schema.Struct({
  id: U32,
  pkg: WitString,
  name: WitString,
})
export type SavePreset = typeof SavePreset.Type

export const RenamePreset = Schema.Struct({
  id: U32,
  pkg: WitString,
  preset: WitString,
  name: WitString,
})
export type RenamePreset = typeof RenamePreset.Type

export const RemovePreset = Schema.Struct({
  id: U32,
  pkg: WitString,
  preset: WitString,
})
export type RemovePreset = typeof RemovePreset.Type

export const ContributionsListed = Schema.Struct({
  id: U32,
  kind: WitString,
  offered: Schema.Array(OfferedContribution),
})
export type ContributionsListed = typeof ContributionsListed.Type

export const SectionsListed = Schema.Struct({
  id: U32,
  sections: Schema.Array(OfferedSection),
})
export type SectionsListed = typeof SectionsListed.Type

export const DescribedSettings = Schema.Struct({
  pkg: WitString,
  shape: WitString,
  defaults: WitString,
})
export type DescribedSettings = typeof DescribedSettings.Type

export const SettingsListed = Schema.Struct({
  id: U32,
  settings: Schema.Array(DescribedSettings),
  file: WitString,
})
export type SettingsListed = typeof SettingsListed.Type

export const Attach = Schema.Struct({
  id: U32,
  strm: WitString,
})
export type Attach = typeof Attach.Type

export const KeyPress = Schema.Struct({
  strm: WitString,
  key: Key,
  mods: Mods,
})
export type KeyPress = typeof KeyPress.Type

export const Text = Schema.Struct({
  strm: WitString,
  text: WitString,
  paste: WitBool,
})
export type Text = typeof Text.Type

export const Mouse = Schema.Struct({
  strm: WitString,
  action: MouseAction,
  column: U16,
  line: U16,
  mods: Mods,
})
export type Mouse = typeof Mouse.Type

export const Resize = Schema.Struct({
  strm: WitString,
  columns: U16,
  rows: U16,
})
export type Resize = typeof Resize.Type

export const ReadContent = Schema.Struct({
  id: U32,
  hash: WitString,
})
export type ReadContent = typeof ReadContent.Type

export const BytesRead = Schema.Struct({
  id: U32,
  data: OptionalField(Bytes),
})
export type BytesRead = typeof BytesRead.Type

export const PutContent = Schema.Struct({
  id: U32,
  kind: WitString,
  text: WitString,
})
export type PutContent = typeof PutContent.Type

export const Request = Schema.Struct({
  id: U32,
  strm: WitString,
  typ: WitString,
  payload: WitString,
})
export type Request = typeof Request.Type

export const ToolKind = Schema.Literals(["query", "request"])
export type ToolKind = typeof ToolKind.Type

export const OfferedTool = Schema.Struct({
  name: WitString,
  typ: WitString,
  kind: ToolKind,
  description: WitString,
  schema: WitString,
  reads: WitBool,
  strm: OptionalField(WitString),
  answers: OptionalField(WitString),
})
export type OfferedTool = typeof OfferedTool.Type

export const ToolsListed = Schema.Struct({
  id: U32,
  tools: Schema.Array(OfferedTool),
})
export type ToolsListed = typeof ToolsListed.Type

export const ToDaemon = Schema.Union([
  Schema.TaggedStruct("health", {}),
  Schema.TaggedStruct("watch", Watch.fields),
  Schema.TaggedStruct("watchSettings", WatchSettings.fields),
  Schema.TaggedStruct("watchActivity", WatchActivity.fields),
  Schema.TaggedStruct("saveSetting", SaveSetting.fields),
  Schema.TaggedStruct("listSections", { value: U32 }),
  Schema.TaggedStruct("listSettings", { value: U32 }),
  Schema.TaggedStruct("listTools", { value: U32 }),
  Schema.TaggedStruct("listContributions", ListContributions.fields),
  Schema.TaggedStruct("applyPreset", ApplyPreset.fields),
  Schema.TaggedStruct("savePreset", SavePreset.fields),
  Schema.TaggedStruct("renamePreset", RenamePreset.fields),
  Schema.TaggedStruct("removePreset", RemovePreset.fields),
  Schema.TaggedStruct("unwatch", { value: U32 }),
  Schema.TaggedStruct("attach", Attach.fields),
  Schema.TaggedStruct("detach", { value: U32 }),
  Schema.TaggedStruct("key", KeyPress.fields),
  Schema.TaggedStruct("text", Text.fields),
  Schema.TaggedStruct("mouse", Mouse.fields),
  Schema.TaggedStruct("resize", Resize.fields),
  Schema.TaggedStruct("readContent", ReadContent.fields),
  Schema.TaggedStruct("readBytes", ReadContent.fields),
  Schema.TaggedStruct("putContent", PutContent.fields),
  Schema.TaggedStruct("request", Request.fields),
  Schema.TaggedStruct("stop", {}),
])
export type ToDaemon = typeof ToDaemon.Type

export const Answer = Schema.Struct({
  id: U32,
  answer: WitString,
})
export type Answer = typeof Answer.Type

export const Unanswered = Schema.Struct({
  id: U32,
  reason: WitString,
  stopped: WitBool,
})
export type Unanswered = typeof Unanswered.Type

export const HealthReport = Schema.Struct({
  writer: WitString,
  lastSeq: U64,
  foldMemory: U64,
})
export type HealthReport = typeof HealthReport.Type

export const Content = Schema.Struct({
  id: U32,
  text: OptionalField(WitString),
})
export type Content = typeof Content.Type

export const Stored = Schema.Struct({
  id: U32,
  hash: WitString,
  bytes: U64,
})
export type Stored = typeof Stored.Type

export const Replied = Schema.Struct({
  id: U32,
  reply: WitString,
})
export type Replied = typeof Replied.Type

export const Problem = Schema.Struct({
  id: OptionalField(U32),
  reason: WitString,
})
export type Problem = typeof Problem.Type

export const Notice = Schema.Struct({
  pkg: WitString,
  strm: OptionalField(WitString),
  reason: WitString,
  failed: WitBool,
})
export type Notice = typeof Notice.Type

export const Live = Schema.Struct({
  strm: WitString,
  typ: WitString,
  payload: WitString,
})
export type Live = typeof Live.Type

export const ActivityKind = Schema.Literals(["fact", "request", "reply", "refused", "failed"])
export type ActivityKind = typeof ActivityKind.Type

export const ActivityRecord = Schema.Struct({
  seq: U64,
  ts: U64,
  kind: ActivityKind,
  event: WitString,
  strm: WitString,
  source: WitString,
  typ: WitString,
  causedBy: OptionalField(WitString),
  payload: WitString,
})
export type ActivityRecord = typeof ActivityRecord.Type

export const ActivityItem = Schema.Union([
  Schema.TaggedStruct("record", ActivityRecord.fields),
  Schema.TaggedStruct("line", { value: WitString }),
])
export type ActivityItem = typeof ActivityItem.Type

export const Activity = Schema.Struct({
  id: U32,
  items: Schema.Array(ActivityItem),
})
export type Activity = typeof Activity.Type

export const Notification = Schema.Struct({
  title: WitString,
  body: WitString,
  bounce: WitBool,
})
export type Notification = typeof Notification.Type

export const PanelWanted = Schema.Struct({
  kind: WitString,
  args: WitString,
  key: OptionalField(WitString),
  beside: OptionalField(WitString),
  line: OptionalField(U32),
})
export type PanelWanted = typeof PanelWanted.Type

export const ToWindow = Schema.Union([
  Schema.TaggedStruct("health", HealthReport.fields),
  Schema.TaggedStruct("answer", Answer.fields),
  Schema.TaggedStruct("unanswered", Unanswered.fields),
  Schema.TaggedStruct("content", Content.fields),
  Schema.TaggedStruct("bytes", BytesRead.fields),
  Schema.TaggedStruct("stored", Stored.fields),
  Schema.TaggedStruct("saved", { value: U32 }),
  Schema.TaggedStruct("sections", SectionsListed.fields),
  Schema.TaggedStruct("settings", SettingsListed.fields),
  Schema.TaggedStruct("tools", ToolsListed.fields),
  Schema.TaggedStruct("contributions", ContributionsListed.fields),
  Schema.TaggedStruct("replied", Replied.fields),
  Schema.TaggedStruct("notice", Notice.fields),
  Schema.TaggedStruct("error", Problem.fields),
  Schema.TaggedStruct("live", Live.fields),
  Schema.TaggedStruct("activity", Activity.fields),
  Schema.TaggedStruct("notify", Notification.fields),
  Schema.TaggedStruct("panelWanted", PanelWanted.fields),
  Schema.TaggedStruct("restarted", { value: WitString }),
  Schema.TaggedStruct("extensionsChanged", {}),
])
export type ToWindow = typeof ToWindow.Type
