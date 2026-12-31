import { Schema } from "effect"
import { OptionalField, U32, WitBool, WitString } from "@mozaic/wit-json"
import { Block, Item, Selection } from "./mozaic_ui.ts"

export { Block, Item, Selection }

export const Delivery = Schema.Literals(["started", "steered", "queued"])
export type Delivery = typeof Delivery.Type

export const Comment = Schema.Struct({
  author: WitString,
  agent: WitBool,
  text: WitString,
})
export type Comment = typeof Comment.Type

export const Listing = Schema.Struct({
  subject: WitString,
  thread: WitString,
  quote: WitString,
  place: WitString,
})
export type Listing = typeof Listing.Type

export const UnsentComment = Schema.Struct({
  at: U32,
  author: WitString,
  text: WitString,
  place: WitString,
  reply: WitBool,
  to: OptionalField(WitString),
  reason: WitString,
})
export type UnsentComment = typeof UnsentComment.Type

export const Thread = Schema.Struct({
  id: WitString,
  quote: WitString,
  line: OptionalField(U32),
  resolved: WitBool,
  comments: Schema.Array(Comment),
  agent: OptionalField(WitString),
  agentName: OptionalField(WitString),
  place: OptionalField(WitString),
  answering: WitBool,
  unread: WitBool,
  anchor: OptionalField(WitString),
})
export type Thread = typeof Thread.Type

export const ThreadListed = Schema.Struct({
  listing: Listing,
})
export type ThreadListed = typeof ThreadListed.Type

export const ThreadPlaced = Schema.Struct({
  thread: WitString,
  panel: WitString,
})
export type ThreadPlaced = typeof ThreadPlaced.Type

export const ThreadAnchored = Schema.Struct({
  thread: WitString,
  anchor: WitString,
})
export type ThreadAnchored = typeof ThreadAnchored.Type

export const ThreadStarted = Schema.Struct({
  quote: WitString,
  line: OptionalField(U32),
  author: WitString,
  text: WitString,
})
export type ThreadStarted = typeof ThreadStarted.Type

export const ThreadReplied = Schema.Struct({
  thread: WitString,
  comment: Comment,
})
export type ThreadReplied = typeof ThreadReplied.Type

export const ThreadAsked = Schema.Struct({
  thread: WitString,
  terminal: WitString,
  name: WitString,
  place: WitString,
})
export type ThreadAsked = typeof ThreadAsked.Type

export const ThreadDelivered = Schema.Struct({
  thread: WitString,
  delivery: Delivery,
})
export type ThreadDelivered = typeof ThreadDelivered.Type

export const ThreadUnsent = Schema.Struct({
  thread: WitString,
  author: WitString,
  text: WitString,
  place: WitString,
  reply: WitBool,
  to: OptionalField(WitString),
  reason: WitString,
})
export type ThreadUnsent = typeof ThreadUnsent.Type

export const ThreadAskingAgain = Schema.Struct({
  thread: WitString,
})
export type ThreadAskingAgain = typeof ThreadAskingAgain.Type

export const ThreadSeen = Schema.Struct({
  thread: WitString,
})
export type ThreadSeen = typeof ThreadSeen.Type

export const ThreadResolved = Schema.Struct({
  thread: WitString,
})
export type ThreadResolved = typeof ThreadResolved.Type

export const ThreadReopened = Schema.Struct({
  thread: WitString,
})
export type ThreadReopened = typeof ThreadReopened.Type

export const AgentsOffered = Schema.Literals(["thisWorkspace", "everyAgent"])
export type AgentsOffered = typeof AgentsOffered.Type

export const Settings = Schema.Struct({
  yourName: WitString,
  inbox: WitBool,
  agents: AgentsOffered,
})
export type Settings = typeof Settings.Type

export const StartThread = Schema.Struct({
  selection: Selection,
  text: WitString,
})
export type StartThread = typeof StartThread.Type

export const StartThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type StartThreadReply = typeof StartThreadReply.Type

export const AnchorThread = Schema.Struct({
  panel: WitString,
  quote: WitString,
  anchor: WitString,
})
export type AnchorThread = typeof AnchorThread.Type

export const AnchorThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type AnchorThreadReply = typeof AnchorThreadReply.Type

export const ReplyThread = Schema.Struct({
  thread: WitString,
  text: WitString,
})
export type ReplyThread = typeof ReplyThread.Type

export const ReplyThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ReplyThreadReply = typeof ReplyThreadReply.Type

export const AskAgain = Schema.Struct({
  thread: WitString,
})
export type AskAgain = typeof AskAgain.Type

export const AskAgainReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type AskAgainReply = typeof AskAgainReply.Type

