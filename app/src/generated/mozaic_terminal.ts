import { Schema } from "effect"
import { OptionalField, S32, U16, U32, U64, U8, WitBool, WitString } from "@mozaic/wit-json"
import { ContentRef } from "./mozaic_common.ts"
import { Content, Entry, Font, Here, Item, NewPanel, Pixels, Progress, Seconds, StreamItem } from "./mozaic_ui.ts"

export { ContentRef }

export { Content, Entry, Font, Here, Item, NewPanel, Pixels, Progress, Seconds, StreamItem }

export const StyledRun = Schema.Struct({
  text: WitString,
  fg: U32,
  bg: U32,
  flgs: U16,
  cells: U16,
})
export type StyledRun = typeof StyledRun.Type

export const OutputLine = Schema.Struct({
  runs: Schema.Array(StyledRun),
  wrapped: WitBool,
})
export type OutputLine = typeof OutputLine.Type

export const Block = Schema.Struct({
  block: U64,
  session: U64,
  command: WitString,
  cwd: WitString,
  finished: WitBool,
  stopped: WitBool,
  exitCode: OptionalField(S32),
  durationMs: U64,
  lines: U32,
  dropped: U32,
  pages: Schema.Array(ContentRef),
  styledCommand: OptionalField(Schema.Array(StyledRun)),
  startedAt: U64,
})
export type Block = typeof Block.Type

export const SessionReason = Schema.Literals(["started", "restarted", "cleared"])
export type SessionReason = typeof SessionReason.Type

export const Session = Schema.Struct({
  session: U64,
  shell: WitString,
  cwd: WitString,
  busy: WitBool,
  ended: WitBool,
  reason: SessionReason,
  startedAt: U64,
})
export type Session = typeof Session.Type

export const Port = Schema.Struct({
  pid: U32,
  port: U16,
  process: WitString,
})
export type Port = typeof Port.Type

export const RecentCommand = Schema.Struct({
  command: U64,
  ran: WitString,
  folder: WitString,
  status: WitString,
})
export type RecentCommand = typeof RecentCommand.Type

export const SessionStarted = Schema.Struct({
  shell: WitString,
  cwd: WitString,
  reason: SessionReason,
})
export type SessionStarted = typeof SessionStarted.Type

export const CwdChanged = Schema.Struct({
  cwd: WitString,
})
export type CwdChanged = typeof CwdChanged.Type

export const BlockStarted = Schema.Struct({
  command: WitString,
  cwd: WitString,
  styledCommand: OptionalField(Schema.Array(StyledRun)),
})
export type BlockStarted = typeof BlockStarted.Type

export const BlockFinished = Schema.Struct({
  block: OptionalField(U64),
  exitCode: OptionalField(S32),
  durationMs: U64,
  lines: U32,
  dropped: U32,
  pages: Schema.Array(ContentRef),
})
export type BlockFinished = typeof BlockFinished.Type

export const SessionEnded = Schema.Struct({
  exitCode: OptionalField(S32),
})
export type SessionEnded = typeof SessionEnded.Type

export const PortOpened = Schema.Struct({
  port: Port,
})
export type PortOpened = typeof PortOpened.Type

export const PortClosed = Schema.Struct({
  pid: U32,
  port: U16,
})
export type PortClosed = typeof PortClosed.Type

export const Count = U8.pipe(Schema.brand("Count"))
export type Count = typeof Count.Type

export const Spacing = Schema.Literals(["compact", "roomy"])
export type Spacing = typeof Spacing.Type

export const NewTerminalFolder = Schema.Literals(["current", "home"])
export type NewTerminalFolder = typeof NewTerminalFolder.Type

export const Density = Schema.Literals(["detailed", "compact", "raw"])
export type Density = typeof Density.Type

export const Cursor = Schema.Literals(["block", "bar", "underline"])
export type Cursor = typeof Cursor.Type

export const OpenChapters = Schema.Literals(["latest", "all"])
export type OpenChapters = typeof OpenChapters.Type

export const Chapters = Schema.Struct({
  show: WitBool,
  breakAfter: Seconds,
  open: OpenChapters,
})
export type Chapters = typeof Chapters.Type

