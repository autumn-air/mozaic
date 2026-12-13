import { useAtomValue } from "@effect/atom-react"
import { useId, useRef, useState } from "react"
import type { Popover } from "../generated/mozaic_ui.ts"
import { sectionContentAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { useAnchored } from "./fitted.ts"
import { useTakesFocus } from "./focus.ts"
import { useHeld } from "./held.ts"
import { KitBlocks } from "./KitBlocks.tsx"
import { tip } from "./kit/tip.ts"
import { Overlay } from "./Overlay.tsx"
import { keyedMarks, RunMark } from "./RunMark.tsx"

const WIDTH = 520
const EDGE = 8

type Props = {
  connection: Connection
  stream: string
  pkg: string
  popover: Popover
  tone?: string | null
}

const widthFor = () => Math.min(WIDTH, innerWidth - 2 * EDGE)

export function PopoverBlock({ connection, stream, pkg, popover, tone }: Props) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const id = useId()
  const toggle = () => setAnchor(anchor ? null : (trigger.current?.getBoundingClientRect() ?? null))
  const title = [popover.label, popover.detail].filter((part) => part !== null).join(": ")
  return (
    <span className="kit-popover">
      <button
        ref={trigger}
        type="button"
        className={tone ? `segment run-chip ${tone}` : "segment run-chip"}
        aria-haspopup="dialog"
        aria-expanded={anchor !== null}
        aria-label={title || undefined}
        {...tip(title || undefined)}
        data-popover-trigger={id}
        onMouseDown={(event) => event.preventDefault()}
        onClick={toggle}
      >
        {popover.marks.length > 0 && (
          <span className="run-marks" aria-hidden="true">
            {keyedMarks(popover.marks).map(({ key, state }) => (
              <RunMark key={key} state={state} />
            ))}
          </span>
        )}
        <span>{popover.text}</span>
        <span aria-hidden="true">▾</span>
      </button>
      {anchor && (
        <PopoverBox
          connection={connection}
          stream={stream}
          pkg={pkg}
          popover={popover}
          anchor={anchor}
          keeps={`[data-popover-trigger="${CSS.escape(id)}"]`}
          onClose={() => setAnchor(null)}
        />
      )}
    </span>
  )
}

type BoxProps = Props & { anchor: DOMRect; keeps: string; onClose: () => void }

export function PopoverBox({ connection, stream, pkg, popover, anchor, keeps, onClose }: BoxProps) {
  const box = useRef<HTMLDivElement>(null)
  const width = widthFor()
  const placed = useAnchored(box, { left: anchor.right - width, top: anchor.top, bottom: anchor.bottom })
  const watched = useHeld(useAtomValue(sectionContentAtom(stream, `${pkg}/${popover.query}`)))
  const blocks = watched && "value" in watched ? watched.value : []
  useTakesFocus(box)
  return (
    <Overlay layer="popover" onDismiss={onClose} keeps={keeps}>
      <div
        ref={box}
        className="kit-popover-box"
        role="dialog"
        aria-label={popover.label ?? popover.text}
        style={{ ...placed, width }}
      >
        <div className="kit-popover-head">
          {popover.label && <b>{popover.label}</b>}
          {popover.detail && <span className="hint">{popover.detail}</span>}
        </div>
        {blocks.length > 0 && (
          <KitBlocks connection={connection} stream={stream} pkg={pkg} blocks={blocks} className="kit-popover-body" />
        )}
      </div>
    </Overlay>
  )
}
