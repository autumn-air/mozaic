import { RegistryContext, useAtomSet, useAtomValue } from "@effect/atom-react"
import { Option } from "effect"
import { AsyncResult } from "effect/reactivity"
import { type CSSProperties, type ReactNode, useContext, useEffect, useEffectEvent, useRef, useState } from "react"
import type { ClaudeWanted } from "../generated/mozaic_agent.ts"
import type { LayoutView as Shown } from "../generated/mozaic_ui.ts"
import type { ClosedPanel, Workspace } from "../generated/mozaic_workspace.ts"
import { appPanel, dockHoverOf, dockingSide, WELCOME, WORKSPACE_ZONE } from "./apps.ts"
import {
  aboutAtom,
  appPanelAtom,
  appsPanelSizeAtom,
  arrangementOf,
  composerAtom,
  dockHoverAtom,
  dockingAtom,
  excerptAtom,
  firstLaunchAtom,
  focusedPanelAtom,
  groupColorsAtom,
  keeperAtom,
  keysAtom,
  type LinkWanted,
  layoutAtom,
  lineAtom,
  linksAtom,
  linkWantedAtom,
  listed,
  type OfferedPanel,
  offeredPanelsAtom,
  openingPanelsAtom,
  type PathWanted,
  panelNoteAtom,
  panelSizesAtom,
  pathWantedAtom,
  previewingAtom,
  rememberedSizesAtom,
  reopeningAtom,
  revealAllAtom,
  revealAtom,
  settingsDialogAtom,
  settingValuesAtom,
  shownAtom,
  tilingAtom,
  trailAtom,
  undockedAtom,
  workspaceViewAtom,
} from "./atoms.ts"
import { BranchChip } from "./BranchChip.tsx"
import { isFolder } from "./bridge.ts"
import { Canvas, type Focusing } from "./Canvas.tsx"
import { ChoiceMenu } from "./ChoiceMenu.tsx"
import {
  arranged,
  besideOf,
  nearestFree,
  nearView,
  type Point,
  type Rect,
  restored,
  type View,
  viewCenter,
} from "./canvas.ts"
import { opened as claudeOpened, decodeClaudeWanted, isClaudeWanted, settled } from "./claudeTerminal.ts"
import type { Connection } from "./connection.ts"
import { usePanelChoices } from "./described.ts"
import { droppedRect, groupAt, offeredForEntry, panelShowing, worldAt } from "./entryDrop.ts"
import { inView } from "./excerpt.ts"
import { excerptOpening } from "./excerptOpens.ts"
import { focusFront } from "./focus.ts"
import { heldElsewhere } from "./grouping.ts"
import { useHeld } from "./held.ts"
import { home } from "./home.ts"
import { FILE_PACKAGE, FILE_SEARCH, WEB_SHOW } from "./hosts.ts"
import { AGENT_PREFIX } from "./inTerminal.ts"
import { APP, SKETCH, TERMINAL, WORKSPACE } from "./kinds.ts"
import { Button } from "./kit/Button.tsx"
import { Menu, MenuItem, MenuSeparator } from "./kit/Menu.tsx"
import { tip } from "./kit/tip.ts"
import { ListView } from "./ListView.tsx"
import type { ReferencesAnswer } from "./languageHelp.ts"
import { NEW_TERMINAL_COMMAND, useCloses, useMenuCommands } from "./menu.ts"
import { NewPanelButton } from "./NewPanelButton.tsx"
import { useNewPanel } from "./newPanel.tsx"
import { openedHow, openingOfKind } from "./opening.ts"
import { tilde } from "./output.ts"
import { PanelSheetHost } from "./PanelCard.tsx"
import { PanelDot } from "./PanelDot.tsx"
import { Problem } from "./Problem.tsx"
import { Here, KeepPreview, OpenBeside, type Opening, ShowReferences, Travelling } from "./panel.ts"
import { fittingFor, newPanelSize, rememberedSize } from "./panelSizing.ts"
import {
  adoptPanel,
  colorGroup,
  forgetClosed,
  hereFor,
  includeAt,
  joinGroup,
  keepPreview,
  makeGroup,
  newOfferedPanel,
  openPayload,
  type Placing,
  place,
  placeBehind,
  placeWanted,
  renamePanel,
  reopenPanel,
  type Spreads,
  setTabs,
  showAs,
  standAlone,
  useLaying,
  type WantedPanel,
} from "./panels.ts"
import { type BodyProps, Edited, panelTitle, panelType } from "./panelTypes.tsx"
import { overPeek, peekTitle } from "./peek.ts"
import { comesBack, folderGone, rejoining, spotFor } from "./reopening.ts"
import { answered } from "./requests.ts"
import { endPanelSheet, openPanelSheet, type Peek, panelSheetAtom } from "./sheets.ts"
import { besideFocused } from "./showMePlace.ts"
import { placedBefore, useSortable } from "./sortable.ts"
import { TextSizeChip } from "./TextSizeChip.tsx"
import { ThreadChip } from "./Threads.tsx"
import { closed, members, NO_TABS, only, opened, stepped, type TabState, TILINGS, tiled } from "./tabs.ts"
import { goneBack, goneForward, replaced, type Stop, travelKey } from "./trail.ts"
import { type Dropped, useEntryDrop } from "./useEntryDrop.tsx"
import { useHere } from "./useHere.ts"
import { firstPlaces } from "./welcome.ts"

