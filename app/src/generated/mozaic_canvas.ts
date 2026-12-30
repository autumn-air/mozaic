import { Schema } from "effect"
import { OptionalField, S32, U32, WitBool, WitString } from "@mozaic/wit-json"
import { Block, Percent, Pixels, Rails } from "./mozaic_ui.ts"

export { Block, Percent, Pixels, Rails }

export const Placed = Schema.Struct({
  panel: WitString,
  x: S32,
  y: S32,
  w: U32,
  h: U32,
})
export type Placed = typeof Placed.Type

export const Camera = Schema.Struct({
  x: S32,
  y: S32,
  zoom: U32,
})
export type Camera = typeof Camera.Type

export const SizeKind = Schema.Literals(["terminal", "file", "sketch", "webPage", "claude", "apps"])
export type SizeKind = typeof SizeKind.Type

export const Tiling = Schema.Literals(["one", "sideBySide", "grid", "mainStack"])
export type Tiling = typeof Tiling.Type

export const View = Schema.Literals(["canvas", "lst"])
export type View = typeof View.Type

export const Tabs = Schema.Struct({
  open: Schema.Array(WitString),
  active: OptionalField(WitString),
  tiling: Tiling,
})
export type Tabs = typeof Tabs.Type

export const DockSide = Schema.Literals(["left", "right"])
export type DockSide = typeof DockSide.Type

export const DockedPanel = Schema.Struct({
  panel: WitString,
  kind: WitString,
})
export type DockedPanel = typeof DockedPanel.Type

export const Docking = Schema.Struct({
  panels: Schema.Array(DockedPanel),
})
export type Docking = typeof Docking.Type

export const RememberedSize = Schema.Struct({
  kind: WitString,
  key: WitString,
  width: U32,
  height: U32,
})
export type RememberedSize = typeof RememberedSize.Type

export const Remembering = Schema.Struct({
  sizes: Schema.Array(RememberedSize),
})
export type Remembering = typeof Remembering.Type

export const PanelScale = Schema.Struct({
  scope: WitString,
  percent: U32,
})
export type PanelScale = typeof PanelScale.Type

export const TextScaling = Schema.Struct({
  scales: Schema.Array(PanelScale),
})
export type TextScaling = typeof TextScaling.Type

export const Arrangement = Schema.Struct({
  panels: Schema.Array(Placed),
  camera: OptionalField(Camera),
  tabs: Tabs,
  collapsed: Schema.Array(WitString),
  view: View,
  collapsedPanels: Schema.Array(WitString),
  sections: OptionalField(Schema.Array(WitString)),
})
export type Arrangement = typeof Arrangement.Type

export const PanelPlaced = Schema.Struct({
  placed: Placed,
})
export type PanelPlaced = typeof PanelPlaced.Type

export const CameraMoved = Schema.Struct({
  camera: Camera,
})
export type CameraMoved = typeof CameraMoved.Type

export const TabsChanged = Schema.Struct({
  tabs: Tabs,
})
export type TabsChanged = typeof TabsChanged.Type

export const PanelsPlaced = Schema.Struct({
  panels: Schema.Array(Placed),
})
export type PanelsPlaced = typeof PanelsPlaced.Type

export const GroupCollapsed = Schema.Struct({
  group: WitString,
  collapsed: WitBool,
})
export type GroupCollapsed = typeof GroupCollapsed.Type

export const ViewChanged = Schema.Struct({
  view: View,
})
export type ViewChanged = typeof ViewChanged.Type

export const PanelCollapsed = Schema.Struct({
  panel: WitString,
  collapsed: WitBool,
})
export type PanelCollapsed = typeof PanelCollapsed.Type

export const SectionsArranged = Schema.Struct({
  sections: OptionalField(Schema.Array(WitString)),
})
export type SectionsArranged = typeof SectionsArranged.Type

export const PanelsDocked = Schema.Struct({
  panels: Schema.Array(DockedPanel),
})
export type PanelsDocked = typeof PanelsDocked.Type

export const TextScaled = Schema.Struct({
  scaled: PanelScale,
})
export type TextScaled = typeof TextScaled.Type

export const SizeRemembered = Schema.Struct({
  remembered: RememberedSize,
})
export type SizeRemembered = typeof SizeRemembered.Type

export const WorkspaceView = Schema.Literals(["canvas", "listView"])
export type WorkspaceView = typeof WorkspaceView.Type

export const SidebarLayout = Schema.Literals(["tabs", "folding", "stack"])
export type SidebarLayout = typeof SidebarLayout.Type

export const FilterStyle = Schema.Literals(["dropdown", "chips"])
export type FilterStyle = typeof FilterStyle.Type

