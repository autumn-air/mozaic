import type { RegistryContext } from "@effect/atom-react"
import { Atom } from "effect/reactivity"
import type { ContextType } from "react"
import type { Sheet, SheetInput } from "../generated/mozaic_ui.ts"
import {
  composerAtom,
  keeperAtom,
  type OfferedPanel,
  offeredPanelsAtom,
  type ScratchState,
  scratchAtom,
  unsentAtom,
} from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { startedPanel } from "./panels.ts"
import { panelType } from "./panelTypes.tsx"
import { answered, failure, requested } from "./requests.ts"

type Registry = ContextType<typeof RegistryContext>

const aboutPanel = (panel: string) => JSON.stringify({ panel })

const prefill = (registry: Registry, connection: Connection, panel: string, input: SheetInput | null) => {
  if (input?._tag === "field") registry.set(composerAtom(panel), { mode: "field", prefix: input.prefix })
  if (input?._tag === "command") {
    const ran = { name: input.name, command: input.command, example: input.example }
    registry.set(composerAtom(panel), { mode: "command", ran })
  }
  if (input?._tag === "field" || input?._tag === "command") registry.set(unsentAtom(panel), input.text)
  if (input?._tag === "typed" && input.value !== "")
    connection.send({ _tag: "text", strm: panel, text: input.value, paste: false })
}

export const leaveSheet = (registry: Registry, shown: ScratchState, next: ScratchState | null) => {
  if (registry.get(scratchAtom) === shown) registry.set(scratchAtom, next)
}

export const keepSheet = async (
  connection: Connection,
  registry: Registry,
  pkg: string,
  sheet: Sheet,
  panel: string,
  workspace: string | undefined,
) => {
  const keeper = registry.get(keeperAtom)
  if (workspace === undefined || keeper === null) throw new Error("Open a workspace to keep it in")
  await keeper(panel, sheet.panel)
  if (sheet.keep === null) return
  const problem = await requested({ connection, stream: pkg }, `${pkg}/${sheet.keep}`, aboutPanel(panel))
  if (problem) throw new Error(problem)
}

export const dismissSheet = (
  connection: Connection,
  pkg: string,
  sheet: Sheet,
  panel: string,
  offered: OfferedPanel | undefined,
) => {
  if (sheet.dismiss === null) return panelType(sheet.panel).end(connection, panel, offered)
  void requested({ connection, stream: pkg }, `${pkg}/${sheet.dismiss}`, aboutPanel(panel))
}

const dismissedStarting = new WeakSet<ScratchState & object>()

export const dismissWhenStarted = (shown: ScratchState & object) => {
  dismissedStarting.add(shown)
}

export const openSheet = async (
  connection: Connection,
  registry: Registry,
  pkg: string,
  sheet: Sheet,
  keeping: boolean,
  workspace: string | undefined,
) => {
  const shown = { stage: "sheet", pkg, sheet, panel: null } as const
  registry.set(scratchAtom, shown)
  let started: string | undefined
  try {
    const panel = String(await answered({ connection, stream: pkg }, `${pkg}/${sheet.request}`, sheet.payload))
    started = panel
    if (dismissedStarting.has(shown))
      return dismissSheet(connection, pkg, sheet, panel, registry.get(offeredPanelsAtom).get(sheet.panel))
    prefill(registry, connection, panel, sheet.input)
    if (!keeping) return registry.set(scratchAtom, { stage: "sheet", pkg, sheet, panel })
    await keepSheet(connection, registry, pkg, sheet, panel, workspace)
    leaveSheet(registry, shown, null)
  } catch (error) {
    const retry = started === undefined ? { retryKeeping: keeping } : {}
    leaveSheet(registry, shown, { stage: "sheet", pkg, sheet, panel: null, problem: failure(error), ...retry })
  }
}

export type Peek = {
  readonly workspace: string
  readonly title: string
  readonly ready: (panel: string) => void
  readonly keep: (panel: string) => Promise<void>
}

export type PanelSheet = {
  readonly offered: OfferedPanel
  readonly panel: string | null
  readonly beside: string | null
  readonly problem?: string
  readonly peek?: Peek
}

export const panelSheetAtom = Atom.make<PanelSheet | null>(null).pipe(Atom.keepAlive)

export const endPanelSheet = (connection: Connection, registry: Registry) => {
  const shown = registry.get(panelSheetAtom)
  registry.set(panelSheetAtom, null)
  if (shown?.panel) panelType(shown.offered.kind).end(connection, shown.panel, shown.offered)
}

export const openPanelSheet = async (
  connection: Connection,
  registry: Registry,
  offered: OfferedPanel,
  payload: string,
  beside: string | null,
  peek?: Peek,
) => {
  endPanelSheet(connection, registry)
  registry.set(panelSheetAtom, { offered, panel: null, beside, peek })
  try {
    const panel = await startedPanel(connection, offered, payload)
    peek?.ready(panel)
    registry.set(panelSheetAtom, { offered, panel, beside, peek })
  } catch (error) {
    registry.set(panelSheetAtom, { offered, panel: null, beside, peek, problem: failure(error) })
  }
}

export const keepPeek = async (registry: Registry, shown: PanelSheet) => {
  if (!shown.peek || !shown.panel) return
  await shown.peek.keep(shown.panel)
  registry.set(panelSheetAtom, null)
}
