import type { Rect, Stored } from "./canvas.ts"
import type { Laying } from "./panels.ts"
import {
  closePanel,
  colorGroup,
  dropWorkspace,
  include,
  makeGroup,
  moveCamera,
  openWorkspace,
  placeAll,
  startWorkspace,
} from "./panels.ts"

export type MovingGroup = {
  readonly from: string
  readonly name: string
  readonly color: string
  readonly panels: readonly { readonly panel: string; readonly kind: string }[]
  readonly rects: ReadonlyMap<string, Rect>
  readonly camera: Stored
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error))

const settled = async (steps: readonly (() => Promise<unknown>)[]) => {
  const failures: string[] = []
  for (const step of steps) await step().catch((error) => failures.push(messageOf(error)))
  return failures
}

const undone = async (laying: Laying, workspace: string, added: readonly string[]) => {
  await settled([
    ...added.map((panel) => () => closePanel(laying.connection, workspace, panel, undefined)),
    () => dropWorkspace(laying.connection, workspace),
  ])
}

export const moveGroupToNewWorkspace = async (laying: Laying, moving: MovingGroup) => {
  const { connection } = laying
  const { from, name, color, panels, rects, camera } = moving
  const ids = panels.map(({ panel }) => panel)
  const workspace = await startWorkspace(connection, name, { glyph: null, color })
  const added: string[] = []
  try {
    const own = new Map(ids.flatMap((panel) => (rects.has(panel) ? [[panel, rects.get(panel) as Rect] as const] : [])))
    if (own.size > 0) await placeAll(laying, workspace, own)
    for (const { panel, kind } of panels) {
      await include(connection, workspace, panel, kind)
      added.push(panel)
    }
    const group = await makeGroup(connection, workspace, ids, name)
    await colorGroup(connection, workspace, group, color)
    await moveCamera(laying, workspace, camera)
  } catch (error) {
    await undone(laying, workspace, added)
    throw new Error(`Couldn't move ${name} to a new workspace, and nothing moved: ${messageOf(error)}`)
  }
  const stuck = await settled(ids.map((panel) => () => closePanel(connection, from, panel, undefined)))
  await openWorkspace(connection, workspace)
  if (stuck.length > 0) {
    throw new Error(
      `Moved ${name} to a new workspace, but ${stuck.length === 1 ? "1 panel also stays" : `${stuck.length} panels also stay`} in the old one: ${stuck[0]}`,
    )
  }
  return workspace
}
