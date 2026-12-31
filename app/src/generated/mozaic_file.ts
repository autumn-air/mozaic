import { Schema } from "effect"
import { OptionalField, U32, U64, WitBool, WitString } from "@mozaic/wit-json"
import { ContentRef } from "./mozaic_common.ts"
import { Block, Here, NewPanel, TreeNode } from "./mozaic_ui.ts"

export { ContentRef }

export { Block, Here, NewPanel, TreeNode }

export const View = Schema.Literals(["read", "edit"])
export type View = typeof View.Type

export const OpenedFile = Schema.Struct({
  path: WitString,
  view: View,
})
export type OpenedFile = typeof OpenedFile.Type

export const Loaded = Schema.Struct({
  content: ContentRef,
  modified: U64,
})
export type Loaded = typeof Loaded.Type

export const FileOpened = Schema.Struct({
  file: OpenedFile,
})
export type FileOpened = typeof FileOpened.Type

export const FilePreviewed = Schema.Struct({
  file: OpenedFile,
})
export type FilePreviewed = typeof FilePreviewed.Type

export const FileKept = Schema.Struct({
  path: WitString,
})
export type FileKept = typeof FileKept.Type

export const FileClosed = Schema.Struct({
  path: OptionalField(WitString),
})
export type FileClosed = typeof FileClosed.Type

export const ViewChanged = Schema.Struct({
  view: View,
})
export type ViewChanged = typeof ViewChanged.Type

export const FileSaved = Schema.Struct({
  content: ContentRef,
})
export type FileSaved = typeof FileSaved.Type

export const FolderOpened = Schema.Struct({
  folder: WitString,
})
export type FolderOpened = typeof FolderOpened.Type

export const SearchStarted = Schema.Struct({
  text: WitString,
})
export type SearchStarted = typeof SearchStarted.Type

export const FoundLine = Schema.Struct({
  line: U32,
  column: U32,
  end: U32,
  text: WitString,
})
export type FoundLine = typeof FoundLine.Type

export const FoundFile = Schema.Struct({
  path: WitString,
  lines: Schema.Array(FoundLine),
})
export type FoundFile = typeof FoundFile.Type

export const SearchFinished = Schema.Struct({
  files: Schema.Array(FoundFile),
  cut: WitBool,
  problem: OptionalField(WitString),
})
export type SearchFinished = typeof SearchFinished.Type

export const FileChanged = Schema.Struct({
  modified: U64,
})
export type FileChanged = typeof FileChanged.Type

export const FoldersChanged = Schema.Struct({
  folders: Schema.Array(WitString),
})
export type FoldersChanged = typeof FoldersChanged.Type

export const OpensAs = Schema.Literals(["read", "edit"])
export type OpensAs = typeof OpensAs.Type

export const CodeOpening = Schema.Literals(["theWholeFile", "justTheExcerpt"])
export type CodeOpening = typeof CodeOpening.Type

export const FilePath = WitString.pipe(Schema.brand("FilePath"))
export type FilePath = typeof FilePath.Type

export const Settings = Schema.Struct({
  newPanel: NewPanel,
  opensAs: OpensAs,
  codeFromClaude: CodeOpening,
  wrapLines: WitBool,
  lineNumbers: WitBool,
  closeBrackets: WitBool,
  notes: FilePath,
  showHidden: WitBool,
  leftOut: Schema.Array(WitString),
  preview: WitBool,
  autoSave: WitBool,
})
export type Settings = typeof Settings.Type

export const Open = Schema.Struct({
  path: WitString,
  beside: OptionalField(WitString),
})
export type Open = typeof Open.Type

export const OpenReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenReply = typeof OpenReply.Type

export const Show = Schema.Struct({
  path: WitString,
})
export type Show = typeof Show.Type

export const ShowReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ShowReply = typeof ShowReply.Type

export const OpenAt = Schema.Struct({
  path: WitString,
  line: U32,
})
export type OpenAt = typeof OpenAt.Type

export const OpenAtReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenAtReply = typeof OpenAtReply.Type

export const OpenFile = Schema.Struct({
  path: WitString,
  view: View,
})
export type OpenFile = typeof OpenFile.Type

export const OpenFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenFileReply = typeof OpenFileReply.Type

export const OpenPath = Schema.Struct({
  path: WitString,
  view: OptionalField(View),
  preview: OptionalField(WitBool),
})
export type OpenPath = typeof OpenPath.Type

export const OpenPathReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenPathReply = typeof OpenPathReply.Type

export const OpenFolder = Schema.Struct({
  path: WitString,
})
export type OpenFolder = typeof OpenFolder.Type

export const OpenFolderReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type OpenFolderReply = typeof OpenFolderReply.Type

export const Keep = Schema.Struct({})
export type Keep = typeof Keep.Type

export const KeepReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type KeepReply = typeof KeepReply.Type

export const Load = Schema.Struct({})
export type Load = typeof Load.Type

export const LoadReply = Schema.Union([Schema.TaggedStruct("ok", { value: Loaded }), Schema.TaggedStruct("err", { value: WitString })])
export type LoadReply = typeof LoadReply.Type