type Props = { connection: Connection; workspace: Workspace; workspaces: readonly Workspace[] }

export function WorkspaceView({ connection, workspace, workspaces }: Props) {
  const laying = useLaying(connection)
  const id = workspace.workspace
  const layout = useHeld(useAtomValue(layoutAtom(id)))
  const arrangement = layout && "value" in layout ? layout.value : undefined
  const stored = arrangement?.tabs ?? NO_TABS
  const [chosen, setChosen] = useState<TabState>()
  const [problem, setProblem] = useState<string>()
  const [tools, setTools] = useState<HTMLElement | null>(null)
  const [choosing, setChoosing] = useState(false)
  const body = useRef<HTMLDivElement>(null)
  const shell = useRef<HTMLDivElement>(null)
  const [focusing, setFocusing] = useState<Focusing>()
  const spreads = useRef<Spreads>(new Map())
  const linkAsked = useRef<string | null>(null)
  const previewOpening = useRef<{ readonly path: string; readonly panel: Promise<string | undefined> }>(undefined)
  const [shownAs, setShownAs] = useState<Shown>()
  const startingView = useAtomValue(workspaceViewAtom)
  const registry = useContext(RegistryContext)
  const keys = useAtomValue(keysAtom)
  useAtomValue(settingValuesAtom(FILE_PACKAGE))
  const abouts = useAtomValue(aboutAtom)
  const previewing = useAtomValue(previewingAtom)
  const opening = useAtomValue(openingPanelsAtom)
  const groupColors = useAtomValue(groupColorsAtom(id))
  const offeredPanels = useAtomValue(offeredPanelsAtom)
  const links = listed(Option.getOrUndefined(AsyncResult.value(useAtomValue(linksAtom))))
  const panels = workspace.panels.map((panel) => panel.panel)
  const kinds = new Map(workspace.panels.map((panel) => [panel.panel, panel.kind]))
  const tabs = members(chosen ?? stored, panels)
  const view = shownAs ?? arrangement?.view ?? startingView
  const appsSize = useAtomValue(appsPanelSizeAtom)
  const sizes = useAtomValue(panelSizesAtom)
  const remembered = useAtomValue(rememberedSizesAtom)

  const failed = (error: unknown) => setProblem(error instanceof Error ? error.message : String(error))

  const change = (next: TabState) => {
    if (tabs.active !== null && next.active === null) setFocusing({ panel: tabs.active })
    setChosen(next)
    setProblem(undefined)
    setTabs(laying, id, next).catch(failed)
  }

  useCloses(() => {
    if (tabs.active === null) return false
    change(closed(tabs, tabs.active))
    return true
  })

  const announce = useEffectEvent((panel: string) => registry.set(focusedPanelAtom, panel))
  useEffect(() => {
    if (tabs.active !== null) announce(tabs.active)
  }, [tabs.active])

  const where = useHere(workspace)

  const nextPlace = (size = appsSize) =>
    besideOf(undefined, [...arranged(panels, arrangement?.panels ?? []).values()], size)

  const seenNow = (): View | undefined => {
    const box = body.current?.getBoundingClientRect()
    if (view !== "canvas" || !box || box.width === 0) return undefined
    return { camera: restored(arrangement?.camera ?? null), viewport: { w: box.width, h: box.height } }
  }

  const placeNearView = (size = appsSize) => {
    const box = body.current?.getBoundingClientRect()
    if (view !== "canvas" || !box || box.width === 0) return nextPlace(size)
    const rects = arranged(panels, arrangement?.panels ?? [])
    const focused = registry.get(focusedPanelAtom)
    const near = focused === null ? undefined : rects.get(focused)
    return nearView(
      restored(arrangement?.camera ?? null),
      { w: box.width, h: box.height },
      near,
      [...rects.values()],
      size,
    )
  }

  const newTerminal = (withAgent = false, typing?: string) => {
    const offered = offeredPanels.get(TERMINAL)
    if (!offered) return setProblem(`No installed extension draws ${TERMINAL} panels`)
    const size = newPanelSize(sizes, remembered, TERMINAL, null)
    newOfferedPanel(
      laying,
      id,
      offered,
      openPayload(offered, null, hereFor(offered, where)),
      placeNearView(size),
      fittingFor(sizes, TERMINAL),
      rememberedSize(remembered, TERMINAL, null),
    )
      .then((panel) => {
        if (withAgent) registry.set(composerAtom(panel), { mode: "field", prefix: AGENT_PREFIX })
        if (typing !== undefined) connection.send({ _tag: "text", strm: panel, text: typing, paste: false })
        show(panel)
      })
      .catch(failed)
  }

  useMenuCommands((command, text) => {
    if (command === "next-tab") change(stepped(tabs, 1))
    if (command === "previous-tab") change(stepped(tabs, -1))
    if (command === NEW_TERMINAL_COMMAND) newTerminal(false, text)
    if (command === "new-agent-terminal") newTerminal(true)
    if (command === "new-panel") chooseNewPanel()
    if (command === "search-in-files") void searchInFiles()
  })

  const show = (panel: string, alongside?: readonly string[]) => {
    if (tabs.active === null && view === "canvas") setFocusing({ panel, alongside })
    else change(opened(tabs, panel))
  }

  const openDropped = async ({ entry, at, onTabs }: Dropped) => {
    const offered = offeredForEntry(offeredPanels.values(), entry)
    if (!offered) return setProblem(`No installed extension opens ${entry.folder ? "folders" : "files"}`)
    try {
      const held = panelShowing(workspace.panels, keys, offered.kind, entry.path)
      if (held !== undefined) return show(held)
      const laid = await arrangementOf(registry, id)
      const rects = arranged(panels, laid.panels)
      const box = body.current?.getBoundingClientRect()
      const onCanvas = box !== undefined && !onTabs && tabs.active === null && view === "canvas"
      const world = box && worldAt(restored(laid.camera), box, at)
      const spot = onCanvas && world ? droppedRect(world, appsSize, [...rects.values()]) : nextPlace()
      const panel = await newOfferedPanel(laying, id, offered, openPayload(offered, entry.path), spot)
      const group = onCanvas && world ? groupAt(world, workspace.groups, rects) : undefined
      if (group !== undefined) await joinGroup(connection, id, group, [panel])
      if (onTabs) change(opened(tabs, panel))
      else show(panel)
    } catch (error) {
      failed(error)
    }
  }

  const dropping = useEntryDrop(openDropped)

  const keepAnswer = async (panel: string, kind: string) => {
    const laid = await arrangementOf(registry, id)
    const box = (body.current ?? shell.current)?.getBoundingClientRect()
    const middle = viewCenter(restored(laid.camera), { w: box?.width ?? 0, h: box?.height ?? 0 })
    const place = nearestFree(middle, newPanelSize(sizes, remembered, kind, null), [
      ...arranged(panels, laid.panels).values(),
    ])
    await standAlone(laying.connection, id, panel)
    await includeAt(laying, id, panel, kind, place)
    if (view === "lst") shownAsChanged("canvas")
    if (tabs.active !== null) change({ ...tabs, active: null })
    setFocusing({ panel })
  }

  useEffect(() => {
    registry.set(keeperAtom, keepAnswer)
  })
  useEffect(() => () => registry.set(keeperAtom, null), [registry])

  const newPanel = useNewPanel({
    connection,
    workspace,
    workspaces,
    bounds: () => {
      const box = body.current?.getBoundingClientRect()
      return { w: box?.width ?? 0, h: box?.height ?? 0 }
    },
    onMade: (panel) => show(panel),
    onProblem: setProblem,
  })

  const chooseNewPanel = () => {
    if (tabs.active !== null) change({ ...tabs, active: null })
    setChoosing(true)
  }

  const openTabs = (opening: readonly string[]) => {
    const first = opening[0]
    if (first === undefined) return
    const next = opening.reduce(opened, tabs)
    const alone = opening.length > 1 && next.open.every((panel) => opening.includes(panel))
    change({ ...next, active: first, tiling: alone ? "sideBySide" : next.tiling })
  }

  const shownAsChanged = (next: Shown) => {
    setShownAs(next)
    showAs(laying, id, next).catch(failed)
  }

  const titleOf = (panel: string) => {
    const kind = workspaces.flatMap((each) => each.panels).find((held) => held.panel === panel)?.kind
    return panelTitle(kind ?? "", abouts.get(panel))
  }

  const placing: Placing = {
    laying,
    offered: offeredPanels,
    keys,
    links,
    sizes,
    remembered,
    spreads: spreads.current,
    now: Date.now,
    titleOf,
    previewing,
    seeing: seenNow,
  }

  const pointAt = (panel: string, { key, line, owned }: WantedPanel, wasThere: boolean) => {
    if (line === null) return
    registry.set(lineAtom(panel), line)
    if (key === null) return
    if (wasThere && owned) return
    const excerpt = registry.get(excerptAtom(panel))
    if (!wasThere || previewing.has(panel) || excerpt?.path === key)
      registry.set(excerptAtom(panel), excerptOpening(registry.get(settingValuesAtom(FILE_PACKAGE)), key, line))
  }

  const placedBehind = async (behind: Workspace, offered: OfferedPanel, wanted: WantedPanel) => {
    const laid = await arrangementOf(registry, behind.workspace)
    const panel = await placeBehind(placing, behind, laid, offered, wanted)
    pointAt(
      panel,
      wanted,
      behind.panels.some((held) => held.panel === panel),
    )
  }

  const alreadyShown = ({ key, reaches }: WantedPanel, kind: string) =>
    key !== null &&
    workspace.panels.some(
      (held) => held.kind === kind && keys.get(held.panel) === key && (reaches?.(held.panel) ?? true),
    )

  const keepPeeked = async (
    offered: OfferedPanel,
    panel: string,
    args: string,
    key: string | null,
    beside: string | null,
  ) => {
    const laid = await arrangementOf(registry, id)
    await adoptPanel(placing, { workspace, placed: laid.panels }, offered, panel, args, key, beside)
    show(panel)
  }

  const peekAt = (offered: OfferedPanel, wanted: WantedPanel) => {
    const { args, key, beside, line } = wanted
    const peek: Peek = {
      workspace: id,
      title: peekTitle(key, line, offered.panel.title),
      ready: (panel) => pointAt(panel, { ...wanted, owned: false }, false),
      keep: (panel) => keepPeeked(offered, panel, args, key, beside),
    }
    return openPanelSheet(connection, registry, offered, args, beside, peek)
  }

  const stopOf = (panel: string): Stop | null => {
    const key = keys.get(panel)
    return key === undefined ? null : { key, line: registry.get(lineAtom(panel)) }
  }

  const noteReplaced = (panel: string, { key }: WantedPanel) => {
    const was = stopOf(panel)
    if (was === null || key === null || was.key === key) return
    registry.set(trailAtom(panel), replaced(registry.get(trailAtom(panel)), was))
  }

  const travel = (panel: string, way: "back" | "forward") => {
    const offered = offeredPanels.get(kinds.get(panel) ?? "")
    const now = stopOf(panel)
    if (!offered || now === null) return
    const trail = registry.get(trailAtom(panel))
    const gone = (way === "back" ? goneBack : goneForward)(trail, now)
    if (gone === null) return
    const { to } = gone
    reopenPanel(connection, offered, panel, openPayload(offered, to.key))
      .then(() => {
        registry.set(trailAtom(panel), gone.trail)
        registry.set(lineAtom(panel), to.line)
        registry.set(
          excerptAtom(panel),
          to.line === null ? null : excerptOpening(registry.get(settingValuesAtom(FILE_PACKAGE)), to.key, to.line),
        )
      })
      .catch(failed)
  }

  const travelled = useEffectEvent((event: KeyboardEvent) => {
    const way = travelKey(event)
    const focused = registry.get(focusedPanelAtom)
    if (way === null || focused === null || !panels.includes(focused)) return
    const trail = registry.get(trailAtom(focused))
    if ((way === "back" ? trail.back : trail.forward).length === 0) return
    event.preventDefault()
    travel(focused, way)
  })

  useEffect(() => {
    addEventListener("keydown", travelled)
    return () => removeEventListener("keydown", travelled)
  }, [])

  const showWanted = async (given: WantedPanel): Promise<string | undefined> => {
    const sheet = registry.get(panelSheetAtom)
    const asked = overPeek(given, sheet)
    if (asked !== given) endPanelSheet(connection, registry)
    const focused = besideFocused(asked, panels, registry.get(focusedPanelAtom))
    const wanted = { ...focused, how: focused.how ?? openingOfKind(opening, focused.kind) }
    const { kind, args, beside } = wanted
    const offered = offeredPanels.get(kind)
    if (!offered) return void setProblem(`No installed extension draws ${kind} panels`)
    if (offered.panel.sheet === true) return void openPanelSheet(connection, registry, offered, args, beside)
    const behind = heldElsewhere(workspaces, id, beside, beside)
    if (wanted.how === "peek" && behind === undefined && !alreadyShown(wanted, offered.kind))
      return void peekAt(offered, wanted)
    try {
      if (behind) return void (await placedBehind(behind, offered, wanted))
      const panel = await placeWanted(placing, { workspace, placed: arrangement?.panels ?? [], tabs }, offered, wanted)
      noteReplaced(panel, wanted)
      pointAt(
        panel,
        wanted,
        workspace.panels.some((held) => held.panel === panel),
      )
      if (wanted.nearby === true) show(panel, beside === null ? undefined : [beside])
      else if (beside != null && (kinds.get(beside) === SKETCH || wanted.owned === true)) show(panel, [beside])
      else if (!(wanted.claude && beside != null && wanted.clicked !== true)) show(panel)
      return panel
    } catch (error) {
      failed(error)
    }
  }

  const searchInFiles = async () => {
    const open = workspace.panels.find((held) => held.kind === FILE_SEARCH)
    const panel =
      open?.panel ??
      (await showWanted({
        kind: FILE_SEARCH,
        args: "{}",
        key: null,
        beside: registry.get(focusedPanelAtom),
        line: null,
        second: false,
        owned: true,
        claude: false,
      }))
    if (panel === undefined) return
    registry.set(revealAtom, { panel, tab: false })
    requestAnimationFrame(() =>
      document.querySelector<HTMLElement>(`section[data-panel="${CSS.escape(panel)}"] input`)?.focus(),
    )
  }

  const opener = [...offeredPanels.values()].find(({ panel }) => panel.ask?.pick === "file")

  const openBeside = (
    path: string,
    beside: string | null,
    {
      line = null,
      second: more = false,
      preview: asked = false,
      owned = false,
      answered = false,
      other = false,
      definition = false,
    }: Opening = {},
  ) => {
    const how = openedHow(opening, definition ? "definitions" : "files", other)
    const second = more || (other && how === "beside")
    const preview = how === "replace" && (asked || (line !== null && !second && !owned))
    if (!opener) return setProblem("No installed extension opens files")
    const settling = previewOpening.current
    if (settling?.path === path && !preview) {
      settling.panel.then((panel) => panel && keepPreview(connection, opener, panel)).catch(failed)
      return
    }
    const args = openPayload(opener, path, preview ? { preview } : {})
    const reaches = owned && line !== null ? (shown: string) => inView(registry.get(shownAtom(shown)), line) : undefined
    const panel = showWanted({
      kind: opener.kind,
      args,
      key: path,
      beside,
      line,
      second,
      owned,
      answered,
      reaches,
      claude: false,
      how,
      inPlace: definition,
    })
    if (!preview) return
    previewOpening.current = { path, panel }
    panel.finally(() => {
      if (previewOpening.current?.panel === panel) previewOpening.current = undefined
    })
  }

  const showReferences = ({ references, kind }: ReferencesAnswer, beside: string) => {
    const offered = offeredPanels.get(kind)
    if (!offered) return setProblem(`No installed extension draws ${kind} panels`)
    const args = JSON.stringify({ references })
    if (opening.references === "peek") {
      const peek: Peek = {
        workspace: id,
        title: `References · ${references.word}`,
        ready: () => undefined,
        keep: (panel) => keepPeeked(offered, panel, args, null, beside),
      }
      void openPanelSheet(connection, registry, offered, args, beside, peek)
      return
    }
    const open = opening.references === "beside" ? undefined : workspace.panels.find((held) => held.kind === kind)
    if (open === undefined) {
      void showWanted({ kind, args, key: null, beside, line: null, second: false, owned: true, claude: false })
      return
    }
    reopenPanel(connection, offered, open.panel, args)
      .then(() => show(open.panel, [beside]))
      .catch(failed)
  }

  const keepPanel = (panel: string) => {
    const own = offeredPanels.get(kinds.get(panel) ?? "")
    if (own && previewing.has(panel)) keepPreview(connection, own, panel).catch(failed)
  }

  const onWanted = useEffectEvent((wanted: WantedPanel) => showWanted(wanted))

  const wantedApp = useAtomValue(appPanelAtom)
  const onWantedApp = useEffectEvent((app: string) => {
    registry.set(appPanelAtom, null)
    const panel = appPanel(app)
    if (panels.includes(panel)) {
      show(panel)
      return
    }
    includeAt(laying, id, panel, APP, nextPlace())
      .then(() => show(panel))
      .catch(failed)
  })

  useEffect(() => {
    if (wantedApp) onWantedApp(wantedApp)
  }, [wantedApp])

  const firstLaunch = useAtomValue(firstLaunchAtom)
  const onFirstLaunch = useEffectEvent(() => {
    registry.set(firstLaunchAtom, false)
    const terminal = workspace.panels.find((panel) => panel.kind === TERMINAL)?.panel
    if (terminal === undefined) return registry.set(appPanelAtom, WELCOME)
    const places = firstPlaces()
    const welcome = appPanel(WELCOME)
    place(laying, id, terminal, places.terminal)
      .then(() => includeAt(laying, id, welcome, APP, places.welcome))
      .then(() => {
        setFocusing({ panel: terminal, fit: [terminal, welcome] })
        registry.set(composerAtom(terminal), { mode: "shell" })
        setTimeout(focusFront, 50)
      })
      .catch(failed)
  })

  useEffect(() => {
    if (firstLaunch) onFirstLaunch()
  }, [firstLaunch])

  const undocked = useAtomValue(undockedAtom)
  const onUndocked = useEffectEvent(({ panel, kind }: { panel: string; kind: string }) => {
    registry.set(undockedAtom, null)
    includeAt(laying, id, panel, kind, nextPlace())
      .then(() => show(panel))
      .catch(failed)
  })

  useEffect(() => {
    if (undocked) onUndocked(undocked)
  }, [undocked])

  const reopenedAs = useRef(new Map<string, string>())

  const startedAgain = async (closed: ClosedPanel, offered: OfferedPanel, spot: Rect) => {
    const gone = closed.folder !== null && !(await isFolder(closed.folder))
    const payload =
      closed.folder !== null && !gone
        ? openPayload(offered, null, { cwd: closed.folder })
        : openPayload(offered, null, hereFor(offered, where))
    const panel = await newOfferedPanel(laying, id, offered, payload, spot, undefined, { w: spot.w, h: spot.h })
    if (closed.name !== null) await renamePanel(connection, panel, closed.name)
    await forgetClosed(connection, closed.panel)
    if (gone && closed.folder !== null)
      registry.set(panelNoteAtom, { panel, text: folderGone(tilde(closed.folder, home), offered.panel.title) })
    return panel
  }

  const putBack = async (closed: ClosedPanel, spot: Rect) => {
    const offered = offeredPanels.get(closed.kind)
    if (offered !== undefined && comesBack(offered.panel) === "fresh") return startedAgain(closed, offered, spot)
    await includeAt(laying, id, closed.panel, closed.kind, spot)
    return closed.panel
  }

  const regroup = async (closed: ClosedPanel, panel: string) => {
    const now = (before: string) => reopenedAs.current.get(before) ?? before
    const back = rejoining(closed, workspace.groups, panels, now)
    if (back === null) return
    if ("join" in back) return void (await joinGroup(connection, id, back.join, [panel]))
    const made = await makeGroup(connection, id, [...back.make.mates, panel], back.make.name)
    if (back.make.color !== "") await colorGroup(connection, id, made, back.make.color)
  }

  const reopening = useAtomValue(reopeningAtom)
  const reopeningHere = arrangement !== undefined && reopening.some((closed) => closed.workspace === id)
  const onReopening = useEffectEvent(async () => {
    registry.set(
      reopeningAtom,
      reopening.filter((closed) => closed.workspace !== id),
    )
    const taken = [...arranged(panels, arrangement?.panels ?? []).values()]
    for (const closed of reopening.filter((each) => each.workspace === id)) {
      const spot = spotFor({ x: closed.x, y: closed.y, w: closed.w, h: closed.h }, taken, placeNearView)
      taken.push(spot)
      try {
        const panel = await putBack(closed, spot)
        reopenedAs.current.set(closed.panel, panel)
        await regroup(closed, panel)
        registry.set(revealAtom, { panel, tab: false })
      } catch (error) {
        failed(error)
      }
    }
  })

  useEffect(() => {
    if (reopeningHere) onReopening()
  }, [reopeningHere])

  const setDocking = useAtomSet(dockingAtom)
  const sorting = useSortable((panel, zone, before) => {
    if (zone === TABS) return change({ ...tabs, open: placedBefore(tabs.open, panel, before) })
    const side = dockingSide(zone)
    const kind = kinds.get(panel)
    if (side && kind) setDocking({ panel, kind, side, before })
  })

  const setDockHover = useAtomSet(dockHoverAtom)
  const hoveredSide = dockHoverOf(sorting.hovering)
  useEffect(() => {
    setDockHover(hoveredSide)
    return () => setDockHover(null)
  }, [hoveredSide, setDockHover])

  const wantedLink = useAtomValue(linkWantedAtom)
  const onWantedLink = useEffectEvent(({ url, beside }: LinkWanted) => {
    registry.set(linkWantedAtom, null)
    linkAsked.current = url
    answered({ connection, stream: beside ?? id }, WEB_SHOW, JSON.stringify({ url, beside })).catch(failed)
  })

  useEffect(() => {
    if (wantedLink) onWantedLink(wantedLink)
  }, [wantedLink])

  const wantedPath = useAtomValue(pathWantedAtom)
  const onWantedPath = useEffectEvent(({ path, beside = null, opening }: PathWanted) => {
    registry.set(pathWantedAtom, null)
    openBeside(path, beside, opening)
  })

  useEffect(() => {
    if (wantedPath) onWantedPath(wantedPath)
  }, [wantedPath])

  const reveal = useAtomValue(revealAtom)
  const onReveal = useEffectEvent((panel: string, tab: boolean) => {
    if (!panels.includes(panel)) return
    registry.set(revealAtom, null)
    if (tab) change(opened(tabs, panel))
    else show(panel)
  })

  const revealHere = reveal !== null && panels.includes(reveal.panel)

  useEffect(() => {
    if (reveal && revealHere) onReveal(reveal.panel, reveal.tab)
  }, [reveal, revealHere])

  const revealAll = useAtomValue(revealAllAtom)
  const onRevealAll = useEffectEvent((wanted: readonly string[], canvas: boolean) => {
    registry.set(revealAllAtom, null)
    const here = wanted.filter((panel) => panels.includes(panel))
    const first = here[0]
    if (first === undefined) return
    if (!canvas && (tabs.active !== null || view === "lst")) return openTabs(here)
    if (view === "lst") shownAsChanged("canvas")
    if (tabs.active !== null) change({ ...tabs, active: null })
    setFocusing({ panel: first, fit: here })
  })

  useEffect(() => {
    if (revealAll) onRevealAll(revealAll.panels, revealAll.canvas)
  }, [revealAll])

  const onClaudeWanted = useEffectEvent(async (wanted: ClaudeWanted) => {
    const { beside, goes, ticket } = wanted
    if (!panels.includes(beside)) return
    const offered = offeredPanels.get(TERMINAL)
    if (!offered) return setProblem(`No installed extension draws ${TERMINAL} panels`)
    try {
      const panel = await showWanted({
        kind: TERMINAL,
        args: openPayload(offered, null, hereFor(offered, where)),
        key: null,
        beside,
        line: null,
        second: true,
        claude: false,
        nearby: true,
      })
      if (panel === undefined) return
      const laid = await arrangementOf(registry, id)
      await settled(laying, id, goes, beside, panel, {
        groups: workspace.groups,
        panels: [...panels, panel],
        placed: laid.panels,
      })
      await claudeOpened(connection, panel, ticket)
    } catch (error) {
      failed(error)
    }
  })

  useEffect(
    () =>
      connection.listen((message) => {
        if (message._tag !== "live" || !isClaudeWanted(message.typ)) return
        onClaudeWanted(decodeClaudeWanted(message.payload))
      }),
    [connection],
  )

  useEffect(
    () =>
      connection.listen((message) => {
        if (message._tag !== "panelWanted") return
        const clicked = message.key != null && message.key === linkAsked.current
        if (clicked) linkAsked.current = null
        onWanted({ ...message, second: false, claude: true, clicked })
      }),
    [connection],
  )

  const stripes = new Map(
    workspace.groups.flatMap((group) =>
      group.panels.map((panel) => [panel, groupColors.get(group.group) ?? ""] as const),
    ),
  )

  return (
    <Here value={workspace}>
      <Travelling value={travel}>
        <OpenBeside value={openBeside}>
          <ShowReferences value={showReferences}>
            <KeepPreview value={keepPanel}>
              <div ref={shell} className="workspace" data-zone={WORKSPACE_ZONE} data-axis="x" {...dropping.target}>
                {dropping.hint}
                <TabStrip
                  connection={connection}
                  tabs={tabs}
                  kinds={kinds}
                  stripes={stripes}
                  sorting={sorting}
                  onChange={change}
                />
                {problem && <Problem text={problem} />}
                {tabs.active === null ? (
                  <div ref={body} className="workspace-body">
                    {view === "lst" ? (
                      <ListView
                        connection={connection}
                        workspace={workspace}
                        rects={arranged(panels, arrangement?.panels ?? [])}
                        collapsed={new Set(arrangement?.collapsed ?? [])}
                        onOpenTabs={openTabs}
                      />
                    ) : (
                      <Canvas
                        connection={connection}
                        workspace={workspace}
                        workspaces={workspaces}
                        tools={tools}
                        focusing={focusing}
                        newPanel={newPanel}
                        onOpenTab={(panel) => change(opened(tabs, panel))}
                      />
                    )}
                    <div className="view-tools">
                      <ViewSwitch view={view} onView={shownAsChanged} />
                      <NewPanelButton
                        open={choosing}
                        entries={(at) => newPanel.entries(at, placeNearView())}
                        onOpen={() => setChoosing(true)}
                        onClose={() => setChoosing(false)}
                      />
                    </div>
                    {newPanel.overlay}
                    {view === "canvas" && <div ref={setTools} className="view-tools zoom-corner" />}
                  </div>
                ) : (
                  <Tiles connection={connection} tabs={tabs} kinds={kinds} onChange={change} />
                )}
              </div>
              <PanelSheetHost connection={connection} workspace={id} />
            </KeepPreview>
          </ShowReferences>
        </OpenBeside>
      </Travelling>
    </Here>
  )
}

