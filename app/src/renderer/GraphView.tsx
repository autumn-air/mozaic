import { useAtomValue } from "@effect/atom-react"
import {
  type CSSProperties,
  Fragment,
  type PointerEvent,
  type ReactNode,
  useEffect,
  useEffectEvent,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react"
import type { Action, Change, Graph, GraphEdge, GraphNode, NodeShape } from "../generated/mozaic_ui.ts"
import { lookAtom } from "./atoms.ts"
import { Dots, EditBar, LinkPreview, Relabel } from "./DiagramEditing.tsx"
import { placedDiagram, shiftedBy } from "./diagram.ts"
import {
  arrowBarAnchor,
  barAnchor,
  type Link,
  type Linking,
  midOf,
  newShapeAt,
  type Renaming,
  sameLink,
  shapeAt,
} from "./diagramEdit.ts"
import { elementAt } from "./diagramElement.ts"
import type { Edits } from "./diagramRequests.ts"
import { drag, still } from "./dragging.ts"
import {
  arrowKey,
  type Laid,
  laidOut,
  NODE,
  nodeWidth,
  type Point,
  type Rect,
  shownEdgeLabel,
  wrappedTo,
} from "./graph.ts"
import { CHANGES, changesIn, changeWords, chipText, type GraphChanges, MARKS } from "./graphChanges.ts"
import { outlines } from "./graphShapes.ts"
import { tip } from "./kit/tip.ts"
import { nodeTextWidth } from "./textWidth.ts"

export type CanvasEditing = {
  readonly edits: Edits
  readonly arrow: Link | null
  readonly renaming: Renaming | null
  readonly onArrow: (link: Link) => void
  readonly onRenaming: (target: Renaming | null) => void
  readonly onAdded: (id: string) => void
  readonly onRemove: () => void
  readonly onProblem: (error: unknown) => void
}

export type OnCanvas = {
  readonly zoom: () => number
  readonly selected: string | null
  readonly onSelect: (node: string) => void
  readonly onMoved?: (node: string, at: Point) => Promise<void>
  readonly onBox: (box: Rect) => void
  readonly edit?: CanvasEditing
}

type Props = { graph: Graph; onAct: (action: Action) => void; canvas?: OnCanvas }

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

const pick = (arrows: ArrowHandlers, link: Link) => (event: PointerEvent<Element>) => {
  if (event.button !== 0) return
  event.stopPropagation()
  arrows.onPick({ from: link.from, to: link.to })
}

const lit = (edge: GraphEdge, hovered: string | null) => {
  if (hovered === null) return ""
  return edge.from === hovered || edge.to === hovered ? " lit" : " dim"
}

const nodeClass = (shown: GraphNode, shape: NodeShape | null) =>
  `graph-node${shown.tone ? ` ${shown.tone}` : ""}${shape ? ` shaped s-${kebab(shape)}` : ""}${changeClass(shown.change)}`

const nodeTitle = (shown: GraphNode) => {
  const named = shown.detail ? `${shown.label}: ${shown.detail}` : shown.label
  return shown.change ? `${changeWords[shown.change]}: ${named}` : named
}

type ContentProps = { shown: GraphNode; shape: NodeShape | null; width: number; graphChanges: GraphChanges }

function NodeContent({ shown, shape, width, graphChanges }: ContentProps) {
  return (
    <>
      {shape && <ShapeOutline shape={shape} width={width} />}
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
}

const useDrawn = (graph: Graph) => {
  const { graphChanges } = useAtomValue(lookAtom)
  const widths = useMemo(() => new Map(graph.nodes.map((node) => [node.id, nodeWidth(node, nodeTextWidth)])), [graph])
  const chipped = useMemo(
    () => graph.edges.map((edge) => ({ ...edge, label: chipText(edge, graphChanges) })),
    [graph, graphChanges],
  )
  return { graphChanges, widths, chipped }
}

type WorldProps = {
  laid: Laid
  chipped: readonly GraphEdge[]
  hovered: string | null
  style: CSSProperties
  children: ReactNode
  hits?: boolean
  arrows?: ArrowHandlers
}

type ArrowHandlers = {
  readonly picked: Link | null
  readonly onPick: (link: Link) => void
}

function GraphWorld({ laid, chipped, hovered, style, children, hits = false, arrows }: WorldProps) {
  const arrow = useId().replace(/:/g, "")
  return (
    <div className="graph-world" style={style}>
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
            <Fragment key={arrowKey(edge)}>
              <path
                d={d}
                className={`graph-edge ${edge.style}${edge.faint ? " faint" : ""}${sameLink(arrows?.picked ?? null, edge) ? " selected" : ""}${changeClass(edge.change)}${lit(edge, hovered)}`}
                markerEnd={ends(edge) === "none" ? undefined : `url(#${arrowId(arrow, edge.change)})`}
                markerStart={ends(edge) === "both" ? `url(#${arrowId(arrow, edge.change)})` : undefined}
              />
              {hits && (
                <path
                  d={d}
                  className="graph-edge-hit"
                  data-from={edge.from}
                  data-to={edge.to}
                  onPointerDown={arrows && pick(arrows, edge)}
                />
              )}
            </Fragment>
          )
        })}
      </svg>
      {children}
      {chipped.map((edge) => {
        const spot = laid.labels.get(arrowKey(edge))
        if (!edge.label || !spot) return null
        return (
          <span
            key={`label-${arrowKey(edge)}`}
            className={`graph-edge-label${changeClass(edge.change)}${lit(edge, hovered)}`}
            style={{ left: spot.x, top: spot.y, height: spot.h }}
            {...(hits ? { "data-from": edge.from, "data-to": edge.to } : {})}
            onPointerDown={arrows && pick(arrows, edge)}
            {...tip(edge.label)}
          >
            {shownEdgeLabel(edge.label)}
          </span>
        )
      })}
    </div>
  )
}

