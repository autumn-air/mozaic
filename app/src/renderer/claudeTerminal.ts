import { Schema } from "effect"
import { ClaudeWanted, type TerminalGoes } from "../generated/mozaic_agent.ts"
import { arranged, PANEL_SIZE, type Rect, underAll } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { CLAUDE_OPENED, CLAUDE_WANTED } from "./hosts.ts"
import { joinGroup, type Laying, makeGroup, place } from "./panels.ts"
import { answered } from "./requests.ts"

export const decodeClaudeWanted = Schema.decodeUnknownSync(Schema.fromJsonString(ClaudeWanted))

export const isClaudeWanted = (typ: string) => typ === CLAUDE_WANTED

export type Held = {
  readonly groups: readonly { readonly group: string; readonly panels: readonly string[] }[]
  readonly panels: readonly string[]
  readonly placed: readonly {
    readonly panel: string
    readonly x: number
    readonly y: number
    readonly w: number
    readonly h: number
  }[]
}

export const groupOf = (held: Held, panel: string) => held.groups.find((each) => each.panels.includes(panel))?.group

export const bottomSpot = (held: Held, panel: string): Rect => {
  const rects = arranged(held.panels, held.placed)
  const others = [...rects].filter(([each]) => each !== panel).map(([, rect]) => rect)
  const own = rects.get(panel)
  return underAll(others, own ? { w: own.w, h: own.h } : PANEL_SIZE)
}

export const settled = async (
  laying: Laying,
  workspace: string,
  goes: TerminalGoes,
  beside: string,
  panel: string,
  held: Held,
) => {
  if (goes === "tab") {
    const group = groupOf(held, beside)
    if (group === undefined) await makeGroup(laying.connection, workspace, [beside, panel])
    else await joinGroup(laying.connection, workspace, group, [panel])
  }
  if (goes === "bottom") await place(laying, workspace, panel, bottomSpot(held, panel))
}

export const opened = (connection: Connection, panel: string, ticket: string) =>
  answered({ connection, stream: panel }, CLAUDE_OPENED, JSON.stringify({ ticket }))