type Kinds = ReadonlyMap<string, string>

const TABS = "tabs"

type TabStripProps = {
  connection: Connection
  tabs: TabState
  kinds: Kinds
  stripes: ReadonlyMap<string, string>
  sorting: ReturnType<typeof useSortable>
  onChange: (tabs: TabState) => void
}

function TabStrip({ connection, tabs, kinds, stripes, sorting, onChange }: TabStripProps) {
  const abouts = useAtomValue(aboutAtom)
  const viewing = tabs.active !== null && tiled(tabs).cells.length === 1 ? tabs.active : null
  return (
    <div className="tabs">
      <div className="tab-list" role="tablist" aria-label="Workspace tabs" {...sorting.zone(TABS, "x")}>
        <Tab selected={tabs.active === null} onSelect={() => onChange({ ...tabs, active: null })}>
          Overview
        </Tab>
        {tabs.open.map((panel) => (
          <Tab
            key={panel}
            selected={tabs.active === panel || (tabs.active !== null && tabs.tiling !== "one")}
            current={tabs.active === panel}
            onSelect={() => onChange({ ...tabs, active: panel })}
            onClose={() => onChange(closed(tabs, panel))}
            panel={panel}
            stripe={stripes.get(panel)}
            name={panelTitle(kinds.get(panel) ?? "", abouts.get(panel))}
            sort={sorting.item(panel)}
          >
            <PanelDot panel={panel} kind={kinds.get(panel) ?? ""} />
            <TabName kinds={kinds} panel={panel} />
            <Edited panel={panel} />
            <BranchChip connection={connection} panel={panel} kind={kinds.get(panel) ?? ""} />
            <ThreadChip panel={panel} />
          </Tab>
        ))}
      </div>
      {viewing && <PanelTools kinds={kinds} connection={connection} panel={viewing} />}
      {tabs.open.length > 1 && <TilingMenu tabs={tabs} onChange={onChange} />}
    </div>
  )
}

