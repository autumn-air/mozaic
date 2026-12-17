import { useAtomValue } from "@effect/atom-react"
import { type PointerEvent, useEffect, useEffectEvent, useMemo, useRef, useState } from "react"
import type { Graph } from "../generated/mozaic_ui.ts"
import { aboutAtom, type OfferedPanel, sectionContentAtom } from "./atoms.ts"
import { moved, type Point, type Rect } from "./canvas.ts"
import type { Connection } from "./connection.ts"
import { useDescribesElements } from "./described.ts"
import { FRAME_PAD, framePart, graphIn, NAME_H, namePart } from "./diagram.ts"
import type { Link, Renaming } from "./diagramEdit.ts"
import { elementSelection } from "./diagramElement.ts"
import { editsOn } from "./diagramRequests.ts"
import { drag, still } from "./dragging.ts"
import { EmptyView } from "./EmptyView.tsx"
import { emptyOf } from "./empty.ts"
import { GraphView } from "./GraphView.tsx"
import { useHeld } from "./held.ts"
import { tip } from "./kit/tip.ts"
import { useCloses } from "./menu.ts"
import { NameField } from "./NameField.tsx"
import { Problem } from "./Problem.tsx"
import { panelTitle } from "./panelTypes.tsx"
import { answered } from "./requests.ts"

const NOTHING: Rect = { x: 0, y: 0, w: 0, h: 0 }

const ignored = () => {}

type Props = {
  connection: Connection
  stream: string
  offered: OfferedPanel
  rect: Rect
  layer: number
  zoom: () => number
  focused: boolean
  renaming: boolean
  typing?: string | undefined
  onTyped?: (() => void) | undefined
  onRenamed: (name: string | undefined) => void
  onFocus: () => void
  onPlacing: (rect: Rect) => void
  onPlaced: (rect: Rect) => void
  onBox: (box: Rect) => void
  onOpenTab: () => void
  onClose: () => void
}

const useGraph = (stream: string, { pkg, panel }: OfferedPanel): Graph | undefined => {
  const watched = useHeld(useAtomValue(sectionContentAtom(stream, `${pkg}/${panel.query}`)))
  return watched !== undefined && "value" in watched ? graphIn(watched.value) : undefined
}

