import { Schema } from "effect"
import { OptionalField, S32, U32, WitBool, WitString } from "@mozaic/wit-json"
import { Block, Entry, Here } from "./mozaic_ui.ts"

export { Block, Entry, Here }

export const Panel = Schema.Struct({
  panel: WitString,
  kind: WitString,
})
export type Panel = typeof Panel.Type

export const Group = Schema.Struct({
  group: WitString,
  name: WitString,
  color: WitString,
  panels: Schema.Array(WitString),
})
export type Group = typeof Group.Type

export const Link = Schema.Struct({
  panel: WitString,
  terminal: WitString,
})
export type Link = typeof Link.Type

export const PanelName = Schema.Struct({
  panel: WitString,
  name: WitString,
})
export type PanelName = typeof PanelName.Type

export const Workspace = Schema.Struct({
  workspace: WitString,
  name: WitString,
  glyph: WitString,
  color: WitString,
  panels: Schema.Array(Panel),
  groups: Schema.Array(Group),
  folders: Schema.Array(WitString),
})
export type Workspace = typeof Workspace.Type

export const FolderWhy = Schema.Literals(["firstTerminal", "offer", "you"])
export type FolderWhy = typeof FolderWhy.Type

export const TemplatePanel = Schema.Struct({
  id: WitString,
  kind: WitString,
  cwd: OptionalField(WitString),
  run: OptionalField(WitString),
  path: OptionalField(WitString),
  view: OptionalField(WitString),
})
export type TemplatePanel = typeof TemplatePanel.Type

export const TemplateGroup = Schema.Struct({
  name: WitString,
  color: OptionalField(WitString),
  panels: Schema.Array(WitString),
})
export type TemplateGroup = typeof TemplateGroup.Type

export const TemplatePlace = Schema.Struct({
  panel: WitString,
  x: S32,
  y: S32,
  w: U32,
  h: U32,
})
export type TemplatePlace = typeof TemplatePlace.Type

export const Template = Schema.Struct({
  name: WitString,
  glyph: OptionalField(WitString),
  color: OptionalField(WitString),
  panels: Schema.Array(TemplatePanel),
  groups: Schema.Array(TemplateGroup),
  places: Schema.Array(TemplatePlace),
  collapsed: Schema.Array(WitString),
  collapsedGroups: Schema.Array(WitString),
  view: OptionalField(WitString),
})
export type Template = typeof Template.Type

export const TemplateFile = Schema.Struct({
  file: WitString,
  name: WitString,
})
export type TemplateFile = typeof TemplateFile.Type

export const ListedPanel = Schema.Struct({
  panel: WitString,
  kind: WitString,
  folder: OptionalField(WitString),
  running: WitBool,
  path: OptionalField(WitString),
  yours: WitBool,
})
export type ListedPanel = typeof ListedPanel.Type

export const ListedWorkspace = Schema.Struct({
  name: WitString,
  open: WitBool,
  panels: Schema.Array(ListedPanel),
})
export type ListedWorkspace = typeof ListedWorkspace.Type

export const ClosedPanel = Schema.Struct({
  workspace: WitString,
  panel: WitString,
  kind: WitString,
  key: OptionalField(WitString),
  folder: OptionalField(WitString),
  name: OptionalField(WitString),
  group: OptionalField(Group),
  x: S32,
  y: S32,
  w: U32,
  h: U32,
})
export type ClosedPanel = typeof ClosedPanel.Type

export const AllPanels = Schema.Struct({
  you: WitString,
  workspaces: Schema.Array(ListedWorkspace),
})
export type AllPanels = typeof AllPanels.Type

export const FolderAdded = Schema.Struct({
  workspace: WitString,
  folder: WitString,
  why: FolderWhy,
})
export type FolderAdded = typeof FolderAdded.Type

export const FolderRemoved = Schema.Struct({
  workspace: WitString,
  folder: WitString,
})
export type FolderRemoved = typeof FolderRemoved.Type

export const PanelRenamed = Schema.Struct({
  panel: WitString,
  name: OptionalField(WitString),
})
export type PanelRenamed = typeof PanelRenamed.Type

export const WorkspaceCreated = Schema.Struct({
  workspace: WitString,
  name: WitString,
  glyph: WitString,
  color: WitString,
})
export type WorkspaceCreated = typeof WorkspaceCreated.Type

export const WorkspaceRenamed = Schema.Struct({
  workspace: WitString,
  name: WitString,
})
export type WorkspaceRenamed = typeof WorkspaceRenamed.Type

