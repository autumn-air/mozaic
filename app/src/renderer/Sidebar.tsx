import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type ReactNode, type RefObject, useEffect, useId, useRef, useState } from "react"
import type { Arrangement, Item } from "../generated/mozaic_ui.ts"
import type { OfferedSection } from "../generated/mozaic_window.ts"
import {
  appKey,
  CLOSES_ON_ESCAPE,
  closedApp,
  type DockingSide,
  dockKey,
  type Opens,
  PALETTE,
  SCRATCHES,
  type Side,
  storedApps,
  WELCOME,
  WELCOME_TITLE,
  WHATS_NEW,
  WHATS_NEW_TITLE,
} from "./apps.ts"
import {
  appWantedAtom,
  badgesAtom,
  chosenAtom,
  dockedPanelsAtom,
  layoutAtom,
  listed,
  type OfferedAction,
  offeredSectionsAtom,
  openedAtom,
  POOL,
  railActionsAtom,
  SCRATCH,
  scratchAtom,
  sectionContentAtom,
  sidebarWidthsAtom,
  statusesAtom,
  undockedAtom,
  workspacesAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useDockedItems } from "./docked.tsx"
import { focusFront } from "./focus.ts"
import { useHeld } from "./held.ts"
import { NamedIcon } from "./icons.tsx"
import { KitBlocks } from "./KitBlocks.tsx"
import { Problem } from "./Problem.tsx"
import { arrangeSections, dockPanels, useLaying } from "./panels.ts"
import { requested, settingsSaved } from "./requests.ts"
import { clampedWidth, draggedWidth, SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_STEP, withWidth } from "./sidebarWidth.ts"
import { useHere } from "./useHere.ts"
import { WelcomeApp } from "./Welcome.tsx"
import { MarkAllSeen, useNewFeatures, WhatsNewApp } from "./WhatsNew.tsx"

type Shown = {
  readonly title: string
  readonly word?: string
  readonly about?: string
  readonly icon: string
  readonly badge?: number
  readonly status?: Item
  readonly home?: Side
  readonly offRail?: boolean
}

export type RailItem =
  | (Shown & {
      readonly kind: "app"
      readonly draw: (connection: Connection) => ReactNode
      readonly actions?: ReactNode
      readonly opens?: Opens
      readonly docked?: string
    })
  | (Shown & {
      readonly kind: "action"
      readonly run: (connection: Connection) => Promise<string | undefined> | undefined
      readonly pressed?: boolean
    })

export function RailIcon({ item, worded = false }: { item: Shown; worded?: boolean }) {
  const status = item.status?.text ? item.status : undefined
  return (
    <>
      <NamedIcon name={item.icon} title={item.title} />
      {worded && !status && <span className="rail-word">{item.word ?? item.title}</span>}
      {status ? (
        <span className={`rail-status ${status.tone ?? "idle"}`}>{status.text}</span>
      ) : (
        item.badge !== undefined && item.badge > 0 && <span className="rail-badge">{item.badge}</span>
      )}
    </>
  )
}

const act = (connection: Connection, { pkg, action, pressed }: OfferedAction) =>
  action.toggles === null
    ? requested({ connection, stream: pkg }, `${pkg}/${action.request ?? ""}`, action.payload ?? "{}")
    : settingsSaved(connection, pkg, [{ key: [action.toggles], value: JSON.stringify(!pressed) }])

