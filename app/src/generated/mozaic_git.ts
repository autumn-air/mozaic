import { Schema } from "effect"
import { OptionalField, U32, WitBool, WitString } from "@mozaic/wit-json"
import { Block, Entry, Item } from "./mozaic_ui.ts"

export { Block, Entry, Item }

export const Repo = Schema.Struct({
  root: WitString,
  branch: WitString,
  ahead: U32,
  behind: U32,
  changed: U32,
})
export type Repo = typeof Repo.Type

export const Branch = Schema.Struct({
  name: WitString,
  current: WitBool,
})
export type Branch = typeof Branch.Type

export const FileState = Schema.Struct({
  unstaged: WitBool,
  staged: WitBool,
})
export type FileState = typeof FileState.Type

export const FileSeen = Schema.Struct({
  state: OptionalField(FileState),
})
export type FileSeen = typeof FileSeen.Type

export const RepoSeen = Schema.Struct({
  repo: OptionalField(Repo),
})
export type RepoSeen = typeof RepoSeen.Type

export const DefaultBranchSeen = Schema.Struct({
  name: OptionalField(WitString),
})
export type DefaultBranchSeen = typeof DefaultBranchSeen.Type

export const BranchChanged = Schema.Struct({
  root: WitString,
  previous: WitString,
  current: WitString,
})
export type BranchChanged = typeof BranchChanged.Type

export const CheckoutSeen = Schema.Struct({
  repo: OptionalField(Repo),
})
export type CheckoutSeen = typeof CheckoutSeen.Type

export const PanelFollowed = Schema.Struct({
  panel: WitString,
})
export type PanelFollowed = typeof PanelFollowed.Type

export const PanelUnfollowed = Schema.Struct({
  panel: WitString,
})
export type PanelUnfollowed = typeof PanelUnfollowed.Type

export const BranchOrder = Schema.Literals(["recentCommit", "recentCheckout", "name"])
export type BranchOrder = typeof BranchOrder.Type

export const Settings = Schema.Struct({
  sortBranches: BranchOrder,
  fileButtons: WitBool,
})
export type Settings = typeof Settings.Type

export const Branches = Schema.Struct({})
export type Branches = typeof Branches.Type

export const BranchesReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Branch) }), Schema.TaggedStruct("err", { value: WitString })])
export type BranchesReply = typeof BranchesReply.Type

export const SwitchBranch = Schema.Struct({
  name: WitString,
  create: WitBool,
})
export type SwitchBranch = typeof SwitchBranch.Type

export const SwitchBranchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SwitchBranchReply = typeof SwitchBranchReply.Type

export const RepoOf = Schema.Struct({
  path: WitString,
})
export type RepoOf = typeof RepoOf.Type

export const RepoOfReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.NullOr(Repo) }), Schema.TaggedStruct("err", { value: WitString })])
export type RepoOfReply = typeof RepoOfReply.Type

export const BranchMenu = Schema.Struct({})
export type BranchMenu = typeof BranchMenu.Type

export const BranchMenuReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Entry) }), Schema.TaggedStruct("err", { value: WitString })])
export type BranchMenuReply = typeof BranchMenuReply.Type

export const StageFile = Schema.Struct({})
export type StageFile = typeof StageFile.Type

export const StageFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type StageFileReply = typeof StageFileReply.Type

export const CommitFile = Schema.Struct({
  message: WitString,
})
export type CommitFile = typeof CommitFile.Type

export const CommitFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CommitFileReply = typeof CommitFileReply.Type

export const CurrentRepo = Schema.Struct({})
export type CurrentRepo = typeof CurrentRepo.Type

export const CurrentRepoReply = Schema.NullOr(Repo)
export type CurrentRepoReply = typeof CurrentRepoReply.Type

export const CurrentBranch = Schema.Struct({})
export type CurrentBranch = typeof CurrentBranch.Type

export const CurrentBranchReply = Schema.NullOr(Item)
export type CurrentBranchReply = typeof CurrentBranchReply.Type

export const FileStatus = Schema.Struct({})
export type FileStatus = typeof FileStatus.Type

export const FileStatusReply = Schema.NullOr(FileState)
export type FileStatusReply = typeof FileStatusReply.Type

export const FileCheckout = Schema.Struct({})
export type FileCheckout = typeof FileCheckout.Type

export const FileCheckoutReply = Schema.NullOr(Repo)
export type FileCheckoutReply = typeof FileCheckoutReply.Type

export const Followed = Schema.Struct({})
export type Followed = typeof Followed.Type

export const FollowedReply = Schema.Array(WitString)
export type FollowedReply = typeof FollowedReply.Type

export const FileTools = Schema.Struct({})
export type FileTools = typeof FileTools.Type

export const FileToolsReply = Schema.Array(Block)
export type FileToolsReply = typeof FileToolsReply.Type

export const facts = {
  "mozaic:git/file-seen": FileSeen,
  "mozaic:git/repo-seen": RepoSeen,
  "mozaic:git/default-branch-seen": DefaultBranchSeen,
  "mozaic:git/branch-changed": BranchChanged,
  "mozaic:git/checkout-seen": CheckoutSeen,
  "mozaic:git/panel-followed": PanelFollowed,
  "mozaic:git/panel-unfollowed": PanelUnfollowed,
} as const

export const requests = {
  "mozaic:git/branches": { payload: Branches, reply: BranchesReply },
  "mozaic:git/switch-branch": { payload: SwitchBranch, reply: SwitchBranchReply },
  "mozaic:git/repo-of": { payload: RepoOf, reply: RepoOfReply },
  "mozaic:git/branch-menu": { payload: BranchMenu, reply: BranchMenuReply },
  "mozaic:git/stage-file": { payload: StageFile, reply: StageFileReply },
  "mozaic:git/commit-file": { payload: CommitFile, reply: CommitFileReply },
} as const

export const queries = {
  "mozaic:git/current-repo": { args: CurrentRepo, reply: CurrentRepoReply },
  "mozaic:git/current-branch": { args: CurrentBranch, reply: CurrentBranchReply },
  "mozaic:git/file-status": { args: FileStatus, reply: FileStatusReply },
  "mozaic:git/file-checkout": { args: FileCheckout, reply: FileCheckoutReply },
  "mozaic:git/followed": { args: Followed, reply: FollowedReply },
  "mozaic:git/file-tools": { args: FileTools, reply: FileToolsReply },
} as const
