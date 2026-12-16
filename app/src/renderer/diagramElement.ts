import type { Selection } from "../generated/mozaic_ui.ts"
import { bareSelection } from "./selections.ts"

export type DiagramElement = { readonly node: string } | { readonly from: string; readonly to: string }

type Drawn = {
  readonly nodes: readonly { readonly id: string; readonly label: string }[]
  readonly edges: readonly { readonly from: string; readonly to: string; readonly label?: string | null | undefined }[]
}

const MOST_NAMED = 8

const quoted = (words: string) => `"${words}"`

export const elementAt = (target: Element | null): DiagramElement | null => {
  const shape = target?.closest<HTMLElement>("[data-node]")?.dataset.node
  if (shape !== undefined) return { node: shape }
  const arrow = target?.closest<HTMLElement>("[data-from][data-to]")
  const { from, to } = arrow?.dataset ?? {}
  return from === undefined || to === undefined ? null : { from, to }
}

const labelOf = (graph: Drawn, id: string) => graph.nodes.find((node) => node.id === id)?.label

const neighboursOf = (graph: Drawn, id: string) => {
  const joined = graph.edges.flatMap((edge) => (edge.from === id ? [edge.to] : edge.to === id ? [edge.from] : []))
  return [...new Set(joined)].flatMap((other) => labelOf(graph, other) ?? [])
}

const connections = (labels: readonly string[]) => {
  const named = labels.slice(0, MOST_NAMED).map(quoted).join(", ")
  const more = labels.length - MOST_NAMED
  return more > 0 ? `${named} and ${more} more` : named
}

const shapeTitle = (graph: Drawn, id: string) => {
  const label = labelOf(graph, id)
  if (label === undefined) return null
  const neighbours = neighboursOf(graph, id)
  const joins = neighbours.length === 0 ? "" : `; connects to ${connections(neighbours)}`
  return `the shape ${quoted(label)} (id ${id}${joins})`
}

const arrowTitle = (graph: Drawn, from: string, to: string) => {
  const edge = graph.edges.find((each) => each.from === from && each.to === to)
  const [start, end] = [labelOf(graph, from), labelOf(graph, to)]
  if (edge === undefined || start === undefined || end === undefined) return null
  const words = edge.label ? ` ${quoted(edge.label)}` : ""
  return `the arrow${words} from ${quoted(start)} to ${quoted(end)} (ids ${from} → ${to})`
}

export const elementTitle = (graph: Drawn, diagram: string, element: DiagramElement): string | null => {
  const named = "node" in element ? shapeTitle(graph, element.node) : arrowTitle(graph, element.from, element.to)
  return named === null ? null : `the diagram ${quoted(diagram)}, ${named}`
}

export const elementSelection = (
  panel: string,
  about: string | null,
  graph: Drawn,
  diagram: string,
  element: DiagramElement,
): Selection | null => {
  const title = elementTitle(graph, diagram, element)
  return title === null ? null : { ...bareSelection(panel, about), title }
}
