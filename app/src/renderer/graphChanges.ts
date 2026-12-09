import type { Change, Graph, GraphEdge } from "../generated/mozaic_ui.ts"

export type GraphChanges = "tint" | "outlines"

export const CHANGES: readonly Change[] = ["added", "changed", "removed"]

export const MARKS: Record<Change, string> = { added: "+", changed: "~", removed: "−" }

export const changeWords: Record<Change, string> = { added: "Added", changed: "Changed", removed: "Removed" }

export const changesIn = (graph: Graph): readonly Change[] => {
  const used = new Set<Change>()
  for (const { change } of [...graph.nodes, ...graph.edges]) if (change) used.add(change)
  return CHANGES.filter((change) => used.has(change))
}

export const chipText = (edge: GraphEdge, style: GraphChanges): string | null => {
  if (style !== "outlines" || !edge.change) return edge.label ?? null
  return edge.label ? `${MARKS[edge.change]} ${edge.label}` : MARKS[edge.change]
}
