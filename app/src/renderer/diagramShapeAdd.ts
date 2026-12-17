import type { OfferedPanel } from "./atoms.ts"
import type { Point, Rect } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { diagramOriginFor, freeBelow, NEW_DIAGRAM, NEW_SHAPE, type NewShapeAt, shapeOnDiagram } from "./diagramNew.ts"
import { editsOn } from "./diagramRequests.ts"
import { type Laying, newOfferedPanel } from "./panels.ts"

export type Adding = {
  readonly connection: Connection
  readonly laying: Laying
  readonly workspace: string
  readonly offered: OfferedPanel | undefined
  readonly originOf: (panel: string) => Point | undefined
  readonly shapesIn: (panel: string) => ReadonlyMap<string, Rect>
  readonly place: (origin: Point) => Rect
}

export type Added = { readonly panel: string; readonly node: string }

const missing = (what: string) => new Error(`${what} isn't on the canvas`)

const startedDiagram = async (adding: Adding, world: Point): Promise<Added> => {
  if (!adding.offered) throw missing("The diagram panel")
  const origin = diagramOriginFor(world)
  const panel = await newOfferedPanel(
    adding.laying,
    adding.workspace,
    adding.offered,
    JSON.stringify({ drawing: NEW_DIAGRAM }),
    adding.place(origin),
  )
  const node = await editsOn(adding.connection, panel).addShape(NEW_SHAPE, shapeOnDiagram(origin, world))
  return { panel, node }
}

const addedBelow = async (adding: Adding, panel: string, from: string): Promise<Added> => {
  const shapes = adding.shapesIn(panel)
  const start = shapes.get(from)
  if (!start) throw missing("The shape")
  const edits = editsOn(adding.connection, panel)
  const node = await edits.addShape(NEW_SHAPE, freeBelow(shapes, start))
  await edits.connect({ from, to: node })
  return { panel, node }
}

const addedAt = async (adding: Adding, panel: string, world: Point): Promise<Added> => {
  const origin = adding.originOf(panel)
  if (!origin) throw missing("The diagram")
  const node = await editsOn(adding.connection, panel).addShape(NEW_SHAPE, shapeOnDiagram(origin, world))
  return { panel, node }
}

export const addedShape = (adding: Adding, target: NewShapeAt): Promise<Added> =>
  target.kind === "diagram"
    ? startedDiagram(adding, target.world)
    : target.kind === "below"
      ? addedBelow(adding, target.panel, target.from)
      : addedAt(adding, target.panel, target.world)