function ViewSwitch({ view, onView }: { view: Shown; onView: (view: Shown) => void }) {
  return (
    <fieldset className="view-switch" aria-label="Show as">
      <button
        type="button"
        aria-pressed={view === "canvas"}
        {...tip("⌘-drag empty canvas to group panels")}
        onClick={() => onView("canvas")}
      >
        Canvas
      </button>
      <button type="button" aria-pressed={view === "lst"} onClick={() => onView("lst")}>
        List
      </button>
    </fieldset>
  )
}

type TabProps = {
  selected: boolean
  current?: boolean
  onSelect: () => void
  onClose?: () => void
  panel?: string
  stripe?: string
  name?: string
  sort?: ReturnType<ReturnType<typeof useSortable>["item"]>
  children: ReactNode
}

function Tab({ selected, current = selected, onSelect, onClose, panel, stripe, name, sort, children }: TabProps) {
  return (
    <span
      className="tab"
      data-tab={panel}
      data-selected={selected || undefined}
      data-current={current || undefined}
      data-grouped={stripe === undefined ? undefined : true}
      style={stripe ? ({ "--gc": `var(--${stripe})` } as CSSProperties) : undefined}
    >
      <button type="button" role="tab" aria-selected={current} className="tab-name" onClick={onSelect} {...sort}>
        {children}
      </button>
      {onClose && (
        <button
          type="button"
          className="tab-close"
          aria-label={name === undefined ? "Close tab" : `Close ${name}'s tab`}
          {...tip("Close tab")}
          onClick={onClose}
        >
          ×
        </button>
      )}
    </span>
  )
}