export const WorkspacesArranged = Schema.Struct({
  order: Schema.Array(WitString),
})
export type WorkspacesArranged = typeof WorkspacesArranged.Type

export const WorkspaceOpened = Schema.Struct({
  workspace: WitString,
})
export type WorkspaceOpened = typeof WorkspaceOpened.Type

export const WorkspaceClosed = Schema.Struct({
  workspace: WitString,
})
export type WorkspaceClosed = typeof WorkspaceClosed.Type

export const PanelAdded = Schema.Struct({
  workspace: WitString,
  panel: Panel,
})
export type PanelAdded = typeof PanelAdded.Type

export const PanelRemoved = Schema.Struct({
  workspace: WitString,
  panel: WitString,
})
export type PanelRemoved = typeof PanelRemoved.Type

export const PanelClosed = Schema.Struct({
  closed: ClosedPanel,
})
export type PanelClosed = typeof PanelClosed.Type

export const ClosedForgotten = Schema.Struct({
  panel: WitString,
})
export type ClosedForgotten = typeof ClosedForgotten.Type

export const GroupMade = Schema.Struct({
  workspace: WitString,
  group: Group,
})
export type GroupMade = typeof GroupMade.Type

export const GroupJoined = Schema.Struct({
  workspace: WitString,
  group: WitString,
  panels: Schema.Array(WitString),
})
export type GroupJoined = typeof GroupJoined.Type

export const GroupLeft = Schema.Struct({
  workspace: WitString,
  panel: WitString,
})
export type GroupLeft = typeof GroupLeft.Type

export const GroupRenamed = Schema.Struct({
  workspace: WitString,
  group: WitString,
  name: WitString,
})
export type GroupRenamed = typeof GroupRenamed.Type

export const GroupRecolored = Schema.Struct({
  workspace: WitString,
  group: WitString,
  color: WitString,
})
export type GroupRecolored = typeof GroupRecolored.Type

export const GroupUnlinked = Schema.Struct({
  workspace: WitString,
  group: WitString,
})
export type GroupUnlinked = typeof GroupUnlinked.Type

export const PanelLinked = Schema.Struct({
  link: Link,
})
export type PanelLinked = typeof PanelLinked.Type

export const SuggestionDismissed = Schema.Struct({
  workspace: WitString,
  key: WitString,
})
export type SuggestionDismissed = typeof SuggestionDismissed.Type

export const TemplateAsked = Schema.Struct({
  template: Template,
  folders: Schema.Array(WitString),
})
export type TemplateAsked = typeof TemplateAsked.Type

export const StartsWith = Schema.Literals(["terminal", "nothing"])
export type StartsWith = typeof StartsWith.Type

export const Settings = Schema.Struct({
  startsWith: StartsWith,
  suggestGroups: WitBool,
})
export type Settings = typeof Settings.Type

export const CreateWorkspace = Schema.Struct({
  name: WitString,
  glyph: OptionalField(WitString),
  color: OptionalField(WitString),
})
export type CreateWorkspace = typeof CreateWorkspace.Type

export const CreateWorkspaceReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type CreateWorkspaceReply = typeof CreateWorkspaceReply.Type

export const RenameWorkspace = Schema.Struct({
  workspace: WitString,
  name: WitString,
})
export type RenameWorkspace = typeof RenameWorkspace.Type

export const RenameWorkspaceReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RenameWorkspaceReply = typeof RenameWorkspaceReply.Type

export const OpenWorkspace = Schema.Struct({
  workspace: WitString,
})
export type OpenWorkspace = typeof OpenWorkspace.Type

export const OpenWorkspaceReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenWorkspaceReply = typeof OpenWorkspaceReply.Type

export const CloseWorkspace = Schema.Struct({
  workspace: WitString,
})
export type CloseWorkspace = typeof CloseWorkspace.Type

export const CloseWorkspaceReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CloseWorkspaceReply = typeof CloseWorkspaceReply.Type

export const ArrangeWorkspaces = Schema.Struct({
  order: Schema.Array(WitString),
})
export type ArrangeWorkspaces = typeof ArrangeWorkspaces.Type

export const ArrangeWorkspacesReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ArrangeWorkspacesReply = typeof ArrangeWorkspacesReply.Type

export const ListPanels = Schema.Struct({})
export type ListPanels = typeof ListPanels.Type