export function BarePanel({
  connection,
  stream,
  offered,
  rect,
  layer,
  zoom,
  focused,
  renaming,
  typing,
  onTyped,
  onRenamed,
  onFocus,
  onPlacing,
  onPlaced,
  onBox,
  onOpenTab,
  onClose,
}: Props) {
  const title = panelTitle(offered.kind, useAtomValue(aboutAtom).get(stream))
  const graph = useGraph(stream, offered)
  const [box, setBox] = useState(NOTHING)
  const [selected, setSelected] = useState<string | null>(null)
  const [problem, setProblem] = useState<string>()
  const [arrow, setArrow] = useState<Link | null>(null)
  const [relabeling, setRelabeling] = useState<Renaming | null>(null)
  const edits = useMemo(() => editsOn(connection, stream), [connection, stream])
  const shown = focused ? selected : null
  const shownArrow = focused ? arrow : null
  const request = offered.panel.shapeMoved
  const handle = useRef<HTMLElement>(null)
  const openTab = useEffectEvent(onOpenTab)
  useDescribesElements(stream, (element) =>
    graph ? elementSelection(stream, offered.pkg, graph, title, element) : null,
  )

  useEffect(() => {
    const held = handle.current
    if (!held) return
    const opens = (event: MouseEvent) => {
      if (!(event.target instanceof Element && event.target.closest("input"))) openTab()
    }
    held.addEventListener("dblclick", opens)
    return () => held.removeEventListener("dblclick", opens)
  }, [])

  useCloses(() => {
    if (focused) onClose()
    return focused
  })

  const failed = (error: unknown) => setProblem(error instanceof Error ? error.message : String(error))

  const removeShown = () => {
    const [nodes, arrows] = [shown === null ? [] : [shown], shownArrow === null ? [] : [shownArrow]]
    if (nodes.length + arrows.length === 0) return
    setSelected(null)
    setArrow(null)
    setRelabeling(null)
    edits.remove(nodes, arrows).then(() => setProblem(undefined), failed)
  }

  const held = shown !== null || shownArrow !== null
  useEffect(() => {
    if (!held) return
    const keys = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return
      if (event.key === "Escape") {
        setSelected(null)
        setArrow(null)
        return
      }
      const typing = event.target instanceof Element && event.target.closest("input, textarea, [contenteditable]")
      if ((event.key === "Delete" || event.key === "Backspace") && !typing && relabeling === null) {
        event.preventDefault()
        removeShown()
      }
    }
    window.addEventListener("keydown", keys)
    return () => window.removeEventListener("keydown", keys)
  })

  const boxed = (next: Rect) => {
    setBox(next)
    onBox(next)
  }

  const select = (node: string) => {
    onFocus()
    setArrow(null)
    setSelected(node)
  }

  const pickArrow = (link: Link) => {
    onFocus()
    setSelected(null)
    setArrow(link)
  }

  const added = (id: string) => {
    setArrow(null)
    setSelected(id)
    setRelabeling({ node: id })
  }

  const typeInto = useEffectEvent((id: string) => {
    onFocus()
    added(id)
    onTyped?.()
  })

  useEffect(() => {
    if (typing !== undefined) typeInto(typing)
  }, [typing])

  const moveShape = (node: string, at: Point) =>
    request === null
      ? Promise.resolve()
      : answered({ connection, stream }, `${offered.pkg}/${request}`, JSON.stringify({ node, x: at.x, y: at.y })).then(
          () => setProblem(undefined),
          (error: unknown) => {
            setProblem(error instanceof Error ? error.message : String(error))
            throw error
          },
        )

  const moveAll = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0 || renaming) return
    onFocus()
    setSelected(null)
    setArrow(null)
    const from = rect
    let latest = { x: 0, y: 0 }
    drag(
      event.currentTarget,
      event,
      (by) => {
        latest = by
        onPlacing(moved(from, by, zoom()))
      },
      (by) => {
        if (!still(by)) onPlaced(moved(from, by, zoom()))
      },
      () => {
        if (!still(latest)) onPlaced(moved(from, latest, zoom()))
      },
    )
  }

  const name = namePart(box)
  const frame = framePart(box)
  return (
    <section
      className={`diagram${focused ? " focused" : ""}`}
      aria-label={title}
      data-panel={stream}
      style={{ left: rect.x, top: rect.y, zIndex: layer }}
    >
      <div
        className="diagram-frame"
        aria-hidden="true"
        style={{ left: frame.x, top: frame.y, width: frame.w, height: frame.h }}
      />
      <header
        className="diagram-name"
        {...tip("Drag to move the diagram")}
        style={{ left: name.x, top: name.y, height: NAME_H }}
        ref={handle}
        onPointerDown={moveAll}
      >
        {renaming ? (
          <NameField
            initial={title}
            placeholder="Diagram name"
            onDone={onRenamed}
            onCancel={() => onRenamed(undefined)}
          />
        ) : (
          title
        )}
      </header>
      <div className="diagram-body" style={{ left: FRAME_PAD, top: NAME_H + FRAME_PAD }}>
        {graph ? (
          <GraphView
            graph={graph}
            onAct={ignored}
            canvas={{
              zoom,
              selected: shown,
              onSelect: select,
              onMoved: request === null ? undefined : moveShape,
              onBox: boxed,
              edit: {
                edits,
                arrow: shownArrow,
                renaming: relabeling,
                onArrow: pickArrow,
                onRenaming: setRelabeling,
                onAdded: added,
                onRemove: removeShown,
                onProblem: failed,
              },
            }}
          />
        ) : (
          <EmptyView empty={emptyOf("Nothing drawn yet")} />
        )}
      </div>
      {problem && (
        <div className="diagram-problem" style={{ left: frame.x, top: frame.y + frame.h }}>
          <Problem text={problem} />
        </div>
      )}
    </section>
  )
}