export const SeeThread = Schema.Struct({
  thread: WitString,
})
export type SeeThread = typeof SeeThread.Type

export const SeeThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SeeThreadReply = typeof SeeThreadReply.Type

export const ClaudeTarget = Schema.Struct({
  panel: WitString,
})
export type ClaudeTarget = typeof ClaudeTarget.Type

export const ClaudeTargetReply = Schema.Union([Schema.TaggedStruct("ok", { value: Item }), Schema.TaggedStruct("err", { value: WitString })])
export type ClaudeTargetReply = typeof ClaudeTargetReply.Type

export const LinkTerminal = Schema.Struct({
  panel: WitString,
  terminal: WitString,
})
export type LinkTerminal = typeof LinkTerminal.Type

export const LinkTerminalReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type LinkTerminalReply = typeof LinkTerminalReply.Type

export const ResolveThread = Schema.Struct({
  thread: WitString,
})
export type ResolveThread = typeof ResolveThread.Type

export const ResolveThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ResolveThreadReply = typeof ResolveThreadReply.Type

export const ReopenThread = Schema.Struct({
  thread: WitString,
})
export type ReopenThread = typeof ReopenThread.Type

export const ReopenThreadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ReopenThreadReply = typeof ReopenThreadReply.Type

export const Threads = Schema.Struct({})
export type Threads = typeof Threads.Type

export const ThreadsReply = Schema.Array(Thread)
export type ThreadsReply = typeof ThreadsReply.Type

export const Unsent = Schema.Struct({
  thread: WitString,
})
export type Unsent = typeof Unsent.Type

export const UnsentReply = Schema.NullOr(UnsentComment)
export type UnsentReply = typeof UnsentReply.Type

export const PanelOf = Schema.Struct({
  thread: WitString,
})
export type PanelOf = typeof PanelOf.Type

export const PanelOfReply = Schema.NullOr(WitString)
export type PanelOfReply = typeof PanelOfReply.Type

export const Listings = Schema.Struct({})
export type Listings = typeof Listings.Type

export const ListingsReply = Schema.Array(Listing)
export type ListingsReply = typeof ListingsReply.Type

export const ThreadCard = Schema.Struct({
  thread: WitString,
})
export type ThreadCard = typeof ThreadCard.Type

export const ThreadCardReply = Schema.Array(Block)
export type ThreadCardReply = typeof ThreadCardReply.Type

export const facts = {
  "mozaic:threads/thread-listed": ThreadListed,
  "mozaic:threads/thread-placed": ThreadPlaced,
  "mozaic:threads/thread-anchored": ThreadAnchored,
  "mozaic:threads/thread-started": ThreadStarted,
  "mozaic:threads/thread-replied": ThreadReplied,
  "mozaic:threads/thread-asked": ThreadAsked,
  "mozaic:threads/thread-delivered": ThreadDelivered,
  "mozaic:threads/thread-unsent": ThreadUnsent,
  "mozaic:threads/thread-asking-again": ThreadAskingAgain,
  "mozaic:threads/thread-seen": ThreadSeen,
  "mozaic:threads/thread-resolved": ThreadResolved,
  "mozaic:threads/thread-reopened": ThreadReopened,
} as const

export const requests = {
  "mozaic:threads/start-thread": { payload: StartThread, reply: StartThreadReply },
  "mozaic:threads/anchor-thread": { payload: AnchorThread, reply: AnchorThreadReply },
  "mozaic:threads/reply-thread": { payload: ReplyThread, reply: ReplyThreadReply },
  "mozaic:threads/ask-again": { payload: AskAgain, reply: AskAgainReply },
  "mozaic:threads/see-thread": { payload: SeeThread, reply: SeeThreadReply },
  "mozaic:threads/claude-target": { payload: ClaudeTarget, reply: ClaudeTargetReply },
  "mozaic:threads/link-terminal": { payload: LinkTerminal, reply: LinkTerminalReply },
  "mozaic:threads/resolve-thread": { payload: ResolveThread, reply: ResolveThreadReply },
  "mozaic:threads/reopen-thread": { payload: ReopenThread, reply: ReopenThreadReply },
} as const

export const queries = {
  "mozaic:threads/threads": { args: Threads, reply: ThreadsReply },
  "mozaic:threads/unsent": { args: Unsent, reply: UnsentReply },
  "mozaic:threads/panel-of": { args: PanelOf, reply: PanelOfReply },
  "mozaic:threads/listings": { args: Listings, reply: ListingsReply },
  "mozaic:threads/thread-card": { args: ThreadCard, reply: ThreadCardReply },
} as const