export const ListPanelsReply = Schema.Union([Schema.TaggedStruct("ok", { value: AllPanels }), Schema.TaggedStruct("err", { value: WitString })])
export type ListPanelsReply = typeof ListPanelsReply.Type

export const AddPanel = Schema.Struct({
  workspace: WitString,
  panel: WitString,
  kind: WitString,
})
export type AddPanel = typeof AddPanel.Type

export const AddPanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type AddPanelReply = typeof AddPanelReply.Type

export const RemovePanel = Schema.Struct({
  workspace: WitString,
  panel: WitString,
})
export type RemovePanel = typeof RemovePanel.Type

export const RemovePanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RemovePanelReply = typeof RemovePanelReply.Type

export const ClosePanel = Schema.Struct({
  closed: ClosedPanel,
})
export type ClosePanel = typeof ClosePanel.Type

export const ClosePanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ClosePanelReply = typeof ClosePanelReply.Type

export const ForgetClosed = Schema.Struct({
  panel: WitString,
})
export type ForgetClosed = typeof ForgetClosed.Type

export const ForgetClosedReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ForgetClosedReply = typeof ForgetClosedReply.Type

export const MakeGroup = Schema.Struct({
  workspace: WitString,
  panels: Schema.Array(WitString),
  name: OptionalField(WitString),
})
export type MakeGroup = typeof MakeGroup.Type

export const MakeGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type MakeGroupReply = typeof MakeGroupReply.Type

export const JoinGroup = Schema.Struct({
  workspace: WitString,
  group: WitString,
  panels: Schema.Array(WitString),
})
export type JoinGroup = typeof JoinGroup.Type

export const JoinGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type JoinGroupReply = typeof JoinGroupReply.Type

export const LeaveGroup = Schema.Struct({
  workspace: WitString,
  panel: WitString,
})
export type LeaveGroup = typeof LeaveGroup.Type

export const LeaveGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type LeaveGroupReply = typeof LeaveGroupReply.Type

export const RenameGroup = Schema.Struct({
  workspace: WitString,
  group: WitString,
  name: WitString,
})
export type RenameGroup = typeof RenameGroup.Type

export const RenameGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RenameGroupReply = typeof RenameGroupReply.Type

export const ColorGroup = Schema.Struct({
  workspace: WitString,
  group: WitString,
  color: WitString,
})
export type ColorGroup = typeof ColorGroup.Type

export const ColorGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ColorGroupReply = typeof ColorGroupReply.Type

export const UnlinkGroup = Schema.Struct({
  workspace: WitString,
  group: WitString,
})
export type UnlinkGroup = typeof UnlinkGroup.Type

export const UnlinkGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type UnlinkGroupReply = typeof UnlinkGroupReply.Type

export const LinkPanel = Schema.Struct({
  panel: WitString,
  terminal: WitString,
})
export type LinkPanel = typeof LinkPanel.Type

export const LinkPanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type LinkPanelReply = typeof LinkPanelReply.Type

export const DismissSuggestion = Schema.Struct({
  workspace: WitString,
  key: WitString,
})
export type DismissSuggestion = typeof DismissSuggestion.Type

export const DismissSuggestionReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type DismissSuggestionReply = typeof DismissSuggestionReply.Type

export const OpenTemplate = Schema.Struct({
  template: Template,
})
export type OpenTemplate = typeof OpenTemplate.Type

export const OpenTemplateReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenTemplateReply = typeof OpenTemplateReply.Type

export const ListTemplates = Schema.Struct({})
export type ListTemplates = typeof ListTemplates.Type

export const ListTemplatesReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(TemplateFile) }), Schema.TaggedStruct("err", { value: WitString })])
export type ListTemplatesReply = typeof ListTemplatesReply.Type

export const ReadTemplate = Schema.Struct({
  file: WitString,
})
export type ReadTemplate = typeof ReadTemplate.Type

export const ReadTemplateReply = Schema.Union([Schema.TaggedStruct("ok", { value: Template }), Schema.TaggedStruct("err", { value: WitString })])
export type ReadTemplateReply = typeof ReadTemplateReply.Type

export const SaveTemplate = Schema.Struct({
  file: WitString,
  template: Template,
  replace: WitBool,
})
export type SaveTemplate = typeof SaveTemplate.Type

export const SaveTemplateReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SaveTemplateReply = typeof SaveTemplateReply.Type