export const Save = Schema.Struct({
  content: ContentRef,
  base: OptionalField(WitString),
})
export type Save = typeof Save.Type

export const SaveReply = Schema.Union([Schema.TaggedStruct("ok", { value: Loaded }), Schema.TaggedStruct("err", { value: WitString })])
export type SaveReply = typeof SaveReply.Type

export const PutBack = Schema.Struct({
  content: ContentRef,
})
export type PutBack = typeof PutBack.Type

export const PutBackReply = Schema.Union([Schema.TaggedStruct("ok", { value: Loaded }), Schema.TaggedStruct("err", { value: WitString })])
export type PutBackReply = typeof PutBackReply.Type

export const SetView = Schema.Struct({
  view: View,
})
export type SetView = typeof SetView.Type

export const SetViewReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SetViewReply = typeof SetViewReply.Type

export const CloseFile = Schema.Struct({})
export type CloseFile = typeof CloseFile.Type

export const CloseFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CloseFileReply = typeof CloseFileReply.Type

export const Image = Schema.Struct({
  path: WitString,
})
export type Image = typeof Image.Type

export const ImageReply = Schema.Union([Schema.TaggedStruct("ok", { value: ContentRef }), Schema.TaggedStruct("err", { value: WitString })])
export type ImageReply = typeof ImageReply.Type

export const Table = Schema.Struct({
  path: WitString,
  content: ContentRef,
})
export type Table = typeof Table.Type

export const TableReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Block) }), Schema.TaggedStruct("err", { value: WitString })])
export type TableReply = typeof TableReply.Type

export const Append = Schema.Struct({
  path: WitString,
  text: WitString,
})
export type Append = typeof Append.Type

export const AppendReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type AppendReply = typeof AppendReply.Type

export const AppendNote = Schema.Struct({
  text: WitString,
})
export type AppendNote = typeof AppendNote.Type

export const AppendNoteReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type AppendNoteReply = typeof AppendNoteReply.Type

export const NotesPath = Schema.Struct({})
export type NotesPath = typeof NotesPath.Type

export const NotesPathReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type NotesPathReply = typeof NotesPathReply.Type

export const ListFolder = Schema.Struct({
  path: WitString,
  beside: OptionalField(WitString),
})
export type ListFolder = typeof ListFolder.Type

export const ListFolderReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(TreeNode) }), Schema.TaggedStruct("err", { value: WitString })])
export type ListFolderReply = typeof ListFolderReply.Type

export const FindFiles = Schema.Struct({
  folder: WitString,
})
export type FindFiles = typeof FindFiles.Type

export const FindFilesReply = Schema.Union([Schema.TaggedStruct("ok", { value: ContentRef }), Schema.TaggedStruct("err", { value: WitString })])
export type FindFilesReply = typeof FindFilesReply.Type

export const NewFile = Schema.Struct({
  folder: WitString,
  name: WitString,
})
export type NewFile = typeof NewFile.Type

export const NewFileReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type NewFileReply = typeof NewFileReply.Type

export const NewFolder = Schema.Struct({
  folder: WitString,
  name: WitString,
})
export type NewFolder = typeof NewFolder.Type

export const NewFolderReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type NewFolderReply = typeof NewFolderReply.Type

export const Rename = Schema.Struct({
  path: WitString,
  name: WitString,
})
export type Rename = typeof Rename.Type

export const RenameReply = Schema.Union([Schema.TaggedStruct("ok", { value: WitString }), Schema.TaggedStruct("err", { value: WitString })])
export type RenameReply = typeof RenameReply.Type

export const Trash = Schema.Struct({
  path: WitString,
})
export type Trash = typeof Trash.Type

export const TrashReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type TrashReply = typeof TrashReply.Type

export const Reveal = Schema.Struct({
  path: WitString,
})
export type Reveal = typeof Reveal.Type

export const RevealReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RevealReply = typeof RevealReply.Type

export const FollowRename = Schema.Struct({
  from: WitString,
  to: WitString,
})
export type FollowRename = typeof FollowRename.Type

export const FollowRenameReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type FollowRenameReply = typeof FollowRenameReply.Type

export const Search = Schema.Struct({
  folders: Schema.Array(WitString),
  text: WitString,
})
export type Search = typeof Search.Type

export const SearchReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SearchReply = typeof SearchReply.Type

export const File = Schema.Struct({})
export type File = typeof File.Type

export const FileReply = Schema.NullOr(OpenedFile)
export type FileReply = typeof FileReply.Type

export const Title = Schema.Struct({})
export type Title = typeof Title.Type

export const TitleReply = WitString
export type TitleReply = typeof TitleReply.Type

export const Path = Schema.Struct({})
export type Path = typeof Path.Type

export const PathReply = Schema.NullOr(WitString)
export type PathReply = typeof PathReply.Type

export const Previewing = Schema.Struct({})
export type Previewing = typeof Previewing.Type

export const PreviewingReply = WitBool
export type PreviewingReply = typeof PreviewingReply.Type

export const Panel = Schema.Struct({})
export type Panel = typeof Panel.Type

export const PanelReply = Schema.Array(Block)
export type PanelReply = typeof PanelReply.Type