export const useCatalog = () => {
  const offered = useAtomValue(offeredSectionsAtom)
  const actions = useAtomValue(railActionsAtom)
  const setScratch = useAtomSet(scratchAtom)
  const badges = useAtomValue(badgesAtom)
  const statuses = useAtomValue(statusesAtom)
  const fresh = useNewFeatures()
  const docked = useDockedItems()
  return new Map<string, RailItem>([
    [
      WHATS_NEW,
      {
        kind: "app",
        title: WHATS_NEW_TITLE,
        icon: "sparkle",
        badge: fresh,
        draw: () => <WhatsNewApp />,
        actions: <MarkAllSeen />,
      },
    ],
    [
      WELCOME,
      {
        kind: "app",
        title: WELCOME_TITLE,
        icon: "explain",
        draw: (connection) => <WelcomeApp connection={connection} />,
        opens: "panel",
        offRail: true,
      },
    ],
    [
      PALETTE,
      {
        kind: "action",
        title: "Command palette (⌘P)",
        word: "Find ⌘P",
        icon: "bolt",
        run: () => void setScratch((now) => (now === null ? { stage: "picking" } : null)),
      },
    ],
    [
      SCRATCHES,
      {
        kind: "action",
        title: "New scratch: a quick shell, note, or question",
        word: "Scratch",
        icon: "scratch",
        run: () => void setScratch((now) => (now === null ? { stage: "picking", from: SCRATCH } : null)),
      },
    ],
    ...actions.map((offer): readonly [string, RailItem] => [
      `${offer.pkg}/${offer.action.id}`,
      {
        kind: "action",
        title: offer.action.title,
        about: offer.pkg,
        icon: offer.action.icon,
        pressed: offer.pressed,
        home: offer.action.rail ?? undefined,
        run: (connection) => act(connection, offer),
      },
    ]),
    ...offered.map((offer): readonly [string, RailItem] => {
      const count = badges.get(appKey(offer)) ?? 0
      return [
        appKey(offer),
        {
          kind: "app",
          title: offer.title,
          about: offer.pkg,
          badge: count,
          status: statuses.get(appKey(offer)) ?? undefined,
          offRail: statuses.get(appKey(offer)) === null,
          icon: offer.icon,
          draw: (connection) => <Offered connection={connection} offer={offer} />,
          opens: offer.opens,
          home: offer.rail ?? undefined,
        },
      ]
    }),
    ...docked,
  ])
}

export const windowPutBacks = new Set<string>()

export const useUndock = (connection: Connection) => {
  const laying = useLaying(connection)
  const docked = useAtomValue(dockedPanelsAtom)
  const stored = useStoredApps()
  const setUndocked = useAtomSet(undockedAtom)
  return async (panel: string) => {
    const leaving = docked.find((each) => each.panel === panel)
    if (!leaving) return
    windowPutBacks.add(panel)
    setUndocked(leaving)
    await dockPanels(
      laying,
      docked.filter((each) => each.panel !== panel),
    )
    await arrangeSections(laying, POOL, closedApp(stored, dockKey(panel)))
  }
}

export const useStoredApps = () => {
  const layout = useHeld(useAtomValue(layoutAtom(POOL)))
  const arrangement: Arrangement | undefined = layout && "value" in layout ? layout.value : undefined
  return storedApps(arrangement?.sections)
}

const useHereArgs = (chosen: string | null) => {
  const workspaces = listed(useHeld(useAtomValue(workspacesAtom)))
  const opened = useHeld(useAtomValue(openedAtom))
  const current = opened && "value" in opened ? opened.value : null
  return useHere(
    workspaces.find((each) => each.workspace === current),
    chosen,
  )
}

function Offered({ connection, offer }: { connection: Connection; offer: OfferedSection }) {
  const app = appKey(offer)
  const chosen = useAtomValue(chosenAtom(app))
  const setChosen = useAtomSet(chosenAtom(app))
  const here = useHereArgs(chosen)
  const watched = useHeld(useAtomValue(sectionContentAtom(offer.strm, offer.query, offer.here ? here : "{}")))
  if (watched === undefined) return <p className="hint">Loading…</p>
  if ("unanswered" in watched) return <Problem text={watched.unanswered} />
  return (
    <KitBlocks
      connection={connection}
      stream={offer.strm}
      pkg={offer.pkg}
      blocks={watched.value}
      onChoose={setChosen}
    />
  )
}

type AppProps = {
  app: string
  docked?: boolean
  title: string
  about: string | undefined
  icon: ReactNode
  actions?: ReactNode
  onClose: () => void
  children: ReactNode
}

function AppView({ app, docked = false, title, about, icon, actions, onClose, children }: AppProps) {
  const heading = useId()
  return (
    <section className={docked ? "app docked" : "app"} data-app={app} data-about={about} aria-labelledby={heading}>
      <header className="app-head">
        <span className="app-icon" aria-hidden="true">
          {icon}
        </span>
        <h2 id={heading} className="app-title">
          {title}
        </h2>
        {actions}
        <button type="button" className="app-action" aria-label={`Close ${title}`} onClick={onClose}>
          ×
        </button>
      </header>
      {children}
    </section>
  )
}

type SidebarProps = { connection: Connection; side: Side; apps: readonly string[] }