type TilingMenuProps = { tabs: TabState; onChange: (tabs: TabState) => void }

function TilingMenu({ tabs, onChange }: TilingMenuProps) {
  const [open, setOpen] = useState(false)
  const setDialog = useAtomSet(settingsDialogAtom)

  const pick = (tiling: TabState["tiling"]) => {
    setOpen(false)
    onChange({ ...tabs, tiling, active: tabs.active ?? tabs.open[0] ?? null })
  }

  return (
    <span className="option tiling">
      <Button
        emphasis="quiet"
        size="small"
        data-menu-trigger="tiling"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        Tile tabs <span aria-hidden="true">▾</span>
      </Button>
      {open && (
        <Menu
          label="Tile tabs"
          className="tiling-menu"
          placed={{ inline: {} }}
          keeps='[data-menu-trigger="tiling"]'
          onClose={() => setOpen(false)}
        >
          {TILINGS.map(({ tiling, name }) => (
            <MenuItem key={tiling} label={name} checked={tabs.tiling === tiling} onClick={() => pick(tiling)} />
          ))}
          <MenuSeparator />
          <MenuItem
            label="Tab layout…"
            onClick={() => {
              setOpen(false)
              setDialog({ tab: WORKSPACE })
            }}
          />
        </Menu>
      )}
    </span>
  )
}

