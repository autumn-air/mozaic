import type { NodeShape } from "../generated/mozaic_ui.ts"
import type { Point } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import type { Link } from "./diagramEdit.ts"
import {
  DIAGRAM_ADD_SHAPE,
  DIAGRAM_CONNECT,
  DIAGRAM_DELETE,
  DIAGRAM_RELABEL,
  DIAGRAM_RELABEL_EDGE,
  DIAGRAM_RESHAPE,
} from "./hosts.ts"
import { answered } from "./requests.ts"

export type Edits = {
  readonly addShape: (label: string, at: Point) => Promise<string>
  readonly connect: (link: Link) => Promise<void>
  readonly reshape: (node: string, shape: NodeShape) => Promise<void>
  readonly relabel: (node: string, label: string) => Promise<void>
  readonly relabelArrow: (link: Link, label: string) => Promise<void>
  readonly remove: (nodes: readonly string[], arrows: readonly Link[]) => Promise<void>
}

export const wireShape = (shape: NodeShape) => shape.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)

export const editsOn = (connection: Connection, stream: string): Edits => {
  const ask = (type: string, payload: object) => answered({ connection, stream }, type, JSON.stringify(payload))
  return {
    addShape: (label, at) => ask(DIAGRAM_ADD_SHAPE, { label, shape: null, x: at.x, y: at.y }).then(String),
    connect: ({ from, to }) => ask(DIAGRAM_CONNECT, { from, to }).then(() => undefined),
    reshape: (node, shape) => ask(DIAGRAM_RESHAPE, { node, shape: wireShape(shape) }).then(() => undefined),
    relabel: (node, label) => ask(DIAGRAM_RELABEL, { node, label }).then(() => undefined),
    relabelArrow: ({ from, to }, label) => ask(DIAGRAM_RELABEL_EDGE, { from, to, label }).then(() => undefined),
    remove: (nodes, arrows) => ask(DIAGRAM_DELETE, { nodes, edges: arrows }).then(() => undefined),
  }
}