export const Settings = Schema.Struct({
  newPanel: NewPanel,
  spacing: Spacing,
  announceAfter: Seconds,
  announceInterrupted: WitBool,
  newTerminalFolder: NewTerminalFolder,
  keepOpen: Count,
  showPorts: WitBool,
  cursor: Cursor,
  fontSize: Pixels,
  font: Font,
  quietCommands: Schema.Array(WitString),
  optionAsMeta: WitBool,
  density: Density,
  chapters: Chapters,
})
export type Settings = typeof Settings.Type

export const Open = Schema.Struct({
  columns: U16,
  rows: U16,
  cwd: OptionalField(WitString),
})
export type Open = typeof Open.Type

export const OpenReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenReply = typeof OpenReply.Type

export const Start = Schema.Struct({
  here: OptionalField(Here),
  cwd: OptionalField(WitString),
  run: OptionalField(WitString),
})
export type Start = typeof Start.Type

export const StartReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type StartReply = typeof StartReply.Type

export const SendInput = Schema.Struct({
  text: WitString,
  paste: WitBool,
})
export type SendInput = typeof SendInput.Type

export const SendInputReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SendInputReply = typeof SendInputReply.Type

export const Run = Schema.Struct({
  command: WitString,
})
export type Run = typeof Run.Type

export const RunReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RunReply = typeof RunReply.Type

export const Restart = Schema.Struct({
  rebuild: WitBool,
})
export type Restart = typeof Restart.Type

export const RestartReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RestartReply = typeof RestartReply.Type

export const StopProcess = Schema.Struct({
  pid: U32,
})
export type StopProcess = typeof StopProcess.Type

export const StopProcessReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type StopProcessReply = typeof StopProcessReply.Type

export const OpenPage = Schema.Struct({
  url: WitString,
})
export type OpenPage = typeof OpenPage.Type

export const OpenPageReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenPageReply = typeof OpenPageReply.Type

export const Close = Schema.Struct({})
export type Close = typeof Close.Type

export const CloseReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CloseReply = typeof CloseReply.Type

export const RecentCommands = Schema.Struct({})
export type RecentCommands = typeof RecentCommands.Type

export const RecentCommandsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Entry) }), Schema.TaggedStruct("err", { value: WitString })])
export type RecentCommandsReply = typeof RecentCommandsReply.Type

export const CommandOutput = Schema.Struct({
  command: OptionalField(U64),
})
export type CommandOutput = typeof CommandOutput.Type

export const CommandOutputReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type CommandOutputReply = typeof CommandOutputReply.Type

export const OutputText = Schema.Struct({
  command: U64,
})
export type OutputText = typeof OutputText.Type

export const OutputTextReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type OutputTextReply = typeof OutputTextReply.Type

export const CurrentSession = Schema.Struct({})
export type CurrentSession = typeof CurrentSession.Type

export const CurrentSessionReply = Schema.NullOr(Session)
export type CurrentSessionReply = typeof CurrentSessionReply.Type

export const Folder = Schema.Struct({})
export type Folder = typeof Folder.Type

export const FolderReply = Schema.NullOr(Item)
export type FolderReply = typeof FolderReply.Type

export const Ports = Schema.Struct({})
export type Ports = typeof Ports.Type

export const PortsReply = Schema.Array(Port)
export type PortsReply = typeof PortsReply.Type

export const PortChips = Schema.Struct({})
export type PortChips = typeof PortChips.Type

export const PortChipsReply = Schema.Array(Item)
export type PortChipsReply = typeof PortChipsReply.Type

export const ServerRows = Schema.Struct({})
export type ServerRows = typeof ServerRows.Type

export const ServerRowsReply = Content
export type ServerRowsReply = typeof ServerRowsReply.Type

export const LastBlocks = Schema.Struct({
  count: U32,
})
export type LastBlocks = typeof LastBlocks.Type

export const LastBlocksReply = Schema.Array(Block)
export type LastBlocksReply = typeof LastBlocksReply.Type

export const Commands = Schema.Struct({
  count: OptionalField(U32),
})
export type Commands = typeof Commands.Type