export const NewWorkspace = Schema.Struct({
  name: WitString,
  here: OptionalField(Here),
})
export type NewWorkspace = typeof NewWorkspace.Type

export const NewWorkspaceReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type NewWorkspaceReply = typeof NewWorkspaceReply.Type

export const TemplateMenu = Schema.Struct({})
export type TemplateMenu = typeof TemplateMenu.Type

export const TemplateMenuReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Entry) }), Schema.TaggedStruct("err", { value: WitString })])
export type TemplateMenuReply = typeof TemplateMenuReply.Type

export const OpenTemplateFile = Schema.Struct({
  file: WitString,
})
export type OpenTemplateFile = typeof OpenTemplateFile.Type

export const OpenTemplateFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenTemplateFileReply = typeof OpenTemplateFileReply.Type

export const SaveWorkspaceTemplate = Schema.Struct({
  workspace: WitString,
  file: WitString,
})
export type SaveWorkspaceTemplate = typeof SaveWorkspaceTemplate.Type

export const SaveWorkspaceTemplateReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SaveWorkspaceTemplateReply = typeof SaveWorkspaceTemplateReply.Type

export const RenamePanel = Schema.Struct({
  panel: WitString,
  name: OptionalField(WitString),
})
export type RenamePanel = typeof RenamePanel.Type

export const RenamePanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RenamePanelReply = typeof RenamePanelReply.Type

export const AddFolder = Schema.Struct({
  workspace: WitString,
  folder: WitString,
})
export type AddFolder = typeof AddFolder.Type

export const AddFolderReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type AddFolderReply = typeof AddFolderReply.Type

export const RemoveFolder = Schema.Struct({
  workspace: WitString,
  folder: WitString,
})
export type RemoveFolder = typeof RemoveFolder.Type

export const RemoveFolderReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RemoveFolderReply = typeof RemoveFolderReply.Type

export const Workspaces = Schema.Struct({})
export type Workspaces = typeof Workspaces.Type

export const WorkspacesReply = Schema.Array(Workspace)
export type WorkspacesReply = typeof WorkspacesReply.Type

export const Links = Schema.Struct({})
export type Links = typeof Links.Type

export const LinksReply = Schema.Array(Link)
export type LinksReply = typeof LinksReply.Type

export const Opened = Schema.Struct({})
export type Opened = typeof Opened.Type

export const OpenedReply = Schema.NullOr(WitString)
export type OpenedReply = typeof OpenedReply.Type

export const ClosedPanels = Schema.Struct({})
export type ClosedPanels = typeof ClosedPanels.Type

export const ClosedPanelsReply = Schema.Array(ClosedPanel)
export type ClosedPanelsReply = typeof ClosedPanelsReply.Type

export const PanelNames = Schema.Struct({})
export type PanelNames = typeof PanelNames.Type

export const PanelNamesReply = Schema.Array(PanelName)
export type PanelNamesReply = typeof PanelNamesReply.Type

export const Folderless = Schema.Struct({})
export type Folderless = typeof Folderless.Type

export const FolderlessReply = Schema.Array(WitString)
export type FolderlessReply = typeof FolderlessReply.Type

export const Suggestion = Schema.Struct({
  here: Here,
})
export type Suggestion = typeof Suggestion.Type

export const SuggestionReply = Schema.Array(Block)
export type SuggestionReply = typeof SuggestionReply.Type

export const App = Schema.Struct({
  here: Here,
})
export type App = typeof App.Type

export const AppReply = Schema.Array(Block)
export type AppReply = typeof AppReply.Type

export const facts = {
  "mozaic:workspace/folder-added": FolderAdded,
  "mozaic:workspace/folder-removed": FolderRemoved,
  "mozaic:workspace/panel-renamed": PanelRenamed,
  "mozaic:workspace/workspace-created": WorkspaceCreated,
  "mozaic:workspace/workspace-renamed": WorkspaceRenamed,
  "mozaic:workspace/workspaces-arranged": WorkspacesArranged,
  "mozaic:workspace/workspace-opened": WorkspaceOpened,
  "mozaic:workspace/workspace-closed": WorkspaceClosed,
  "mozaic:workspace/panel-added": PanelAdded,
  "mozaic:workspace/panel-removed": PanelRemoved,
  "mozaic:workspace/panel-closed": PanelClosed,
  "mozaic:workspace/closed-forgotten": ClosedForgotten,
  "mozaic:workspace/group-made": GroupMade,
  "mozaic:workspace/group-joined": GroupJoined,
  "mozaic:workspace/group-left": GroupLeft,
  "mozaic:workspace/group-renamed": GroupRenamed,
  "mozaic:workspace/group-recolored": GroupRecolored,
  "mozaic:workspace/group-unlinked": GroupUnlinked,
  "mozaic:workspace/panel-linked": PanelLinked,
  "mozaic:workspace/suggestion-dismissed": SuggestionDismissed,
} as const

