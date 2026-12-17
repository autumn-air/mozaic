import { useAtomRefresh, useAtomValue } from "@effect/atom-react"
import { Option } from "effect"
import { type ComponentType, useContext, useEffect, useEffectEvent, useRef } from "react"
import { appOfPanel } from "./apps.ts"
import {
  aboutAtom,
  draftAtom,
  type OfferedPanel,
  offeredPanelsAtom,
  panelRunningAtom,
  previewingAtom,
  sectionContentAtom,
  sizeAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { EditorBlock, EditorSwitch } from "./EditorBlock.tsx"
import { FileTreeView } from "./FileTree.tsx"
import { PathIcon } from "./fileIcons.tsx"
import { Guard } from "./Guard.tsx"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { useKeptScroll } from "./keptScroll.ts"
import { APP, FILE } from "./kinds.ts"
import { Badge } from "./kit/Badge.tsx"
import { Button } from "./kit/Button.tsx"
import { MenuItem } from "./kit/Menu.tsx"
import { Skeleton } from "./kit/Skeleton.tsx"
import { tip } from "./kit/tip.ts"
import { Focused, Here, KeepPreview } from "./panel.ts"
import { useTextScale } from "./panelsKept.ts"
import type { About } from "./pool.ts"
import { stoppedTitle } from "./problems.ts"
import { QueryProblem } from "./QueryProblem.tsx"
import { requested } from "./requests.ts"
import { useCatalog } from "./Sidebar.tsx"
import { StreamView } from "./StreamView.tsx"
import { scaledStyle } from "./textSize.ts"
import { useHere } from "./useHere.ts"
import { WebView } from "./WebView.tsx"
import { loadingLabel } from "./waiting.ts"

export type Named = { panel: string; kind: string }

export type BodyProps = Named & { connection: Connection; focused: boolean }

export type ToolsProps = Named & { connection: Connection }

export type PanelType = {
  readonly name: string
  readonly title: (about: About, kind: string) => string
  readonly Name: ComponentType<Named>
  readonly Body: ComponentType<BodyProps>
  readonly Hint?: ComponentType<{ panel: string }>
  readonly Tools?: ComponentType<ToolsProps>
  readonly useClosing: (panel: string, kind: string) => Closing
  readonly end: (connection: Connection, panel: string, offered: OfferedPanel | undefined) => void
}

function GridSize({ panel }: { panel: string }) {
  const size = useAtomValue(sizeAtom(panel))
  return Option.isSome(size) ? (
    <span className="hint">
      {size.value.columns}×{size.value.rows}
    </span>
  ) : null
}

const useBlocks = (panel: string, query: string, args = "{}") =>
  useHeld(useAtomValue(sectionContentAtom(panel, query, args)))

export type Closing = "running" | "unsaved" | null

const useClosing = (panel: string, kind: string): Closing => {
  const running = useAtomValue(panelRunningAtom(kind, panel))
  const unsaved = useAtomValue(draftAtom(panel)) !== undefined
  if (running) return "running"
  return unsaved ? "unsaved" : null
}

export function Edited({ panel }: { panel: string }) {
  const edited = useAtomValue(draftAtom(panel)) !== undefined
  return edited ? (
    <span className="edited" {...tip("Edited, not saved")} role="img" aria-label="Edited, not saved">
      ●
    </span>
  ) : null
}

type Drawn = { connection: Connection; panel: string; pkg: string; query: string; args?: string }

function PanelBlocks({ connection, panel, pkg, query, args, focused }: Drawn & BodyProps) {
  const watched = useBlocks(panel, query, args)
  const retry = useAtomRefresh(sectionContentAtom(panel, query, args))
  const name = useAtomValue(aboutAtom).get(panel)?.name
  const keepScroll = useKeptScroll(panel, "page")
  const scale = useTextScale(panel)
  if (watched === undefined)
    return (
      <div className="app-panel">
        <Skeleton label={loadingLabel(name)} />
      </div>
    )
  if ("unanswered" in watched)
    return (
      <div className="app-panel">
        <QueryProblem name={name} details={watched.unanswered} onRetry={retry} />
      </div>
    )
  const [only] = watched.value
  if (watched.value.length === 1 && only?._tag === "terminal")
    return <StreamView connection={connection} stream={panel} pkg={pkg} view={only} focused={focused} />
  return (
    <Focused value={focused}>
      {watched.value.length === 1 && only?._tag === "editor" ? (
        <EditorBlock connection={connection} stream={panel} pkg={pkg} editor={only} />
      ) : watched.value.length === 1 && only?._tag === "web" ? (
        <WebView connection={connection} stream={panel} pkg={pkg} page={only} />
      ) : watched.value.length === 1 && only?._tag === "fileTree" ? (
        <FileTreeView connection={connection} stream={panel} pkg={pkg} tree={only} />
      ) : (
        <div ref={keepScroll} className="app-panel" style={scaledStyle(scale)}>
          <KitBlocks connection={connection} stream={panel} pkg={pkg} blocks={watched.value} marks="" />
        </div>
      )}
    </Focused>
  )
}

function PanelBlockTools({ connection, panel, pkg, query, args }: Drawn) {
  const watched = useBlocks(panel, query, args)
  const [only] = watched !== undefined && "value" in watched ? watched.value : []
  return only?._tag === "editor" ? (
    <EditorSwitch connection={connection} stream={panel} pkg={pkg} editor={only} />
  ) : null
}

const useApp = (panel: string) => useCatalog().get(appOfPanel(panel) ?? "")

function AppName({ panel }: Named) {
  return <>{useApp(panel)?.title ?? "App"}</>
}

function AppBody({ connection, panel }: BodyProps) {
  const item = useApp(panel)
  const keepScroll = useKeptScroll(panel, "page")
  const scale = useTextScale(panel)
  if (item?.kind !== "app") return <p className="status">No installed extension offers this app.</p>
  return (
    <div ref={keepScroll} className="app-panel" data-about={item.about} style={scaledStyle(scale)}>
      {item.draw(connection)}
    </div>
  )
}

const guarded = (Inner: ComponentType<BodyProps>) =>
  function Guarded(props: BodyProps) {
    const name = useAtomValue(aboutAtom).get(props.panel)?.name
    return (
      <Guard title={stoppedTitle(name)}>
        <Inner {...props} />
      </Guard>
    )
  }

const AppGuarded = guarded(AppBody)

const app: PanelType = {
  name: "App",
  title: ({ name }) => name ?? "App",
  Name: AppName,
  Body: AppGuarded,
  useClosing: () => null,
  end: () => {},
}

function PreviewName({ panel, name }: { panel: string; name: string }) {
  const held = useRef<HTMLSpanElement>(null)
  const keep = useContext(KeepPreview)
  const kept = useEffectEvent(() => keep(panel))
  useEffect(() => {
    const title = held.current
    title?.addEventListener("dblclick", kept)
    return () => title?.removeEventListener("dblclick", kept)
  }, [])
  return (
    <>
      <span ref={held} {...tip("A preview: double-click to keep it")}>
        {name}
      </span>
      <Badge className="preview-badge" text="Preview" color="blue" />
    </>
  )
}

export function KeepButton({ panel }: { panel: string }) {
  const keep = useContext(KeepPreview)
  const previewing = useAtomValue(previewingAtom).has(panel)
  return previewing ? (
    <Button className="preview-keep" emphasis="quiet" size="small" onClick={() => keep(panel)}>
      Keep
    </Button>
  ) : null
}

export function KeepMenuItem({ panel, onChosen }: { panel: string; onChosen: () => void }) {
  const keep = useContext(KeepPreview)
  const previewing = useAtomValue(previewingAtom).has(panel)
  return previewing ? (
    <MenuItem
      label="Keep"
      onClick={() => {
        keep(panel)
        onChosen()
      }}
    />
  ) : null
}

function OfferedName({ panel, kind }: Named) {
  const about = useAtomValue(aboutAtom).get(panel)
  const name = about?.name ?? kind
  const previewing = useAtomValue(previewingAtom).has(panel)
  return (
    <>
      {kind === FILE && about?.key != null && <PathIcon path={about.key} />}
      {previewing ? <PreviewName panel={panel} name={name} /> : name}
    </>
  )
}

const queryOf = ({ pkg, panel }: OfferedPanel) => `${pkg}/${panel.query}`

const useHereArgs = () => useHere(useContext(Here) ?? undefined)

function HereBlocks(props: Drawn & BodyProps) {
  return <PanelBlocks {...props} args={useHereArgs()} />
}

function HereBlockTools(props: Drawn) {
  return <PanelBlockTools {...props} args={useHereArgs()} />
}

function OfferedBody(props: BodyProps) {
  const offered = useAtomValue(offeredPanelsAtom).get(props.kind)
  if (!offered) return <p className="status">No installed extension draws {props.kind} panels.</p>
  const Blocks = offered.panel.followsHere === true ? HereBlocks : PanelBlocks
  return <Blocks {...props} pkg={offered.pkg} query={queryOf(offered)} />
}

function OfferedTools({ connection, panel, kind }: ToolsProps) {
  const offered = useAtomValue(offeredPanelsAtom).get(kind)
  if (!offered) return null
  const Tools = offered.panel.followsHere === true ? HereBlockTools : PanelBlockTools
  return <Tools connection={connection} panel={panel} pkg={offered.pkg} query={queryOf(offered)} />
}

const OfferedGuarded = guarded(OfferedBody)

const offered: PanelType = {
  name: "Panel",
  title: ({ name }, kind) => name ?? kind,
  Name: OfferedName,
  Body: OfferedGuarded,
  Hint: GridSize,
  Tools: OfferedTools,
  useClosing,
  end: (connection, panel, offered) => {
    const close = offered?.panel.close
    if (offered && close) void requested({ connection, stream: panel }, `${offered.pkg}/${close}`, "{}")
  },
}

const known: Readonly<Record<string, PanelType>> = { [APP]: app }

export const panelType = (kind: string) => known[kind] ?? offered

export const kindName = (offered: ReadonlyMap<string, OfferedPanel>, kind: string) =>
  offered.get(kind)?.panel.title ?? panelType(kind).name

export function TypeTag({ kind }: { kind: string }) {
  return <Badge text={kindName(useAtomValue(offeredPanelsAtom), kind)} />
}

const NOWHERE: About = { cwd: null, key: null, name: null }

export const panelTitle = (kind: string, about: About | undefined) => panelType(kind).title(about ?? NOWHERE, kind)
