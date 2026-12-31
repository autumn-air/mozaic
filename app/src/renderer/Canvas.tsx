import { RegistryContext, useAtomSet, useAtomValue } from "@effect/atom-react"
import {
  type MouseEvent,
  type PointerEvent,
  useContext,
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react"
import { createPortal } from "react-dom"
import type { Group, Workspace } from "../generated/mozaic_workspace.ts"
import { confirmed, savesFirst } from "./alerts.ts"
import { dockKey, type Release, releasedOver } from "./apps.ts"
import {
  aboutAtom,
  appsPanelSizeAtom,
  dockHoverAtom,
  dockingAtom,
  draftAtom,
  focusedPanelAtom,
  givenNameAtom,
  givenNamesAtom,
  groupColorsAtom,
  keysAtom,
  kindTextsAtom,
  layoutAtom,
  offeredPanelsAtom,
  panelTintAtom,
  placedItemsAtom,
  swatchesAtom,
  textScalesAtom,
  workspaceColorsAtom,
} from "./atoms.ts"
import { BarePanel } from "./BarePanel.tsx"
import { BranchChip } from "./BranchChip.tsx"
import { RightClickBox, Submenu } from "./ChoiceMenu.tsx"
import {
  arranged,
  between,
  broughtInWith,
  type Camera,
  cycled,
  fitAll,
  folded,
  frameOf,
  grabbed,
  gridOf,
  grouped,
  isDirection,
  mostTouched,
  moved,
  nudged,
  OTHER_EDGES,
  type Point,
  panned,
  pulled,
  type Rect,
  readingOrder,
  resized,
  restored,
  STARTING_CAMERA,
  sameRect,
  shown,
  snapped,
  stored,
  stretched,
  TITLE_H,
  toFront,
  touched,
  toWorld,
  transformOf,
  wheelPan,
  wheelZoom,
  whole,
  zoomAround,
} from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { onCanvas } from "./diagram.ts"
import { type DiagramElement, elementAt } from "./diagramElement.ts"
import { canvasShape, NEW_SHAPE, type NewShapeAt, panelShape, shapeRectsIn } from "./diagramNew.ts"
import { addedShape } from "./diagramShapeAdd.ts"
import { drag, type Pressed, still } from "./dragging.ts"
import { GroupFrame, GroupMenu } from "./GroupFrame.tsx"
import { useHeld } from "./held.ts"
import { SUGGESTIONS } from "./hosts.ts"
import { FitIcon, MinusIcon, PlusIcon } from "./icons.tsx"
import { PlacedBlocks } from "./KitBlocks.tsx"
import { DIAGRAM } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { MenuItem, MenuSeparator } from "./kit/Menu.tsx"
import { tip } from "./kit/tip.ts"
import { panelArranged, panelSnapped, useCloses, useMenuCommands } from "./menu.ts"
import { moveGroupToNewWorkspace } from "./moveGroup.ts"
import { NameField } from "./NameField.tsx"
import type { NewPanelFlow } from "./newPanel.tsx"
import { PanelDot } from "./PanelDot.tsx"
import { PanelMenu } from "./PanelMenu.tsx"
import { Problem } from "./Problem.tsx"
import { Zoom } from "./panel.ts"
import { sizeKindOf, textScope } from "./panelSizing.ts"
import {
  closePanel,
  closeToReopen,
  collapseGroup,
  collapsePanel,
  colorGroup,
  contentSize,
  joinGroup,
  keepSizeForNew,
  leaveGroup,
  makeGroup,
  moveCamera,
  place,
  placeAll,
  rememberSize,
  renameGroup,
  renamePanel,
  setTextForKind,
  unlinkGroup,
  useLaying,
} from "./panels.ts"
import { Edited, KeepButton, panelTitle, panelType } from "./panelTypes.tsx"
import { itemsIn } from "./places.ts"
import { elsewhere } from "./pool.ts"
import { comesBack } from "./reopening.ts"
import { savedPanel } from "./saving.ts"
import { type QuickSize, quickRect } from "./sizeMenu.ts"
import { type Guide, snapRect, unsnapped } from "./snapping.ts"
import { overAt } from "./sortable.ts"
import { swatchOf, tinted } from "./swatches.ts"
import { TextSizeChip } from "./TextSizeChip.tsx"
import { ThreadChip } from "./Threads.tsx"
import { useHere } from "./useHere.ts"

const SETTLE_MS = 300
const ZOOM_BY = 1.25
const MIDDLE = 1
const PANEL_MENU_W = 180

type Menu =
  | { readonly kind: "canvas"; readonly at: Point; readonly world: Point }
  | { readonly kind: "group"; readonly at: Point; readonly group: Group }
  | {
      readonly kind: "panel"
      readonly at: Point
      readonly panel: string
      readonly group: Group | undefined
      readonly element?: DiagramElement | undefined
    }
const boxedIn = (boxes: ReadonlyMap<string, Rect>, panel: string, box: Rect) => {
  const was = boxes.get(panel)
  return was && sameRect(was, box) ? boxes : new Map(boxes).set(panel, box)
}

const dockingAt = (at: Point, panel: string) => releasedOver(overAt(at.x, at.y, dockKey(panel))).docks

const HANDLES = "header, .tp-shield, .tp-resize"

const onBackground = (event: { target: EventTarget; currentTarget: EventTarget }) =>
  event.target === event.currentTarget || (event.target instanceof Element && event.target.classList.contains("world"))

type CameraStore = {
  readonly get: () => Camera | undefined
  readonly set: (camera: Camera) => void
  readonly subscribe: (listener: () => void) => () => void
}

const cameraStore = (): CameraStore => {
  let current: Camera | undefined
  const listeners = new Set<() => void>()
  return {
    get: () => current,
    set: (camera) => {
      current = camera
      for (const listener of listeners) listener()
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }
}

export type Focusing = {
  readonly panel: string
  readonly fit?: readonly string[]
  readonly alongside?: readonly string[]
}

type Props = {
  connection: Connection
  workspace: Workspace
  workspaces: readonly Workspace[]
  tools: HTMLElement | null
  focusing: Focusing | undefined
  newPanel: NewPanelFlow
  onOpenTab: (panel: string) => void
}

export function Canvas({ connection, workspace, workspaces, tools, focusing, newPanel, onOpenTab }: Props) {
  const registry = useContext(RegistryContext)
  const laying = useLaying(connection)
  const swatches = useAtomValue(swatchesAtom)
  const ownColor = useAtomValue(workspaceColorsAtom).get(workspace.workspace) ?? ""
  const groupColors = useAtomValue(groupColorsAtom(workspace.workspace))
  const id = workspace.workspace
  const layout = useHeld(useAtomValue(layoutAtom(id)))
  const arrangement = layout && "value" in layout ? layout.value : undefined
  const [store] = useState(cameraStore)
  const [settled, setSettled] = useState<Camera>()
  const [overrides, setOverrides] = useState<ReadonlyMap<string, Rect>>(new Map())
  const [guides, setGuides] = useState<readonly Guide[]>([])
  const [focused, setFocused] = useState<string>()
  const [raised, setRaised] = useState<readonly string[]>([])
  const [menu, setMenu] = useState<Menu>()
  const [box, setBox] = useState<Rect>()
  const [renaming, setRenaming] = useState<string>()
  const [renamingPanel, setRenamingPanel] = useState<string>()
  const [typing, setTyping] = useState<{ readonly panel: string; readonly node: string }>()
  const givenNames = useAtomValue(givenNamesAtom)
  const [problem, setProblem] = useState<string>()
  const placedItems = useAtomValue(placedItemsAtom)
  const surface = useRef<HTMLDivElement>(null)
  const world = useRef<HTMLDivElement>(null)
  const frame = useRef(0)
  const settle = useRef<ReturnType<typeof setTimeout>>(undefined)
  const released = useRef(false)
  const only = workspace.panels.length === 1 ? workspace.panels[0]?.panel : undefined
  const kinds = new Map(workspace.panels.map((panel) => [panel.panel, panel.kind]))
  const offeredPanels = useAtomValue(offeredPanelsAtom)
  const bareOf = (panel: string) => {
    const offered = offeredPanels.get(kinds.get(panel) ?? "")
    return offered?.panel.bare === true ? offered : undefined
  }
  const [boxes, setBoxes] = useState<ReadonlyMap<string, Rect>>(new Map())

  const placed = arranged(
    workspace.panels.map((panel) => panel.panel),
    arrangement?.panels ?? [],
  )
  const rects = new Map([...placed].map(([panel, rect]) => [panel, overrides.get(panel) ?? rect]))
  const drawn = new Map(
    [...rects].map(([panel, rect]) => {
      const box = bareOf(panel) && boxes.get(panel)
      return [panel, box ? onCanvas(rect, box) : rect] as const
    }),
  )
  const collapsed = new Set(arrangement?.collapsed ?? [])
  const shut = new Set(arrangement?.collapsedPanels ?? [])
  const { frames, visible } = grouped(workspace.groups, collapsed, folded(drawn, shut))
  const here = useHere(workspace)
  const zoom = settled?.zoom ?? 1

  useLayoutEffect(() => {
    const paint = () => {
      const camera = store.get()
      if (!camera) return
      if (world.current) world.current.style.transform = transformOf(camera)
      if (surface.current) surface.current.style.backgroundPosition = gridOf(camera)
    }
    paint()
    const stop = store.subscribe(() => {
      cancelAnimationFrame(frame.current)
      frame.current = requestAnimationFrame(paint)
    })
    return () => {
      stop()
      cancelAnimationFrame(frame.current)
    }
  }, [store])

  useLayoutEffect(() => {
    if (layout === undefined || store.get() !== undefined) return
    const start = restored(arrangement?.camera ?? null)
    store.set(start)
    setSettled(start)
  }, [layout, arrangement, store])

  useEffect(() => {
    if (!arrangement) return
    setOverrides((current) => {
      const done = (panel: string, rect: Rect) =>
        arrangement.panels.some((now) => now.panel === panel && sameRect(now, whole(rect)))
      const kept = new Map([...current].filter(([panel, rect]) => !done(panel, rect)))
      return kept.size === current.size ? current : kept
    })
  }, [arrangement])

  useEffect(() => () => clearTimeout(settle.current), [])
  useEffect(() => {
    const clear = () => setGuides((shown) => (shown.length === 0 ? shown : []))
    addEventListener("pointerup", clear)
    addEventListener("pointercancel", clear)
    return () => {
      removeEventListener("pointerup", clear)
      removeEventListener("pointercancel", clear)
    }
  }, [])

  useEffect(() => {
    if (only !== undefined && !released.current) setFocused(only)
  }, [only])

  const setFocusedPanel = useAtomSet(focusedPanelAtom)
  const announce = useEffectEvent((panel: string) => setFocusedPanel(panel))
  useEffect(() => {
    if (focused === undefined) return
    setRaised((order) => toFront(order, [focused]))
    announce(focused)
  }, [focused])

  const failed = (error: unknown) => setProblem(error instanceof Error ? error.message : String(error))

  const current = () => store.get() ?? STARTING_CAMERA

  const look = (next: Camera) => {
    store.set(next)
    clearTimeout(settle.current)
    settle.current = setTimeout(() => {
      setSettled(next)
      moveCamera(laying, id, stored(next)).catch(failed)
    }, SETTLE_MS)
  }

  const pointOf = (x: number, y: number): Point => {
    const box = surface.current?.getBoundingClientRect()
    return { x: x - (box?.left ?? 0), y: y - (box?.top ?? 0) }
  }

  const onScreen = (at: Point): Point => {
    const box = surface.current?.getBoundingClientRect()
    return { x: at.x + (box?.left ?? 0), y: at.y + (box?.top ?? 0) }
  }

  const viewport = () => {
    const box = surface.current?.getBoundingClientRect()
    return { w: box?.width ?? 0, h: box?.height ?? 0 }
  }

  const toolsClearance = () => {
    const bar = surface.current?.parentElement?.querySelector(".view-tools:not(.zoom-corner)")
    const top = surface.current?.getBoundingClientRect().top ?? 0
    return bar ? Math.max(0, bar.getBoundingClientRect().bottom - top) : 0
  }

  const show = (panel: string, alongside: readonly string[] = []) => {
    setFocused(panel)
    const folded = workspace.groups.find((group) => collapsed.has(group.group) && group.panels.includes(panel))
    if (folded) collapseGroup(laying, id, folded.group, false).catch(failed)
    const rect = drawn.get(panel)
    const from = current()
    const companions = alongside.flatMap((each) => rects.get(each) ?? [])
    const to = rect && broughtInWith(from, rect, companions, viewport(), toolsClearance())
    if (to && to !== from) look(to)
  }

  const framing = (panels: readonly string[]) => {
    const frame = frameOf(panels.flatMap((panel) => drawn.get(panel) ?? []))
    if (frame) look(fitAll([frame], viewport(), toolsClearance()))
  }

  const reveal = useEffectEvent((wanted: NonNullable<Props["focusing"]>) => {
    show(wanted.panel, wanted.alongside)
    if (wanted.fit) framing(wanted.fit)
  })
  const [revealing, setRevealing] = useState<Props["focusing"]>()
  const revealable =
    revealing !== undefined &&
    settled !== undefined &&
    [revealing.panel, ...(revealing.fit ?? []), ...(revealing.alongside ?? [])].every((panel) => rects.has(panel))

  useEffect(() => {
    if (focusing !== undefined) setRevealing(focusing)
  }, [focusing])

  useEffect(() => {
    if (!revealable || revealing === undefined) return
    setRevealing(undefined)
    reveal(revealing)
  }, [revealable, revealing])

  const placeKept = async (panel: string, next: Rect) => {
    const was = rects.get(panel)
    await place(laying, id, panel, next)
    const key = keys.get(panel)
    if (key !== undefined && was !== undefined && (was.w !== next.w || was.h !== next.h)) {
      await rememberSize(connection, kinds.get(panel) ?? "", key, next)
    }
  }

  const arrange = (panel: string, next: Rect) => {
    setOverrides((now) => new Map(now).set(panel, next))
    placeKept(panel, next).catch(failed)
    const from = current()
    const to = shown(from, next, viewport())
    if (to !== from) look(to)
  }

  useMenuCommands((command) => {
    if (command === "next-panel" || command === "previous-panel") {
      const next = cycled(readingOrder(visible), focused, command === "next-panel" ? 1 : -1)
      if (next !== undefined) show(next)
      return
    }
    const snapping = panelSnapped(command)
    if (snapping !== null && focused !== undefined)
      return arrange(focused, snapped(current(), viewport(), snapping, toolsClearance()))
    const arranging = panelArranged(command)
    const rect = focused === undefined ? undefined : rects.get(focused)
    if (!arranging || focused === undefined || !rect) return
    arrange(focused, (arranging.resize ? stretched : nudged)(rect, arranging.direction))
  })

  const pan = (pressed: Pressed) => {
    const view = surface.current
    if (!view) return
    const from = current()
    view.classList.add("panning")
    drag(
      view,
      pressed,
      (by) => store.set(panned(from, by)),
      (by) => {
        view.classList.remove("panning")
        if (!still(by)) look(panned(from, by))
      },
      () => {
        view.classList.remove("panning")
        look(current())
      },
    )
  }

  const onWheel = useEffectEvent((event: WheelEvent) => {
    const zooming = event.ctrlKey || event.metaKey
    const over = event.target instanceof Element ? event.target.closest<HTMLElement>(".tp") : null
    if (!zooming && over?.dataset.panel !== undefined && over.dataset.panel === focused) return
    event.preventDefault()
    look(zooming ? wheelZoom(current(), event, pointOf(event.clientX, event.clientY)) : wheelPan(current(), event))
  })

  const onMiddle = useEffectEvent((event: globalThis.PointerEvent) => {
    if (event.button !== MIDDLE) return
    event.preventDefault()
    event.stopPropagation()
    setMenu(undefined)
    pan(event)
  })

  useEffect(() => {
    const view = surface.current
    if (!view) return
    const noAutoscroll = (event: globalThis.MouseEvent) => {
      if (event.button !== MIDDLE) return
      event.preventDefault()
      event.stopPropagation()
    }
    const pin = (event: Event) => {
      const held = event.target
      if (!(held instanceof HTMLElement) || !(held === view || held.matches(".world, .tp, .tp-body"))) return
      held.scrollTop = 0
      held.scrollLeft = 0
    }
    view.addEventListener("scroll", pin, true)
    view.addEventListener("wheel", onWheel, { passive: false })
    view.addEventListener("pointerdown", onMiddle, true)
    view.addEventListener("mousedown", noAutoscroll, true)
    view.addEventListener("auxclick", noAutoscroll, true)
    return () => {
      view.removeEventListener("scroll", pin, true)
      view.removeEventListener("wheel", onWheel)
      view.removeEventListener("pointerdown", onMiddle, true)
      view.removeEventListener("mousedown", noAutoscroll, true)
      view.removeEventListener("auxclick", noAutoscroll, true)
    }
  }, [])

  const renamedPanel = (panel: string, name: string | undefined) => {
    setRenamingPanel(undefined)
    if (name !== undefined) renamePanel(connection, panel, name).catch(failed)
  }

  const removed = (panel: string) => {
    if (panel === focused) setFocused(undefined)
    const kind = kinds.get(panel) ?? ""
    const end = elsewhere(workspaces, id, panel)
      ? undefined
      : () => panelType(kind).end(connection, panel, offeredPanels.get(kind))
    closeShown(panel, end)
  }

  const closeShown = (panel: string, end: (() => void) | undefined) => {
    const kind = kinds.get(panel) ?? ""
    const at = rects.get(panel)
    if (at === undefined || comesBack(offeredPanels.get(kind)?.panel) === null)
      return void closePanel(connection, id, panel, end).catch(failed)
    const about = registry.get(aboutAtom).get(panel)
    const closed = {
      workspace: id,
      panel,
      kind,
      key: about?.key ?? null,
      folder: about?.cwd ?? null,
      name: registry.get(givenNameAtom(panel)),
      group: workspace.groups.find((group) => group.panels.includes(panel)) ?? null,
      ...whole(at),
    }
    closeToReopen(connection, closed, end).catch(failed)
  }

  const gather = (area: Rect) => {
    const hit = touched(area, visible)
    if (hit.length === 0) return
    const into = mostTouched(area, frames)
    if (into) joinGroup(connection, id, into, hit).catch(failed)
    else makeGroup(connection, id, hit).then(setRenaming, failed)
  }

  const select = (pressed: Pressed) => {
    const view = surface.current
    if (!view) return
    const from = pointOf(pressed.clientX, pressed.clientY)
    const to = (by: Point) => ({ x: from.x + by.x, y: from.y + by.y })
    view.classList.add("selecting")
    drag(
      view,
      pressed,
      (by) => setBox(between(from, to(by))),
      (by) => {
        view.classList.remove("selecting")
        setBox(undefined)
        const camera = current()
        if (!still(by)) gather(between(toWorld(camera, from), toWorld(camera, to(by))))
      },
      () => {
        view.classList.remove("selecting")
        setBox(undefined)
      },
    )
  }

  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    if (event.button !== 0 || !onBackground(event)) return
    setMenu(undefined)
    setFocused(undefined)
    released.current = true
    if (event.metaKey) select(event)
    else pan(event)
  }

  const moveGroup = (group: Group, event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0 || !grabbed(event.target, event.currentTarget)) return
    setMenu(undefined)
    setRaised((order) => toFront(order, group.panels))
    const members = new Map(
      group.panels.flatMap((panel) => {
        const rect = rects.get(panel)
        return rect ? [[panel, rect] as const] : []
      }),
    )
    const shifted = (by: Point) =>
      new Map([...members].map(([panel, rect]) => [panel, moved(rect, by, current().zoom)]))
    let latest: Point = { x: 0, y: 0 }
    drag(
      event.currentTarget,
      event,
      (by) => {
        latest = by
        setOverrides((current) => new Map([...current, ...shifted(by)]))
      },
      (by) => {
        if (!still(by)) placeAll(laying, id, shifted(by)).catch(failed)
      },
      () => {
        if (!still(latest)) placeAll(laying, id, shifted(latest)).catch(failed)
      },
    )
  }

  const toggle = (group: Group) => {
    const folding = !collapsed.has(group.group)
    if (folding && focused !== undefined && group.panels.includes(focused)) setFocused(undefined)
    if (!folding) setRaised((order) => toFront(order, group.panels))
    collapseGroup(laying, id, group.group, folding).catch(failed)
  }

  const renamed = (group: Group, name: string | null) => {
    setRenaming(undefined)
    if (name !== null && name.trim() !== "" && name.trim() !== group.name) {
      renameGroup(connection, id, group.group, name).catch(failed)
    }
  }

  const onContextMenu = (event: MouseEvent<HTMLDivElement>) => {
    const at = pointOf(event.clientX, event.clientY)
    const target = event.target instanceof Element ? event.target : null
    const framed = target?.closest<HTMLElement>(".gframe")?.dataset.group
    const group = workspace.groups.find((each) => each.group === framed)
    const titled = target?.closest(".tp > header, .diagram-name, .diagram .graph-node, .diagram [data-from]")
      ? target.closest<HTMLElement>(".tp, .diagram")?.dataset.panel
      : undefined
    const holder = titled === undefined ? undefined : workspace.groups.find((each) => each.panels.includes(titled))
    if (group) setMenu({ kind: "group", at, group })
    else if (titled)
      setMenu({ kind: "panel", at, panel: titled, group: holder, element: elementAt(target) ?? undefined })
    else if (onBackground(event)) setMenu({ kind: "canvas", at, world: toWorld(current(), at) })
    else return
    event.preventDefault()
  }

  const setDocking = useAtomSet(dockingAtom)
  const chose = (action: () => void) => () => {
    setMenu(undefined)
    action()
  }

  const keys = useAtomValue(keysAtom)
  const textScales = useAtomValue(textScalesAtom)
  const kindTexts = useAtomValue(kindTextsAtom)

  const movedToNew = (group: Group) =>
    moveGroupToNewWorkspace(laying, {
      from: id,
      name: group.name,
      color: groupColors.get(group.group) ?? "",
      panels: group.panels.map((panel) => ({ panel, kind: kinds.get(panel) ?? "" })),
      rects,
      camera: stored(
        fitAll(
          group.panels.flatMap((panel) => drawn.get(panel) ?? []),
          viewport(),
          toolsClearance(),
        ),
      ),
    }).catch(failed)

  const resizeTo = async (panel: string, quick: QuickSize) => {
    const rect = rects.get(panel)
    if (rect === undefined) return
    const kind = kinds.get(panel) ?? ""
    const { w, h } = viewport()
    const content =
      quick === "fit"
        ? await contentSize(connection, kind, panel, JSON.stringify({ path: keys.get(panel) ?? "" }))
        : undefined
    await placeKept(panel, quickRect(rect, quick, { w: w / current().zoom, h: h / current().zoom }, content))
  }

  const keepSizeOf = async (panel: string) => {
    const rect = rects.get(panel)
    if (rect !== undefined) await keepSizeForNew(connection, id, kinds.get(panel) ?? "", rect)
  }

  const panelSize = useAtomValue(appsPanelSizeAtom)
  const placeAt = (world: Point) => ({ ...world, ...panelSize })

  const newShape = (target: NewShapeAt) =>
    addedShape(
      {
        connection,
        laying,
        workspace: id,
        offered: offeredPanels.get(DIAGRAM),
        originOf: (panel) => rects.get(panel),
        shapesIn: (panel) =>
          shapeRectsIn(
            surface.current?.querySelector(`.diagram[data-panel="${CSS.escape(panel)}"]`) ?? null,
            current().zoom,
          ),
        place: placeAt,
      },
      target,
    ).then(({ panel, node }) => {
      setFocused(panel)
      setTyping({ panel, node })
    }, failed)

  const diagramFrames = () => new Map([...drawn].filter(([panel]) => kinds.get(panel) === DIAGRAM))

  const worldView = (): Rect => {
    const { w, h } = viewport()
    const from = toWorld(current(), { x: 0, y: 0 })
    return { ...from, w: w / current().zoom, h: h / current().zoom }
  }

  const besideButton = (at: Point) => {
    const { w } = viewport()
    return { x: Math.max(8, Math.min(at.x - PANEL_MENU_W, w - PANEL_MENU_W - 8)), y: at.y }
  }

  const fit = () => {
    setMenu(undefined)
    look(
      fitAll(
        [...visible.values(), ...[...frames].filter(([group]) => collapsed.has(group)).map(([, chip]) => chip)],
        viewport(),
        toolsClearance(),
      ),
    )
  }

  const zoomBy = (factor: number) => {
    const { w, h } = viewport()
    look(zoomAround(current(), factor, { x: w / 2, y: h / 2 }))
  }

  return (
    <div
      ref={surface}
      className="canvas"
      role="application"
      aria-label={`${workspace.name} canvas`}
      onPointerDown={onPointerDown}
      onContextMenu={onContextMenu}
    >
      <Zoom value={zoom}>
        <div ref={world} className="world">
          {workspace.groups.map((group) => {
            const frame = frames.get(group.group)
            return (
              frame && (
                <GroupFrame
                  key={group.group}
                  group={group}
                  color={groupColors.get(group.group) ?? ""}
                  frame={frame}
                  count={group.panels.filter((panel) => rects.has(panel)).length}
                  collapsed={collapsed.has(group.group)}
                  renaming={renaming === group.group}
                  onToggle={() => toggle(group)}
                  onDrag={(event) => moveGroup(group, event)}
                  onRename={() => setRenaming(group.group)}
                  onRenamed={(name) => renamed(group, name)}
                />
              )
            )
          })}
          {[...visible].map(([panel, seen]) => {
            const bare = bareOf(panel)
            if (bare)
              return (
                <BarePanel
                  key={panel}
                  connection={connection}
                  stream={panel}
                  offered={bare}
                  rect={rects.get(panel) ?? seen}
                  layer={raised.indexOf(panel) + 1}
                  zoom={() => current().zoom}
                  focused={panel === focused}
                  renaming={panel === renamingPanel}
                  typing={typing?.panel === panel ? typing.node : undefined}
                  onTyped={() => setTyping(undefined)}
                  onRenamed={(name) => renamedPanel(panel, name)}
                  onFocus={() => setFocused(panel)}
                  onPlacing={(next) => setOverrides((current) => new Map(current).set(panel, next))}
                  onPlaced={(next) => placeKept(panel, next).catch(failed)}
                  onBox={(box) => setBoxes((now) => boxedIn(now, panel, box))}
                  onOpenTab={() => onOpenTab(panel)}
                  onClose={() => removed(panel)}
                />
              )
            return (
              <Panel
                key={panel}
                connection={connection}
                stream={panel}
                kind={kinds.get(panel) ?? ""}
                rect={rects.get(panel) ?? seen}
                collapsed={shut.has(panel)}
                layer={raised.indexOf(panel) + 1}
                zoom={() => current().zoom}
                focused={panel === focused}
                renaming={panel === renamingPanel}
                onRenamed={(name) => renamedPanel(panel, name)}
                onFocus={() => setFocused(panel)}
                onPlacing={(next) => setOverrides((current) => new Map(current).set(panel, next))}
                onPlaced={(next) => placeKept(panel, next).catch(failed)}
                neighbors={[...rects]
                  .filter(([other]) => other !== panel && visible.has(other))
                  .map(([, other]) => other)}
                onGuides={setGuides}
                onDocked={({ side, before }) => {
                  setOverrides((current) => {
                    const kept = new Map(current)
                    kept.delete(panel)
                    return kept
                  })
                  setDocking({ panel, kind: kinds.get(panel) ?? "", side, before })
                }}
                ending={!elsewhere(workspaces, id, panel)}
                onOpenTab={() => onOpenTab(panel)}
                onMenu={(at) => {
                  const group = workspace.groups.find((each) => each.panels.includes(panel))
                  setMenu({ kind: "panel", at: besideButton(pointOf(at.x, at.y)), panel, group })
                }}
                onClose={(end) => {
                  if (panel === focused) setFocused(undefined)
                  closeShown(panel, end)
                }}
              />
            )
          })}
          {guides.map((guide) => (
            <span
              key={`${guide.axis}-${guide.at}-${guide.from}`}
              className={`snap-guide ${guide.axis}`}
              style={
                guide.axis === "x"
                  ? { left: guide.at, top: guide.from, height: guide.to - guide.from, width: 1 / zoom }
                  : { top: guide.at, left: guide.from, width: guide.to - guide.from, height: 1 / zoom }
              }
            />
          ))}
        </div>
      </Zoom>
      {itemsIn(placedItems, SUGGESTIONS).map((placed) => (
        <PlacedBlocks
          key={`${placed.pkg}/${placed.query}`}
          connection={connection}
          placed={placed}
          args={here}
          className="place-strip"
        />
      ))}
      {rects.size === 0 && <p className="canvas-hint">Right-click for a new panel</p>}
      {tools &&
        createPortal(
          <ZoomTools
            store={store}
            onOut={() => zoomBy(1 / ZOOM_BY)}
            onIn={() => zoomBy(ZOOM_BY)}
            onActual={() => zoomBy(1 / current().zoom)}
            onFit={fit}
          />,
          tools,
        )}
      {box && <div className="select-box" style={{ left: box.x, top: box.y, width: box.w, height: box.h }} />}
      {menu?.kind === "group" && (
        <GroupMenu
          at={onScreen(menu.at)}
          group={menu.group}
          collapsed={collapsed.has(menu.group.group)}
          color={groupColors.get(menu.group.group) ?? ""}
          swatches={swatches}
          avoiding={ownColor}
          onRename={chose(() => setRenaming(menu.group.group))}
          onToggle={chose(() => toggle(menu.group))}
          onColor={(color) => chose(() => colorGroup(connection, id, menu.group.group, color).catch(failed))()}
          onUnlink={chose(() => unlinkGroup(connection, id, menu.group.group).catch(failed))}
          onMove={chose(() => movedToNew(menu.group))}
          onClose={() => setMenu(undefined)}
        />
      )}
      {menu?.kind === "panel" && (
        <PanelMenu
          connection={connection}
          panel={menu.panel}
          kind={kinds.get(menu.panel) ?? ""}
          element={menu.element}
          rect={rects.get(menu.panel)}
          at={onScreen(menu.at)}
          group={menu.group}
          collapsed={shut.has(menu.panel)}
          onOpenTab={chose(() => onOpenTab(menu.panel))}
          onToggle={chose(() => collapsePanel(laying, id, menu.panel, !shut.has(menu.panel)).catch(failed))}
          named={givenNames.has(menu.panel)}
          onRemove={bareOf(menu.panel) ? chose(() => removed(menu.panel)) : undefined}
          onNewShape={
            kinds.get(menu.panel) === DIAGRAM
              ? chose(() => void newShape(panelShape(menu.panel, menu.element, toWorld(current(), menu.at))))
              : undefined
          }
          onRename={chose(() => setRenamingPanel(menu.panel))}
          onForget={chose(() => renamePanel(connection, menu.panel, null).catch(failed))}
          onUnlink={chose(() => leaveGroup(connection, id, menu.panel).catch(failed))}
          onDock={(side) =>
            chose(() => setDocking({ panel: menu.panel, kind: kinds.get(menu.panel) ?? "", side, before: null }))()
          }
          onQuickSize={(quick) => chose(() => resizeTo(menu.panel, quick).catch(failed))()}
          onUseSize={chose(() => keepSizeOf(menu.panel).catch(failed))}
          scale={textScales.get(textScope(menu.panel, kinds.get(menu.panel), keys.get(menu.panel))) ?? 1}
          kindText={kindTexts[sizeKindOf(kinds.get(menu.panel) ?? "")]}
          onUseText={(percent) =>
            chose(() => setTextForKind(connection, kinds.get(menu.panel) ?? "", percent).catch(failed))()
          }
          onClose={() => setMenu(undefined)}
        />
      )}
      {menu?.kind === "canvas" && (
        <RightClickBox label="Canvas" placed={{ at: onScreen(menu.at) }} onClose={() => setMenu(undefined)}>
          <MenuItem
            label={NEW_SHAPE}
            onClick={chose(() => void newShape(canvasShape(diagramFrames(), worldView(), menu.world)))}
          />
          <Submenu
            label="New panel"
            choices={newPanel.entries(menu.at, placeAt(menu.world))}
            heading={null}
            onChosen={() => setMenu(undefined)}
          />
          <MenuItem
            label="Include panel…"
            onClick={() => {
              setMenu(undefined)
              newPanel.include(menu.at, placeAt(menu.world))
            }}
          />
          <MenuSeparator />
          <MenuItem label="Fit all" onClick={fit} />
        </RightClickBox>
      )}
      {problem && <Problem text={problem} className="canvas-problem" />}
    </div>
  )
}