export const HigherContrast = Schema.Literals(["followMacos", "on", "off"])
export type HigherContrast = typeof HigherContrast.Type

export const CodeColors = Schema.Literals(["quiet", "plain", "full"])
export type CodeColors = typeof CodeColors.Type

export const GraphChanges = Schema.Literals(["tint", "outlines"])
export type GraphChanges = typeof GraphChanges.Type

export const PanelSizing = Schema.Literals(["fixed", "fitToContent"])
export type PanelSizing = typeof PanelSizing.Type

export const PanelKindSize = Schema.Struct({
  opens: PanelSizing,
  width: Pixels,
  height: Pixels,
  text: Percent,
  chosen: OptionalField(WitBool),
})
export type PanelKindSize = typeof PanelKindSize.Type

export const PanelSizes = Schema.Struct({
  terminal: PanelKindSize,
  file: PanelKindSize,
  sketch: PanelKindSize,
  webPage: PanelKindSize,
  claude: PanelKindSize,
  apps: PanelKindSize,
})
export type PanelSizes = typeof PanelSizes.Type

export const BracketColors = Schema.Literals(["quiet", "byDepth"])
export type BracketColors = typeof BracketColors.Type

export const DiffView = Schema.Literals(["unified", "split"])
export type DiffView = typeof DiffView.Type

export const SeveralMatches = Schema.Literals(["menu", "closest", "all"])
export type SeveralMatches = typeof SeveralMatches.Type

export const LinkOpening = Schema.Literals(["openInBrowser", "openInMozaic", "ask"])
export type LinkOpening = typeof LinkOpening.Type

export const OpenFiles = Schema.Struct({
  markdownLinks: WitBool,
  codePaths: WitBool,
  several: SeveralMatches,
})
export type OpenFiles = typeof OpenFiles.Type

export const PanelOpening = Schema.Literals(["replace", "beside", "peek"])
export type PanelOpening = typeof PanelOpening.Type

export const OpeningPanels = Schema.Struct({
  files: PanelOpening,
  definitions: PanelOpening,
  references: PanelOpening,
  sketches: PanelOpening,
  webPages: PanelOpening,
})
export type OpeningPanels = typeof OpeningPanels.Type

export const AskBox = Schema.Literals(["floating", "footer"])
export type AskBox = typeof AskBox.Type

export const Selection = Schema.Struct({
  bar: WitBool,
  askBox: AskBox,
})
export type Selection = typeof Selection.Type

export const Settings = Schema.Struct({
  theme: WitString,
  lightTheme: WitString,
  darkTheme: WitString,
  codeColors: CodeColors,
  graphChanges: GraphChanges,
  bracketColors: BracketColors,
  diffView: DiffView,
  openFiles: OpenFiles,
  linksYouClick: LinkOpening,
  openingPanels: OpeningPanels,
  selection: Selection,
  workspaceView: WorkspaceView,
  sidebarLayout: SidebarLayout,
  filterStyle: FilterStyle,
  tileGap: Pixels,
  mainShare: Percent,
  textSize: Percent,
  higherContrast: HigherContrast,
  panelSizes: PanelSizes,
  panelSizing: PanelSizing,
  panelWidth: Pixels,
  panelHeight: Pixels,
  hiddenApps: Schema.Array(WitString),
  hiddenActions: Schema.Array(WitString),
  leftRail: Schema.Array(WitString),
  topRail: Schema.Array(WitString),
  rightRail: Schema.Array(WitString),
  dialogApps: Schema.Array(WitString),
  panelApps: Schema.Array(WitString),
  sidebarApps: Schema.Array(WitString),
  popoverApps: Schema.Array(WitString),
})
export type Settings = typeof Settings.Type

export const PlacePanel = Schema.Struct({
  panel: WitString,
  x: S32,
  y: S32,
  w: U32,
  h: U32,
})
export type PlacePanel = typeof PlacePanel.Type

export const PlacePanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type PlacePanelReply = typeof PlacePanelReply.Type

export const MoveCamera = Schema.Struct({
  x: S32,
  y: S32,
  zoom: U32,
})
export type MoveCamera = typeof MoveCamera.Type

export const MoveCameraReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type MoveCameraReply = typeof MoveCameraReply.Type

export const SetTabs = Schema.Struct({
  open: Schema.Array(WitString),
  active: OptionalField(WitString),
  tiling: Tiling,
})
export type SetTabs = typeof SetTabs.Type

export const SetTabsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SetTabsReply = typeof SetTabsReply.Type

export const PlacePanels = Schema.Struct({
  panels: Schema.Array(Placed),
})
export type PlacePanels = typeof PlacePanels.Type

