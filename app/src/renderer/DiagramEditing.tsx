import { type PointerEvent, useState } from "react"
import type { NodeShape } from "../generated/mozaic_ui.ts"
import type { Point, Rect } from "./canvas.ts"
import { barAnchor, dotsOf, type Linking, newShapeAt, SHAPES, shapeWords } from "./diagramEdit.ts"
import { NODE } from "./graph.ts"
import { outlines } from "./graphShapes.ts"
import { NameField } from "./NameField.tsx"

const stop = (event: PointerEvent<HTMLElement>) => event.stopPropagation()

const THUMB = 44

function Thumb({ shape }: { shape: NodeShape }) {
  const [outer, ...inner] = outlines(shape, THUMB)
  return (
    <svg width={THUMB} height={NODE.h} viewBox={`0 0 ${THUMB} ${NODE.h}`} aria-hidden="true">
      <path className="graph-shape-fill" d={outer} />
      {inner.map((d) => (
        <path key={d} className="graph-shape-line" d={d} />
      ))}
    </svg>
  )
}

type BarProps = {
  at: Point
  label: string
  beside?: boolean
  outline?: { readonly current: NodeShape; readonly onPick: (shape: NodeShape) => void }
  onLabel: () => void
  onDelete: () => void
}

export function EditBar({ at, label, beside = false, outline, onLabel, onDelete }: BarProps) {
  const [choosing, setChoosing] = useState(false)
  return (
    <div className={`diagram-bar${beside ? " beside" : ""}`} style={{ left: at.x, top: at.y }} onPointerDown={stop}>
      <div role="toolbar" aria-label={label} className="diagram-bar-buttons">
        {outline && (
          <button type="button" aria-expanded={choosing} onClick={() => setChoosing(!choosing)}>
            Outline
          </button>
        )}
        <button type="button" onClick={onLabel}>
          Label
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          Delete
        </button>
      </div>
      {outline && choosing && (
        <fieldset aria-label="Outlines" className="diagram-outlines">
          {SHAPES.map((shape) => (
            <button
              key={shape}
              type="button"
              aria-label={shapeWords(shape)}
              aria-pressed={shape === outline.current}
              onClick={() => {
                setChoosing(false)
                outline.onPick(shape)
              }}
            >
              <Thumb shape={shape} />
            </button>
          ))}
        </fieldset>
      )}
    </div>
  )
}

type DotsProps = { rect: Rect; onPress: (start: Point) => (event: PointerEvent<HTMLElement>) => void }

export function Dots({ rect, onPress }: DotsProps) {
  return (
    <>
      {dotsOf(rect).map(({ side, at }) => (
        <span
          key={side}
          className="diagram-dot"
          data-dot={side}
          style={{ left: at.x, top: at.y }}
          onPointerDown={onPress(at)}
        />
      ))}
    </>
  )
}

export function LinkPreview({ linking, over }: { linking: Linking; over: boolean }) {
  const ghost = newShapeAt(linking.to)
  return (
    <>
      <svg className="diagram-link" width={1} height={1} aria-hidden="true">
        <line x1={linking.start.x} y1={linking.start.y} x2={linking.to.x} y2={linking.to.y} />
      </svg>
      {!over && (
        <div className="diagram-ghost" style={{ left: ghost.x, top: ghost.y, width: NODE.w, height: NODE.h }} />
      )}
    </>
  )
}

type RelabelProps = {
  initial: string
  placeholder: string
  at: Point
  width: number
  height: number
  blank: boolean
  onDone: (label: string) => void
  onCancel: () => void
}

export function Relabel({ initial, placeholder, at, width, height, blank, onDone, onCancel }: RelabelProps) {
  return (
    <div className="diagram-relabel" style={{ left: at.x, top: at.y, width, height }} onPointerDown={stop}>
      <NameField
        initial={initial}
        placeholder={placeholder}
        className="diagram-relabel-field"
        blank={blank}
        onDone={onDone}
        onCancel={onCancel}
      />
    </div>
  )
}