type ZoomToolsProps = {
  store: CameraStore
  onOut: () => void
  onIn: () => void
  onActual: () => void
  onFit: () => void
}

function ZoomTools({ store, onOut, onIn, onActual, onFit }: ZoomToolsProps) {
  const camera = useSyncExternalStore(store.subscribe, store.get)
  const percent = Math.round((camera?.zoom ?? 1) * 100)
  return (
    <span className="zoom-tools">
      <Button
        emphasis="quiet"
        size="small"
        icon={<MinusIcon />}
        aria-label="Zoom out"
        title="Zoom out"
        onClick={onOut}
      />
      <Button
        emphasis="quiet"
        size="small"
        className="zoom-level"
        aria-label={`Zoom ${percent}%, back to 100%`}
        title="Back to 100%"
        onClick={onActual}
      >
        {percent}%
      </Button>
      <Button emphasis="quiet" size="small" icon={<PlusIcon />} aria-label="Zoom in" title="Zoom in" onClick={onIn} />
      <Button
        emphasis="quiet"
        size="small"
        icon={<FitIcon />}
        aria-label="Fit all panels"
        title="Fit all panels"
        onClick={onFit}
      />
    </span>
  )
}

type PanelProps = {
  connection: Connection
  stream: string
  kind: string
  rect: Rect
  collapsed: boolean
  layer: number
  zoom: () => number
  focused: boolean
  renaming: boolean
  onRenamed: (name: string | undefined) => void
  onFocus: () => void
  onPlacing: (rect: Rect) => void
  onPlaced: (rect: Rect) => void
  neighbors: readonly Rect[]
  onGuides: (guides: readonly Guide[]) => void
  onDocked: (docks: NonNullable<Release["docks"]>) => void
  ending: boolean
  onClose: (end: (() => void) | undefined) => void
  onOpenTab: () => void
  onMenu: (at: Point) => void
}