export const PlacePanelsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type PlacePanelsReply = typeof PlacePanelsReply.Type

export const CollapseGroup = Schema.Struct({
  group: WitString,
  collapsed: WitBool,
})
export type CollapseGroup = typeof CollapseGroup.Type

export const CollapseGroupReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CollapseGroupReply = typeof CollapseGroupReply.Type

export const ShowAs = Schema.Struct({
  view: View,
})
export type ShowAs = typeof ShowAs.Type

export const ShowAsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ShowAsReply = typeof ShowAsReply.Type

export const CollapsePanel = Schema.Struct({
  panel: WitString,
  collapsed: WitBool,
})
export type CollapsePanel = typeof CollapsePanel.Type

export const CollapsePanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type CollapsePanelReply = typeof CollapsePanelReply.Type

export const ArrangeSections = Schema.Struct({
  sections: OptionalField(Schema.Array(WitString)),
})
export type ArrangeSections = typeof ArrangeSections.Type

export const ArrangeSectionsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ArrangeSectionsReply = typeof ArrangeSectionsReply.Type

export const DockPanels = Schema.Struct({
  panels: Schema.Array(DockedPanel),
})
export type DockPanels = typeof DockPanels.Type

export const DockPanelsReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type DockPanelsReply = typeof DockPanelsReply.Type

export const DockPanel = Schema.Struct({
  panel: WitString,
  kind: WitString,
  side: DockSide,
})
export type DockPanel = typeof DockPanel.Type

export const DockPanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type DockPanelReply = typeof DockPanelReply.Type

export const UndockPanel = Schema.Struct({
  panel: WitString,
})
export type UndockPanel = typeof UndockPanel.Type

export const UndockPanelReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type UndockPanelReply = typeof UndockPanelReply.Type

export const SizeEditor = Schema.Struct({})
export type SizeEditor = typeof SizeEditor.Type

export const SizeEditorReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Block) }), Schema.TaggedStruct("err", { value: WitString })])
export type SizeEditorReply = typeof SizeEditorReply.Type

export const SetKindSize = Schema.Struct({
  kind: SizeKind,
  opens: PanelSizing,
  width: U32,
  height: U32,
})
export type SetKindSize = typeof SetKindSize.Type

export const SetKindSizeReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SetKindSizeReply = typeof SetKindSizeReply.Type

export const SetKindLook = Schema.Struct({
  kind: SizeKind,
  opens: PanelSizing,
  width: U32,
  height: U32,
  text: U32,
  follow: OptionalField(WitBool),
})
export type SetKindLook = typeof SetKindLook.Type

export const SetKindLookReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type SetKindLookReply = typeof SetKindLookReply.Type

export const ScaleText = Schema.Struct({
  scope: WitString,
  percent: U32,
})
export type ScaleText = typeof ScaleText.Type

export const ScaleTextReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ScaleTextReply = typeof ScaleTextReply.Type

export const UseTextForKind = Schema.Struct({
  kind: SizeKind,
  percent: U32,
})
export type UseTextForKind = typeof UseTextForKind.Type

export const UseTextForKindReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type UseTextForKindReply = typeof UseTextForKindReply.Type

export const RememberSize = Schema.Struct({
  kind: WitString,
  key: WitString,
  width: U32,
  height: U32,
})
export type RememberSize = typeof RememberSize.Type

export const RememberSizeReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type RememberSizeReply = typeof RememberSizeReply.Type

export const UseSizeForNew = Schema.Struct({
  kind: SizeKind,
  width: U32,
  height: U32,
})
export type UseSizeForNew = typeof UseSizeForNew.Type

export const UseSizeForNewReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type UseSizeForNewReply = typeof UseSizeForNewReply.Type

export const ArrangeLeftRail = Schema.Struct({
  order: Schema.Array(WitString),
})
export type ArrangeLeftRail = typeof ArrangeLeftRail.Type

export const ArrangeLeftRailReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ArrangeLeftRailReply = typeof ArrangeLeftRailReply.Type

export const ArrangeTopRail = Schema.Struct({
  order: Schema.Array(WitString),
})
export type ArrangeTopRail = typeof ArrangeTopRail.Type

export const ArrangeTopRailReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ArrangeTopRailReply = typeof ArrangeTopRailReply.Type

export const ArrangeRightRail = Schema.Struct({
  order: Schema.Array(WitString),
})
export type ArrangeRightRail = typeof ArrangeRightRail.Type

export const ArrangeRightRailReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Null }), Schema.TaggedStruct("err", { value: WitString })])
export type ArrangeRightRailReply = typeof ArrangeRightRailReply.Type