export const CommandsReply = Schema.Array(RecentCommand)
export type CommandsReply = typeof CommandsReply.Type

export const Sessions = Schema.Struct({
  count: U32,
})
export type Sessions = typeof Sessions.Type

export const SessionsReply = Schema.Array(Session)
export type SessionsReply = typeof SessionsReply.Type

export const FindBlock = Schema.Struct({
  block: U64,
})
export type FindBlock = typeof FindBlock.Type

export const FindBlockReply = Schema.NullOr(Block)
export type FindBlockReply = typeof FindBlockReply.Type

export const Items = Schema.Struct({
  count: U32,
})
export type Items = typeof Items.Type

export const ItemsReply = Schema.Array(StreamItem)
export type ItemsReply = typeof ItemsReply.Type

export const Panel = Schema.Struct({})
export type Panel = typeof Panel.Type

export const PanelReply = Content
export type PanelReply = typeof PanelReply.Type

export const Cwd = Schema.Struct({})
export type Cwd = typeof Cwd.Type

export const CwdReply = Schema.NullOr(WitString)
export type CwdReply = typeof CwdReply.Type

export const Busy = Schema.Struct({})
export type Busy = typeof Busy.Type

export const BusyReply = WitBool
export type BusyReply = typeof BusyReply.Type

export const CommandState = Schema.Struct({})
export type CommandState = typeof CommandState.Type

export const CommandStateReply = Schema.NullOr(Progress)
export type CommandStateReply = typeof CommandStateReply.Type

export const facts = {
  "mozaic:terminal/session-started": SessionStarted,
  "mozaic:terminal/cwd-changed": CwdChanged,
  "mozaic:terminal/block-started": BlockStarted,
  "mozaic:terminal/block-finished": BlockFinished,
  "mozaic:terminal/session-ended": SessionEnded,
  "mozaic:terminal/port-opened": PortOpened,
  "mozaic:terminal/port-closed": PortClosed,
} as const

export const requests = {
  "mozaic:terminal/open": { payload: Open, reply: OpenReply },
  "mozaic:terminal/start": { payload: Start, reply: StartReply },
  "mozaic:terminal/send-input": { payload: SendInput, reply: SendInputReply },
  "mozaic:terminal/run": { payload: Run, reply: RunReply },
  "mozaic:terminal/restart": { payload: Restart, reply: RestartReply },
  "mozaic:terminal/stop-process": { payload: StopProcess, reply: StopProcessReply },
  "mozaic:terminal/open-page": { payload: OpenPage, reply: OpenPageReply },
  "mozaic:terminal/close": { payload: Close, reply: CloseReply },
  "mozaic:terminal/recent-commands": { payload: RecentCommands, reply: RecentCommandsReply },
  "mozaic:terminal/command-output": { payload: CommandOutput, reply: CommandOutputReply },
  "mozaic:terminal/output-text": { payload: OutputText, reply: OutputTextReply },
} as const

export const queries = {
  "mozaic:terminal/current-session": { args: CurrentSession, reply: CurrentSessionReply },
  "mozaic:terminal/folder": { args: Folder, reply: FolderReply },
  "mozaic:terminal/ports": { args: Ports, reply: PortsReply },
  "mozaic:terminal/port-chips": { args: PortChips, reply: PortChipsReply },
  "mozaic:terminal/server-rows": { args: ServerRows, reply: ServerRowsReply },
  "mozaic:terminal/last-blocks": { args: LastBlocks, reply: LastBlocksReply },
  "mozaic:terminal/commands": { args: Commands, reply: CommandsReply },
  "mozaic:terminal/sessions": { args: Sessions, reply: SessionsReply },
  "mozaic:terminal/find-block": { args: FindBlock, reply: FindBlockReply },
  "mozaic:terminal/items": { args: Items, reply: ItemsReply },
  "mozaic:terminal/panel": { args: Panel, reply: PanelReply },
  "mozaic:terminal/cwd": { args: Cwd, reply: CwdReply },
  "mozaic:terminal/busy": { args: Busy, reply: BusyReply },
  "mozaic:terminal/command-state": { args: CommandState, reply: CommandStateReply },
} as const