type TilesProps = {
  connection: Connection
  tabs: TabState
  kinds: Kinds
  onChange: (tabs: TabState) => void
}

function Tiles({ connection, tabs, kinds, onChange }: TilesProps) {
  const { gap, share } = useAtomValue(tilingAtom)
  const grid = tiled(tabs, share)
  const holder = useRef<HTMLDivElement>(null)
  const several = grid.cells.length > 1
  const abouts = useAtomValue(aboutAtom)
  const [menu, setMenu] = useState<{ readonly panel: string; readonly at: Point }>()

  const focus = useEffectEvent((event: PointerEvent) => {
    const pane = event.target instanceof Element ? event.target.closest<HTMLElement>(".pane") : null
    const panel = pane?.dataset.panel
    if (panel && panel !== tabs.active) onChange({ ...tabs, active: panel })
  })

  const titled = useEffectEvent((event: MouseEvent) => {
    const pane = event.target instanceof Element ? event.target.closest(".pane > header")?.parentElement : null
    const panel = pane?.dataset.panel
    if (!panel) return
    event.preventDefault()
    setMenu({ panel, at: { x: event.clientX, y: event.clientY } })
  })

  useEffect(() => {
    const held = holder.current
    if (!held) return
    held.addEventListener("pointerdown", focus, true)
    held.addEventListener("contextmenu", titled)
    return () => {
      held.removeEventListener("pointerdown", focus, true)
      held.removeEventListener("contextmenu", titled)
    }
  }, [])

  return (
    <div
      ref={holder}
      className={several ? "tiles" : "tiles one"}
      style={{
        gridTemplateColumns: grid.columns,
        gridTemplateRows: grid.rows,
        ...(several ? { gap, padding: gap } : {}),
      }}
    >
      {grid.cells.map((cell) => {
        const focused = cell.panel === tabs.active
        const title = panelTitle(kinds.get(cell.panel) ?? "", abouts.get(cell.panel))
        return (
          <section
            key={cell.panel}
            className={several && focused ? "pane focused" : "pane"}
            aria-label={title}
            data-panel={cell.panel}
            style={{ gridColumn: cell.column, gridRow: cell.row }}
          >
            {several && (
              <header>
                <span className="grow">
                  <PanelDot panel={cell.panel} kind={kinds.get(cell.panel) ?? ""} />
                  <TabName kinds={kinds} panel={cell.panel} />
                  <BranchChip connection={connection} panel={cell.panel} kind={kinds.get(cell.panel) ?? ""} />
                  <ThreadChip panel={cell.panel} />
                  <TextSizeChip panel={cell.panel} />
                </span>
                <PanelTools kinds={kinds} connection={connection} panel={cell.panel} />
                <Button
                  emphasis="quiet"
                  size="small"
                  className="hover-only"
                  aria-label={`Show ${title} alone`}
                  onClick={() => onChange(only(tabs, cell.panel))}
                >
                  Show alone
                </Button>
                <button
                  type="button"
                  className="tp-close hover-only"
                  aria-label={`Close ${title}'s tab`}
                  {...tip("Close tab")}
                  onClick={() => onChange(closed(tabs, cell.panel))}
                >
                  ×
                </button>
              </header>
            )}
            <div className="pane-body">
              <PanelBody kinds={kinds} connection={connection} panel={cell.panel} focused={focused} />
            </div>
          </section>
        )
      })}
      {menu && (
        <PaneMenu
          connection={connection}
          panel={menu.panel}
          kind={kinds.get(menu.panel) ?? ""}
          at={menu.at}
          onClose={() => setMenu(undefined)}
        />
      )}
    </div>
  )
}

type PaneMenuProps = { connection: Connection; panel: string; kind: string; at: Point; onClose: () => void }

function PaneMenu({ connection, panel, kind, at, onClose }: PaneMenuProps) {
  const choices = usePanelChoices(connection, panel, kind)
  return choices.length > 0 ? <ChoiceMenu at={at} label="Panel actions" choices={choices} onClose={onClose} /> : null
}

function TabName({ kinds, panel }: { kinds: Kinds; panel: string }) {
  const kind = kinds.get(panel) ?? ""
  const { Name } = panelType(kind)
  return <Name panel={panel} kind={kind} />
}

type PanelBodyProps = Omit<BodyProps, "kind"> & { kinds: Kinds }

function PanelBody({ kinds, ...body }: PanelBodyProps) {
  const kind = kinds.get(body.panel) ?? ""
  const { Body } = panelType(kind)
  return <Body {...body} kind={kind} />
}

function PanelTools({ kinds, connection, panel }: { kinds: Kinds; connection: Connection; panel: string }) {
  const kind = kinds.get(panel) ?? ""
  const { Tools } = panelType(kind)
  return Tools ? <Tools connection={connection} panel={panel} kind={kind} /> : null
}