export const RailEditor = Schema.Struct({
  rails: Rails,
})
export type RailEditor = typeof RailEditor.Type

export const RailEditorReply = Schema.Union([Schema.TaggedStruct("ok", { value: Schema.Array(Block) }), Schema.TaggedStruct("err", { value: WitString })])
export type RailEditorReply = typeof RailEditorReply.Type

export const Layout = Schema.Struct({})
export type Layout = typeof Layout.Type

export const LayoutReply = Arrangement
export type LayoutReply = typeof LayoutReply.Type

export const Docked = Schema.Struct({})
export type Docked = typeof Docked.Type

export const DockedReply = Docking
export type DockedReply = typeof DockedReply.Type

export const RememberedSizes = Schema.Struct({})
export type RememberedSizes = typeof RememberedSizes.Type

export const RememberedSizesReply = Remembering
export type RememberedSizesReply = typeof RememberedSizesReply.Type

export const TextScales = Schema.Struct({})
export type TextScales = typeof TextScales.Type

export const TextScalesReply = TextScaling
export type TextScalesReply = typeof TextScalesReply.Type

export const facts = {
  "mozaic:canvas/panel-placed": PanelPlaced,
  "mozaic:canvas/camera-moved": CameraMoved,
  "mozaic:canvas/tabs-changed": TabsChanged,
  "mozaic:canvas/panels-placed": PanelsPlaced,
  "mozaic:canvas/group-collapsed": GroupCollapsed,
  "mozaic:canvas/view-changed": ViewChanged,
  "mozaic:canvas/panel-collapsed": PanelCollapsed,
  "mozaic:canvas/sections-arranged": SectionsArranged,
  "mozaic:canvas/panels-docked": PanelsDocked,
  "mozaic:canvas/text-scaled": TextScaled,
  "mozaic:canvas/size-remembered": SizeRemembered,
} as const

export const requests = {
  "mozaic:canvas/place-panel": { payload: PlacePanel, reply: PlacePanelReply },
  "mozaic:canvas/move-camera": { payload: MoveCamera, reply: MoveCameraReply },
  "mozaic:canvas/set-tabs": { payload: SetTabs, reply: SetTabsReply },
  "mozaic:canvas/place-panels": { payload: PlacePanels, reply: PlacePanelsReply },
  "mozaic:canvas/collapse-group": { payload: CollapseGroup, reply: CollapseGroupReply },
  "mozaic:canvas/show-as": { payload: ShowAs, reply: ShowAsReply },
  "mozaic:canvas/collapse-panel": { payload: CollapsePanel, reply: CollapsePanelReply },
  "mozaic:canvas/arrange-sections": { payload: ArrangeSections, reply: ArrangeSectionsReply },
  "mozaic:canvas/dock-panels": { payload: DockPanels, reply: DockPanelsReply },
  "mozaic:canvas/dock-panel": { payload: DockPanel, reply: DockPanelReply },
  "mozaic:canvas/undock-panel": { payload: UndockPanel, reply: UndockPanelReply },
  "mozaic:canvas/size-editor": { payload: SizeEditor, reply: SizeEditorReply },
  "mozaic:canvas/set-kind-size": { payload: SetKindSize, reply: SetKindSizeReply },
  "mozaic:canvas/set-kind-look": { payload: SetKindLook, reply: SetKindLookReply },
  "mozaic:canvas/scale-text": { payload: ScaleText, reply: ScaleTextReply },
  "mozaic:canvas/use-text-for-kind": { payload: UseTextForKind, reply: UseTextForKindReply },
  "mozaic:canvas/remember-size": { payload: RememberSize, reply: RememberSizeReply },
  "mozaic:canvas/use-size-for-new": { payload: UseSizeForNew, reply: UseSizeForNewReply },
  "mozaic:canvas/arrange-left-rail": { payload: ArrangeLeftRail, reply: ArrangeLeftRailReply },
  "mozaic:canvas/arrange-top-rail": { payload: ArrangeTopRail, reply: ArrangeTopRailReply },
  "mozaic:canvas/arrange-right-rail": { payload: ArrangeRightRail, reply: ArrangeRightRailReply },
  "mozaic:canvas/rail-editor": { payload: RailEditor, reply: RailEditorReply },
} as const

export const queries = {
  "mozaic:canvas/layout": { args: Layout, reply: LayoutReply },
  "mozaic:canvas/docked": { args: Docked, reply: DockedReply },
  "mozaic:canvas/remembered-sizes": { args: RememberedSizes, reply: RememberedSizesReply },
  "mozaic:canvas/text-scales": { args: TextScales, reply: TextScalesReply },
} as const