export const live = {
  "mozaic:workspace/template-asked": TemplateAsked,
} as const

export const requests = {
  "mozaic:workspace/create-workspace": { payload: CreateWorkspace, reply: CreateWorkspaceReply },
  "mozaic:workspace/rename-workspace": { payload: RenameWorkspace, reply: RenameWorkspaceReply },
  "mozaic:workspace/open-workspace": { payload: OpenWorkspace, reply: OpenWorkspaceReply },
  "mozaic:workspace/close-workspace": { payload: CloseWorkspace, reply: CloseWorkspaceReply },
  "mozaic:workspace/arrange-workspaces": { payload: ArrangeWorkspaces, reply: ArrangeWorkspacesReply },
  "mozaic:workspace/list-panels": { payload: ListPanels, reply: ListPanelsReply },
  "mozaic:workspace/add-panel": { payload: AddPanel, reply: AddPanelReply },
  "mozaic:workspace/remove-panel": { payload: RemovePanel, reply: RemovePanelReply },
  "mozaic:workspace/close-panel": { payload: ClosePanel, reply: ClosePanelReply },
  "mozaic:workspace/forget-closed": { payload: ForgetClosed, reply: ForgetClosedReply },
  "mozaic:workspace/make-group": { payload: MakeGroup, reply: MakeGroupReply },
  "mozaic:workspace/join-group": { payload: JoinGroup, reply: JoinGroupReply },
  "mozaic:workspace/leave-group": { payload: LeaveGroup, reply: LeaveGroupReply },
  "mozaic:workspace/rename-group": { payload: RenameGroup, reply: RenameGroupReply },
  "mozaic:workspace/color-group": { payload: ColorGroup, reply: ColorGroupReply },
  "mozaic:workspace/unlink-group": { payload: UnlinkGroup, reply: UnlinkGroupReply },
  "mozaic:workspace/link-panel": { payload: LinkPanel, reply: LinkPanelReply },
  "mozaic:workspace/dismiss-suggestion": { payload: DismissSuggestion, reply: DismissSuggestionReply },
  "mozaic:workspace/open-template": { payload: OpenTemplate, reply: OpenTemplateReply },
  "mozaic:workspace/list-templates": { payload: ListTemplates, reply: ListTemplatesReply },
  "mozaic:workspace/read-template": { payload: ReadTemplate, reply: ReadTemplateReply },
  "mozaic:workspace/save-template": { payload: SaveTemplate, reply: SaveTemplateReply },
  "mozaic:workspace/new-workspace": { payload: NewWorkspace, reply: NewWorkspaceReply },
  "mozaic:workspace/template-menu": { payload: TemplateMenu, reply: TemplateMenuReply },
  "mozaic:workspace/open-template-file": { payload: OpenTemplateFile, reply: OpenTemplateFileReply },
  "mozaic:workspace/save-workspace-template": { payload: SaveWorkspaceTemplate, reply: SaveWorkspaceTemplateReply },
  "mozaic:workspace/rename-panel": { payload: RenamePanel, reply: RenamePanelReply },
  "mozaic:workspace/add-folder": { payload: AddFolder, reply: AddFolderReply },
  "mozaic:workspace/remove-folder": { payload: RemoveFolder, reply: RemoveFolderReply },
} as const

export const queries = {
  "mozaic:workspace/workspaces": { args: Workspaces, reply: WorkspacesReply },
  "mozaic:workspace/links": { args: Links, reply: LinksReply },
  "mozaic:workspace/opened": { args: Opened, reply: OpenedReply },
  "mozaic:workspace/closed-panels": { args: ClosedPanels, reply: ClosedPanelsReply },
  "mozaic:workspace/panel-names": { args: PanelNames, reply: PanelNamesReply },
  "mozaic:workspace/folderless": { args: Folderless, reply: FolderlessReply },
  "mozaic:workspace/suggestion": { args: Suggestion, reply: SuggestionReply },
  "mozaic:workspace/app": { args: App, reply: AppReply },
} as const