function PanelGraph({ graph, onAct }: Props) {
  const { graphChanges, widths, chipped } = useDrawn(graph)
  const frame = useRef<HTMLElement>(null)
  const [room, setRoom] = useState<number | null>(null)
  const laid = useMemo(
    () =>
      laidOut(
        graph.nodes.map((node) => node.id),
        chipped,
        widths,
        wrappedTo(room),
      ),
    [graph, chipped, widths, room],
  )
  const used = useMemo(() => changesIn(graph), [graph])
  const scale = room === null ? 1 : Math.min(1, room / Math.max(laid.width, 1))
  const [hovered, setHovered] = useState<string | null>(null)

  useLayoutEffect(() => {
    const held = frame.current
    if (!held) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setRoom(entry.contentRect.width)
    })
    observer.observe(held)
    return () => observer.disconnect()
  }, [])

  const node = (shown: GraphNode) => {
    const at = laid.at.get(shown.id)
    if (!at) return null
    const width = widths.get(shown.id) ?? NODE.w
    const style: CSSProperties = { left: at.x, top: at.y, width, height: NODE.h }
    const shape = shown.shape ?? null
    const className = nodeClass(shown, shape)
    const content = <NodeContent shown={shown} shape={shape} width={width} graphChanges={graphChanges} />
    const { action } = shown
    if (!action) {
      return (
        <div key={shown.id} className={className} style={style} {...tip(nodeTitle(shown))}>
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
        {...tip(nodeTitle(shown))}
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
        <GraphWorld
          laid={laid}
          chipped={chipped}
          hovered={hovered}
          style={{ width: laid.width, height: laid.height, transform: `scale(${scale})` }}
        >
          {graph.nodes.map(node)}
        </GraphWorld>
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

type Moving = { readonly id: string; readonly at: Point }

const sameAt = (shown: Point | null | undefined, at: Point) => shown != null && shown.x === at.x && shown.y === at.y

const without = (moves: ReadonlyMap<string, Point>, id: string) => new Map([...moves].filter(([each]) => each !== id))

function CanvasGraph({ graph, canvas }: { graph: Graph; canvas: OnCanvas }) {
  const { zoom, selected, onSelect, onMoved, onBox, edit } = canvas
  const figure = useRef<HTMLElement>(null)
  const [linking, setLinking] = useState<Linking | null>(null)
  const { graphChanges, widths, chipped } = useDrawn(graph)
  const [moving, setMoving] = useState<Moving | null>(null)
  const [pending, setPending] = useState<ReadonlyMap<string, Point>>(new Map())

  useEffect(() => {
    setPending((now) => {
      const kept = new Map([...now].filter(([id, at]) => !sameAt(graph.nodes.find((node) => node.id === id)?.at, at)))
      return kept.size === now.size ? now : kept
    })
  }, [graph])

  const laid = useMemo(
    () =>
      placedDiagram(
        graph.nodes.map((node) => ({
          id: node.id,
          at: moving?.id === node.id ? moving.at : (pending.get(node.id) ?? node.at),
        })),
        chipped,
        widths,
      ),
    [graph, chipped, widths, moving, pending],
  )

  const report = useEffectEvent(onBox)
  useLayoutEffect(() => report(laid.box), [laid.box])

  const press = (id: string) => (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0) return
    onSelect(id)
    const from = laid.at.get(id)
    if (!from || !onMoved) return
    drag(
      event.currentTarget,
      event,
      (by) => setMoving({ id, at: shiftedBy(from, by, zoom()) }),
      (by) => {
        setMoving(null)
        if (still(by)) return
        const at = shiftedBy(from, by, zoom())
        setPending((now) => new Map(now).set(id, at))
        onMoved(id, at).catch(() => setPending((now) => without(now, id)))
      },
      () => setMoving(null),
    )
  }

  const renameOnDouble = useEffectEvent((event: MouseEvent) => {
    const found = event.target instanceof Element ? elementAt(event.target) : null
    if (edit && found) edit.onRenaming("node" in found ? { node: found.node } : { arrow: found })
  })

  useEffect(() => {
    const held = figure.current
    if (!held) return
    const doubled = (event: MouseEvent) => renameOnDouble(event)
    held.addEventListener("dblclick", doubled)
    return () => held.removeEventListener("dblclick", doubled)
  }, [])

  const rects = useMemo(
    () =>
      new Map(
        graph.nodes.flatMap((shown) => {
          const at = laid.at.get(shown.id)
          return at ? [[shown.id, { ...at, w: widths.get(shown.id) ?? NODE.w, h: NODE.h }] as const] : []
        }),
      ),
    [graph, laid, widths],
  )

  const inGraph = (at: Point): Point => {
    const box = figure.current?.getBoundingClientRect()
    return box ? { x: (at.x - box.left) / zoom(), y: (at.y - box.top) / zoom() } : at
  }

  const dropped = (from: string, at: Point) => {
    if (!edit) return
    const target = shapeAt(rects, at, from)
    const made =
      target !== null
        ? edit.edits.connect({ from, to: target })
        : edit.edits.addShape("New shape", newShapeAt(at)).then((id) => {
            edit.onAdded(id)
            return edit.edits.connect({ from, to: id })
          })
    made.catch(edit.onProblem)
  }

  const pull = (from: string) => (start: Point) => (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0 || !edit) return
    event.stopPropagation()
    drag(
      event.currentTarget,
      event,
      (_by, at) => setLinking({ from, start, to: inGraph(at) }),
      (by, at) => {
        setLinking(null)
        if (!still(by)) dropped(from, inGraph(at))
      },
      () => setLinking(null),
    )
  }

  const node = (shown: GraphNode) => {
    const at = laid.at.get(shown.id)
    if (!at) return null
    const width = widths.get(shown.id) ?? NODE.w
    const shape = shown.shape ?? "rectangle"
    const marks = `${shown.id === selected ? " selected" : ""}${moving?.id === shown.id ? " moving" : ""}`
    return (
      <div
        key={shown.id}
        className={`${nodeClass(shown, shape)}${marks}`}
        style={{ left: at.x, top: at.y, width, height: NODE.h }}
        {...tip(nodeTitle(shown))}
        data-node={shown.id}
        onPointerDown={press(shown.id)}
      >
        <NodeContent shown={shown} shape={shape} width={width} graphChanges={graphChanges} />
      </div>
    )
  }

  const arrows: ArrowHandlers | undefined = edit && {
    picked: edit.arrow,
    onPick: edit.onArrow,
  }
  const picked = selected === null ? undefined : graph.nodes.find((shown) => shown.id === selected)
  const pickedRect = picked ? rects.get(picked.id) : undefined
  const pickedArrow = edit?.arrow ? chipped.find((edge) => sameLink(edge, edit.arrow)) : undefined
  const arrowAt = pickedArrow ? midOf(laid.paths.get(arrowKey(pickedArrow)) ?? "") : null
  const over = linking !== null && shapeAt(rects, linking.to, linking.from) !== null

  return (
    <figure ref={figure} className={`graph on-canvas ${graphChanges}`} aria-label={graph.label}>
      <GraphWorld
        laid={laid}
        chipped={chipped}
        hovered={null}
        hits
        arrows={arrows}
        style={{ width: laid.width, height: laid.height }}
      >
        {graph.nodes.map(node)}
        {edit && picked && pickedRect && !edit.renaming && (
          <>
            <Dots rect={pickedRect} onPress={pull(picked.id)} />
            <EditBar
              at={barAnchor(pickedRect)}
              label={`Edit ${picked.label}`}
              outline={{
                current: picked.shape ?? "rectangle",
                onPick: (shape) => edit.edits.reshape(picked.id, shape).catch(edit.onProblem),
              }}
              onLabel={() => edit.onRenaming({ node: picked.id })}
              onDelete={edit.onRemove}
            />
          </>
        )}
        {edit && pickedArrow && arrowAt && !edit.renaming && (
          <EditBar
            at={arrowBarAnchor(laid.labels.get(arrowKey(pickedArrow)), arrowAt)}
            beside
            label={`Edit the arrow from ${pickedArrow.from} to ${pickedArrow.to}`}
            onLabel={() => edit.onRenaming({ arrow: { from: pickedArrow.from, to: pickedArrow.to } })}
            onDelete={edit.onRemove}
          />
        )}
        {edit && linking && <LinkPreview linking={linking} over={over} />}
        {edit?.renaming && renamer(edit, edit.renaming)}
      </GraphWorld>
    </figure>
  )

  function renamer(editing: CanvasEditing, renaming: Renaming) {
    if ("node" in renaming) {
      const shown = graph.nodes.find((each) => each.id === renaming.node)
      const rect = rects.get(renaming.node)
      if (!shown || !rect) return null
      return (
        <Relabel
          initial={shown.label}
          placeholder="Shape label"
          at={rect}
          width={rect.w}
          height={rect.h}
          blank={false}
          onDone={(label) => {
            editing.onRenaming(null)
            editing.edits.relabel(renaming.node, label).catch(editing.onProblem)
          }}
          onCancel={() => editing.onRenaming(null)}
        />
      )
    }
    const found = chipped.find((edge) => sameLink(edge, renaming.arrow))
    const mid = midOf(laid.paths.get(arrowKey(renaming.arrow)) ?? "")
    if (!found || !mid) return null
    return (
      <Relabel
        initial={graph.edges.find((edge) => sameLink(edge, renaming.arrow))?.label ?? ""}
        placeholder="Arrow words"
        at={{ x: mid.x - ARROW_FIELD / 2, y: mid.y - ARROW_FIELD_H / 2 }}
        width={ARROW_FIELD}
        height={ARROW_FIELD_H}
        blank
        onDone={(label) => {
          editing.onRenaming(null)
          editing.edits.relabelArrow(renaming.arrow, label).catch(editing.onProblem)
        }}
        onCancel={() => editing.onRenaming(null)}
      />
    )
  }
}

const ARROW_FIELD = 140

const ARROW_FIELD_H = 30

export function GraphView({ graph, onAct, canvas }: Props) {
  return canvas ? <CanvasGraph graph={graph} canvas={canvas} /> : <PanelGraph graph={graph} onAct={onAct} />
}
