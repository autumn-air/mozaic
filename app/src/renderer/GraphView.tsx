import { useAtomValue } from "@effect/atom-react"
import { type CSSProperties, useId, useLayoutEffect, useMemo, useRef, useState } from "react"
import type { Action, Change, Graph, GraphEdge, GraphNode, NodeShape } from "../generated/mozaic_ui.ts"
import { lookAtom } from "./atoms.ts"
import { arrowKey, laidOut, NODE, nodeWidth, shownEdgeLabel } from "./graph.ts"
import { CHANGES, changesIn, changeWords, chipText, MARKS } from "./graphChanges.ts"
import { outlines } from "./graphShapes.ts"

type Props = { graph: Graph; onAct: (action: Action) => void }

const kebab = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)

function ShapeOutline({ shape, width }: { shape: NodeShape; width: number }) {
  const [outer, ...inner] = outlines(shape, width)
  return (
    <svg className="graph-shape" width={width} height={NODE.h} viewBox={`0 0 ${width} ${NODE.h}`} aria-hidden="true">
      <path className="graph-shape-fill" d={outer} />
      {inner.map((d) => (
        <path key={d} className="graph-shape-line" d={d} />
      ))}
    </svg>
  )
}

const changeClass = (change: Change | null | undefined) => (change ? ` change-${change}` : "")

const arrowId = (arrow: string, change: Change | null | undefined) => (change ? `${arrow}-${change}` : arrow)

const ends = (edge: GraphEdge) => edge.ends ?? "forward"

const lit = (edge: GraphEdge, hovered: string | null) => {
  if (hovered === null) return ""
  return edge.from === hovered || edge.to === hovered ? " lit" : " dim"
}

export function GraphView({ graph, onAct }: Props) {
  const { graphChanges } = useAtomValue(lookAtom)
  const widths = useMemo(() => new Map(graph.nodes.map((node) => [node.id, nodeWidth(node)])), [graph])
  const chipped = useMemo(
    () => graph.edges.map((edge) => ({ ...edge, label: chipText(edge, graphChanges) })),
    [graph, graphChanges],
  )
  const laid = useMemo(
    () =>
      laidOut(
        graph.nodes.map((node) => node.id),
        chipped,
        widths,
      ),
    [graph, chipped, widths],
  )
  const used = useMemo(() => changesIn(graph), [graph])
  const arrow = useId().replace(/:/g, "")
  const frame = useRef<HTMLElement>(null)
  const [scale, setScale] = useState(1)
  const [hovered, setHovered] = useState<string | null>(null)

  useLayoutEffect(() => {
    const held = frame.current
    if (!held) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setScale(Math.min(1, entry.contentRect.width / Math.max(laid.width, 1)))
    })
    observer.observe(held)
    return () => observer.disconnect()
  }, [laid.width])

  const node = (shown: GraphNode) => {
    const at = laid.at.get(shown.id)
    if (!at) return null
    const width = widths.get(shown.id) ?? NODE.w
    const style: CSSProperties = { left: at.x, top: at.y, width, height: NODE.h }
    const className = `graph-node${shown.tone ? ` ${shown.tone}` : ""}${shown.shape ? ` shaped s-${kebab(shown.shape)}` : ""}${changeClass(shown.change)}`
    const named = shown.detail ? `${shown.label}: ${shown.detail}` : shown.label
    const title = shown.change ? `${changeWords[shown.change]}: ${named}` : named
    const content = (
      <>
        {shown.shape && <ShapeOutline shape={shown.shape} width={width} />}
        <span className="graph-label">{shown.label}</span>
        {shown.detail && <span className="graph-detail">{shown.detail}</span>}
        {shown.change && graphChanges === "outlines" && (
          <span className="graph-mark" aria-hidden="true">
            {MARKS[shown.change]}
          </span>
        )}
        {shown.change && <span className="sr-only">{changeWords[shown.change]}</span>}
      </>
    )
    const { action } = shown
    if (!action) {
      return (
        <div key={shown.id} className={className} style={style} title={title}>
          {content}
        </div>
      )
    }
    return (
      <button
        key={shown.id}
        type="button"
        className={className}
        style={style}
        title={title}
        aria-label={action.label}
        onClick={() => onAct(action)}
        onMouseEnter={() => setHovered(shown.id)}
        onMouseLeave={() => setHovered(null)}
        onFocus={() => setHovered(shown.id)}
        onBlur={() => setHovered(null)}
      >
        {content}
      </button>
    )
  }

  return (
    <figure ref={frame} className={`graph ${graphChanges}`} aria-label={graph.label}>
      <div className="graph-stage" style={{ height: laid.height * scale }}>
        <div className="graph-world" style={{ width: laid.width, height: laid.height, transform: `scale(${scale})` }}>
          <svg width={laid.width} height={laid.height} aria-hidden="true">
            <defs>
              {[null, ...CHANGES].map((change) => (
                <marker
                  key={change ?? "none"}
                  id={arrowId(arrow, change)}
                  viewBox="0 0 8 8"
                  refX="7"
                  refY="4"
                  markerWidth="7"
                  markerHeight="7"
                  orient="auto-start-reverse"
                >
                  <path d="M 0 0 L 8 4 L 0 8 z" className={`graph-arrow${changeClass(change)}`} />
                </marker>
              ))}
            </defs>
            {chipped.map((edge) => {
              const d = laid.paths.get(arrowKey(edge))
              if (!d) return null
              return (
                <path
                  key={arrowKey(edge)}
                  d={d}
                  className={`graph-edge ${edge.style}${edge.faint ? " faint" : ""}${changeClass(edge.change)}${lit(edge, hovered)}`}
                  markerEnd={ends(edge) === "none" ? undefined : `url(#${arrowId(arrow, edge.change)})`}
                  markerStart={ends(edge) === "both" ? `url(#${arrowId(arrow, edge.change)})` : undefined}
                />
              )
            })}
          </svg>
          {graph.nodes.map(node)}
          {chipped.map((edge) => {
            const spot = laid.labels.get(arrowKey(edge))
            if (!edge.label || !spot) return null
            return (
              <span
                key={`label-${arrowKey(edge)}`}
                className={`graph-edge-label${changeClass(edge.change)}${lit(edge, hovered)}`}
                style={{ left: spot.x, top: spot.y, height: spot.h }}
                title={edge.label}
              >
                {shownEdgeLabel(edge.label)}
              </span>
            )
          })}
        </div>
      </div>
      {used.length > 0 && (
        <figcaption className={`graph-key ${graphChanges}`}>
          {used.map((change) => (
            <span key={change} className={`graph-key-item change-${change}`}>
              <span className="graph-key-swatch" aria-hidden="true">
                {graphChanges === "outlines" ? MARKS[change] : ""}
              </span>
              {changeWords[change]}
            </span>
          ))}
        </figcaption>
      )}
    </figure>
  )
}