export function Sidebar({ connection, side, apps }: SidebarProps) {
  const laying = useLaying(connection)
  const catalog = useCatalog()
  const stored = useStoredApps()
  const wanted = useAtomValue(appWantedAtom)
  const setWanted = useAtomSet(appWantedAtom)
  const holder = useRef<HTMLElement>(null)
  const [problem, setProblem] = useState<string>()
  const shown = apps.join(" ")

  useEffect(() => {
    if (wanted === null || !shown.split(" ").includes(wanted)) return
    const app = [...(holder.current?.querySelectorAll<HTMLElement>("[data-app]") ?? [])].find(
      (each) => each.dataset.app === wanted,
    )
    app?.scrollIntoView({ block: "start", behavior: "smooth" })
    if (app) {
      app.tabIndex = -1
      app.focus({ preventScroll: true })
    }
    setWanted(null)
  }, [wanted, shown, setWanted])

  const undock = useUndock(connection)
  const fail = (error: unknown) => setProblem(error instanceof Error ? error.message : String(error))

  const close = (app: string) => {
    setProblem(undefined)
    arrangeSections(laying, POOL, closedApp(stored, app)).catch((error: unknown) =>
      setProblem(error instanceof Error ? error.message : String(error)),
    )
  }

  return (
    <div className={`sidebar-frame ${side}`}>
      <aside
        ref={holder}
        className={`sidebar ${side}`}
        data-zone={side}
        data-axis="y"
        aria-label={side === "left" ? "Left sidebar" : "Right sidebar"}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || event.defaultPrevented) return
          event.preventDefault()
          const held =
            event.target instanceof Element ? event.target.closest<HTMLElement>("[data-app]")?.dataset.app : null
          if (held && CLOSES_ON_ESCAPE.has(held)) close(held)
          focusFront()
        }}
      >
        {apps.map((app) => {
          const known = catalog.get(app)
          if (known?.kind !== "app") return null
          const docked = known.docked
          return (
            <AppView
              key={app}
              app={app}
              docked={docked !== undefined}
              title={known.title}
              about={known.about}
              icon={<RailIcon item={known} />}
              actions={
                docked === undefined ? (
                  known.actions
                ) : (
                  <button
                    type="button"
                    className="btn sm ghost"
                    aria-label={`Put ${known.title} back on the canvas`}
                    onClick={() => {
                      setProblem(undefined)
                      undock(docked).catch(fail)
                    }}
                  >
                    Put back
                  </button>
                )
              }
              onClose={() => close(app)}
            >
              {known.draw(connection)}
            </AppView>
          )
        })}
        {problem && <Problem text={problem} />}
      </aside>
      {side !== "top" && <SidebarEdge side={side} holder={holder} />}
    </div>
  )
}

type EdgeProps = { side: DockingSide; holder: RefObject<HTMLElement | null> }

function SidebarEdge({ side, holder }: EdgeProps) {
  const widths = useAtomValue(sidebarWidthsAtom)
  const setWidths = useAtomSet(sidebarWidthsAtom)
  const [dragging, setDragging] = useState(false)
  const shown = () => holder.current?.getBoundingClientRect().width ?? SIDEBAR_MIN
  const resize = (width: number | undefined) =>
    setWidths(withWidth(widths, side, width === undefined ? undefined : clampedWidth(width, window.innerWidth)))
  const grow = side === "right" ? "ArrowLeft" : "ArrowRight"
  const shrink = side === "right" ? "ArrowRight" : "ArrowLeft"
  return (
    // biome-ignore lint/a11y/useSemanticElements: a vertical splitter has no native element
    <div
      className="sidebar-edge"
      role="separator"
      aria-orientation="vertical"
      aria-label={`Resize the ${side} sidebar`}
      aria-valuenow={widths[side] ?? Math.round(shown())}
      aria-valuemin={SIDEBAR_MIN}
      aria-valuemax={SIDEBAR_MAX}
      tabIndex={0}
      data-dragging={dragging || undefined}
      title="Drag to resize, double-click to reset"
      onPointerDown={(event) => {
        if (event.button !== 0) return
        event.preventDefault()
        const edge = event.currentTarget
        const start = shown()
        const from = event.clientX
        edge.setPointerCapture(event.pointerId)
        setDragging(true)
        const move = (moved: PointerEvent) => resize(draggedWidth(side, start, from, moved.clientX))
        const end = () => {
          edge.removeEventListener("pointermove", move)
          edge.removeEventListener("pointerup", end)
          edge.removeEventListener("pointercancel", end)
          setDragging(false)
        }
        edge.addEventListener("pointermove", move)
        edge.addEventListener("pointerup", end)
        edge.addEventListener("pointercancel", end)
      }}
      onDoubleClick={() => resize(undefined)}
      onKeyDown={(event) => {
        if (event.key !== grow && event.key !== shrink) return
        event.preventDefault()
        resize(shown() + (event.key === grow ? SIDEBAR_STEP : -SIDEBAR_STEP))
      }}
    />
  )
}