function Panel({
  connection,
  stream,
  kind,
  rect,
  collapsed,
  layer,
  zoom,
  focused,
  renaming,
  onRenamed,
  onFocus,
  onPlacing,
  onPlaced,
  neighbors,
  onGuides,
  onDocked,
  ending,
  onClose,
  onOpenTab,
  onMenu,
}: PanelProps) {
  const type = panelType(kind)
  const title = panelTitle(kind, useAtomValue(aboutAtom).get(stream))
  const named = useAtomValue(givenNamesAtom).has(stream)
  const closing = type.useClosing(stream, kind)
  const discardDraft = useAtomSet(draftAtom(stream))
  const frame = useRef<HTMLElement>(null)
  const openTab = useEffectEvent(onOpenTab)
  const offered = useAtomValue(offeredPanelsAtom).get(kind)
  const tint = swatchOf(useAtomValue(panelTintAtom(kind, stream)))
  const close = ending ? () => type.end(connection, stream, offered) : undefined
  const asked = async () => {
    if (!ending || closing === null) return onClose(close)
    if (closing === "running") {
      if (await confirmed(`Close ${title}?`, "What's running in it stops.", "Close")) onClose(close)
      return
    }
    const chosen = await savesFirst(title)
    if (chosen === "discard") {
      discardDraft(undefined)
      onClose(close)
    }
    if (chosen === "save" && (await savedPanel(stream))) onClose(close)
  }
  useCloses(() => {
    if (focused) asked()
    return focused
  })

  useEffect(() => {
    const held = frame.current
    if (!held) return
    const keepFocus = (event: globalThis.MouseEvent) => {
      if (event.target instanceof Element && event.target.closest(HANDLES) && !event.target.closest("input")) {
        event.preventDefault()
      }
    }
    const opensTab = (event: globalThis.MouseEvent) => {
      const under = document.elementFromPoint(event.clientX, event.clientY)
      if (under?.closest("header") && !under.closest("button")) openTab()
    }
    held.addEventListener("mousedown", keepFocus)
    held.addEventListener("dblclick", opensTab)
    return () => {
      held.removeEventListener("mousedown", keepFocus)
      held.removeEventListener("dblclick", opensTab)
    }
  }, [])

  const setHover = useAtomSet(dockHoverAtom)

  const reshape = (
    event: PointerEvent<HTMLElement>,
    change: (rect: Rect, by: Point, zoom: number) => Rect,
    docking = false,
  ) => {
    if (event.button !== 0 || !frame.current || !grabbed(event.target, event.currentTarget)) return
    const from = rect
    let latest: Rect | undefined
    const target = (by: Point, free: boolean) => {
      const next = change(from, by, zoom())
      return free ? unsnapped(next) : snapRect(next, from, neighbors, zoom())
    }
    drag(
      frame.current,
      event,
      (by, at, moving) => {
        const { rect: next, guides } = target(by, moving.metaKey)
        latest = next
        onPlacing(next)
        onGuides(guides)
        if (docking) setHover(dockingAt(at, stream)?.side ?? null)
      },
      (by, at, released) => {
        onFocus()
        setHover(null)
        onGuides([])
        if (still(by)) return
        const docks = docking ? dockingAt(at, stream) : undefined
        if (docks) onDocked(docks)
        else onPlaced(target(by, released.metaKey).rect)
      },
      () => {
        setHover(null)
        onGuides([])
        if (latest) onPlaced(latest)
      },
    )
  }

  return (
    <>
      <section
        ref={frame}
        className={`tp${focused ? " focused" : ""}${collapsed ? " collapsed" : ""}${tint === null ? "" : " tinted"}`}
        aria-label={title}
        data-panel={stream}
        style={{
          left: rect.x,
          top: rect.y,
          width: rect.w,
          height: collapsed ? TITLE_H : rect.h,
          zIndex: layer,
          ...tinted(tint),
        }}
      >
        <header onPointerDown={(event) => reshape(event, moved, true)}>
          <span className="grow" {...tip(title)}>
            {renaming ? (
              <NameField
                initial={title}
                placeholder="Panel name"
                blank={named}
                onDone={onRenamed}
                onCancel={() => onRenamed(undefined)}
              />
            ) : (
              <>
                <PanelDot panel={stream} kind={kind} />
                <type.Name panel={stream} kind={kind} />
                <Edited panel={stream} />
                <KeepButton panel={stream} />
                <BranchChip connection={connection} panel={stream} kind={kind} />
                <ThreadChip panel={stream} />
                <TextSizeChip panel={stream} />
              </>
            )}
          </span>
          {focused && type.Hint && <type.Hint panel={stream} />}
          {type.Tools && !collapsed && <type.Tools connection={connection} panel={stream} kind={kind} />}
          <button
            type="button"
            className="tp-close"
            aria-label={`Actions for ${title}`}
            {...tip("Panel actions")}
            aria-haspopup="menu"
            onClick={(event) => {
              const button = event.currentTarget.getBoundingClientRect()
              onMenu({ x: button.right, y: button.bottom + 4 })
            }}
          >
            ⋮
          </button>
          <button
            type="button"
            className="tp-close hover-only"
            aria-label={`Open ${title} as a tab`}
            {...tip("Open as a tab")}
            onClick={onOpenTab}
          >
            ⤢
          </button>
          <button
            type="button"
            className="tp-close hover-only"
            aria-label={`Close ${title}`}
            {...tip(ending ? "Close" : "Remove from this workspace")}
            onClick={asked}
          >
            ×
          </button>
        </header>
        {!collapsed && (
          <>
            <div className="tp-body">
              <type.Body connection={connection} panel={stream} kind={kind} focused={focused} />
              {!focused && <div className="tp-shield" onPointerDown={(event) => reshape(event, moved, true)} />}
            </div>
            <button
              type="button"
              className="tp-resize"
              aria-label={`Resize ${title}`}
              {...tip("Drag, or ⌥⌘⇧ and the arrow keys")}
              onPointerDown={(event) => reshape(event, resized)}
              onKeyDown={(event) => {
                const direction = event.key.replace(/^Arrow/, "").toLowerCase()
                if (!event.key.startsWith("Arrow") || !isDirection(direction)) return
                event.preventDefault()
                onPlaced(stretched(rect, direction))
              }}
            />
          </>
        )}
      </section>
      <div
        className="tp-edges"
        style={{ left: rect.x, top: rect.y, width: rect.w, height: collapsed ? TITLE_H : rect.h, zIndex: layer }}
      >
        {OTHER_EDGES.map((edge) => (
          <div key={edge} className={`tp-edge ${edge}`} onPointerDown={(event) => reshape(event, pulled(edge))} />
        ))}
      </div>
    </>
  )
}