export const Explorer = Schema.Struct({
  here: Here,
})
export type Explorer = typeof Explorer.Type

export const ExplorerReply = Schema.Array(Block)
export type ExplorerReply = typeof ExplorerReply.Type

export const FolderName = Schema.Struct({})
export type FolderName = typeof FolderName.Type

export const FolderNameReply = WitString
export type FolderNameReply = typeof FolderNameReply.Type

export const FolderPath = Schema.Struct({})
export type FolderPath = typeof FolderPath.Type

export const FolderPathReply = Schema.NullOr(WitString)
export type FolderPathReply = typeof FolderPathReply.Type

export const FolderExplorer = Schema.Struct({
  here: Here,
})
export type FolderExplorer = typeof FolderExplorer.Type

export const FolderExplorerReply = Schema.Array(Block)
export type FolderExplorerReply = typeof FolderExplorerReply.Type

export const SearchName = Schema.Struct({})
export type SearchName = typeof SearchName.Type

export const SearchNameReply = WitString
export type SearchNameReply = typeof SearchNameReply.Type

export const SearchPanel = Schema.Struct({
  here: Here,
})
export type SearchPanel = typeof SearchPanel.Type

export const SearchPanelReply = Schema.Array(Block)
export type SearchPanelReply = typeof SearchPanelReply.Type

export const facts = {
  "mozaic:file/file-opened": FileOpened,
  "mozaic:file/file-previewed": FilePreviewed,
  "mozaic:file/file-kept": FileKept,
  "mozaic:file/file-closed": FileClosed,
  "mozaic:file/view-changed": ViewChanged,
  "mozaic:file/file-saved": FileSaved,
  "mozaic:file/folder-opened": FolderOpened,
  "mozaic:file/search-started": SearchStarted,
  "mozaic:file/found-line": FoundLine,
  "mozaic:file/found-file": FoundFile,
  "mozaic:file/search-finished": SearchFinished,
} as const

export const live = {
  "mozaic:file/file-changed": FileChanged,
  "mozaic:file/folders-changed": FoldersChanged,
} as const

export const requests = {
  "mozaic:file/open": { payload: Open, reply: OpenReply },
  "mozaic:file/show": { payload: Show, reply: ShowReply },
  "mozaic:file/open-at": { payload: OpenAt, reply: OpenAtReply },
  "mozaic:file/open-file": { payload: OpenFile, reply: OpenFileReply },
  "mozaic:file/open-path": { payload: OpenPath, reply: OpenPathReply },
  "mozaic:file/open-folder": { payload: OpenFolder, reply: OpenFolderReply },
  "mozaic:file/keep": { payload: Keep, reply: KeepReply },
  "mozaic:file/load": { payload: Load, reply: LoadReply },
  "mozaic:file/save": { payload: Save, reply: SaveReply },
  "mozaic:file/put-back": { payload: PutBack, reply: PutBackReply },
  "mozaic:file/set-view": { payload: SetView, reply: SetViewReply },
  "mozaic:file/close-file": { payload: CloseFile, reply: CloseFileReply },
  "mozaic:file/image": { payload: Image, reply: ImageReply },
  "mozaic:file/table": { payload: Table, reply: TableReply },
  "mozaic:file/append": { payload: Append, reply: AppendReply },
  "mozaic:file/append-note": { payload: AppendNote, reply: AppendNoteReply },
  "mozaic:file/notes-path": { payload: NotesPath, reply: NotesPathReply },
  "mozaic:file/list-folder": { payload: ListFolder, reply: ListFolderReply },
  "mozaic:file/find-files": { payload: FindFiles, reply: FindFilesReply },
  "mozaic:file/new-file": { payload: NewFile, reply: NewFileReply },
  "mozaic:file/new-folder": { payload: NewFolder, reply: NewFolderReply },
  "mozaic:file/rename": { payload: Rename, reply: RenameReply },
  "mozaic:file/trash": { payload: Trash, reply: TrashReply },
  "mozaic:file/reveal": { payload: Reveal, reply: RevealReply },
  "mozaic:file/follow-rename": { payload: FollowRename, reply: FollowRenameReply },
  "mozaic:file/search": { payload: Search, reply: SearchReply },
} as const

export const queries = {
  "mozaic:file/file": { args: File, reply: FileReply },
  "mozaic:file/title": { args: Title, reply: TitleReply },
  "mozaic:file/path": { args: Path, reply: PathReply },
  "mozaic:file/previewing": { args: Previewing, reply: PreviewingReply },
  "mozaic:file/panel": { args: Panel, reply: PanelReply },
  "mozaic:file/explorer": { args: Explorer, reply: ExplorerReply },
  "mozaic:file/folder-name": { args: FolderName, reply: FolderNameReply },
  "mozaic:file/folder-path": { args: FolderPath, reply: FolderPathReply },
  "mozaic:file/folder-explorer": { args: FolderExplorer, reply: FolderExplorerReply },
  "mozaic:file/search-name": { args: SearchName, reply: SearchNameReply },
  "mozaic:file/search-panel": { args: SearchPanel, reply: SearchPanelReply },
} as const
