import { RegistryContext, useAtomValue } from "@effect/atom-react"
import { useContext, useRef, useState } from "react"
import { ranAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { CardForm } from "./FormView.tsx"
import { useAnchored } from "./fitted.ts"
import { Button } from "./kit/Button.tsx"
import { Skeleton } from "./kit/Skeleton.tsx"
import { tip } from "./kit/tip.ts"
import { Overlay } from "./Overlay.tsx"
import { Problem } from "./Problem.tsx"
import { panelType } from "./panelTypes.tsx"
import { peekFrame, peekShownIn } from "./peek.ts"
import { failure } from "./requests.ts"
import { headingOf, headingText } from "./selections.ts"
import { endPanelSheet, keepPeek, type PanelSheet, panelSheetAtom } from "./sheets.ts"

type CardProps = { connection: Connection; shown: PanelSheet; onDismiss: () => void }

const frameOf = ({ left, top, width, height }: DOMRect) => ({ left, top, width, height })

const peekArea = () => {
  const area = document.querySelector(".workspace-body") ?? document.querySelector(".workspace")
  return area ? frameOf(area.getBoundingClientRect()) : { left: 0, top: 0, width: innerWidth, height: innerHeight }
}

const frameOver = (panel: string | null) => {
  const origin = panel === null ? null : document.querySelector(`[data-panel="${CSS.escape(panel)}"]`)
  const box = origin?.getBoundingClientRect()
  return peekFrame(box ? frameOf(box) : null, peekArea())
}

function PanelCard({ connection, shown, onDismiss }: CardProps) {
  const held = useRef<HTMLElement>(null)
  const registry = useContext(RegistryContext)
  const [kept, setKept] = useState<string>()
  const [frame] = useState(() => (shown.peek ? frameOver(shown.beside) : null))
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const ran = useAtomValue(ranAtom)
  const anchored = shown.beside !== null && ran?.selection.panel === shown.beside ? ran : null
  const style = useAnchored(held, anchored?.anchor ?? null)
  const heading = anchored === null ? null : headingOf(anchored.selection)
  const title = shown.peek?.title ?? shown.offered.panel.title
  const type = panelType(shown.offered.kind)

  const keep = () => keepPeek(registry, shown).catch((error: unknown) => setKept(failure(error)))

  return (
    <Overlay layer="popover" away="none" onDismiss={onDismiss}>
      <section
        ref={held}
        className={shown.peek ? "panel-card peek" : anchored === null ? "panel-card docked" : "panel-card"}
        role="dialog"
        aria-label={title}
        data-panel={shown.panel ?? undefined}
        style={frame ? { ...frame } : style}
      >
        <header className="panel-card-head">
          <b>{title}</b>
          <span className="grow" />
          <span ref={setSlot} className="panel-card-slot" />
          {shown.peek && shown.panel && (
            <Button size="small" onClick={() => void keep()}>
              Open as panel
            </Button>
          )}
          <button type="button" className="tp-close" aria-label="Dismiss" {...tip("Dismiss (Esc)")} onClick={onDismiss}>
            ×
          </button>
        </header>
        {shown.panel ? (
          <CardForm.Provider value={{ slot, named: heading === null ? null : headingText(heading) }}>
            <div className="panel-card-body">
              <type.Body connection={connection} panel={shown.panel} kind={shown.offered.kind} focused={true} />
            </div>
          </CardForm.Provider>
        ) : (
          !shown.problem && <Skeleton label="Starting…" rows={2} />
        )}
        {(shown.problem ?? kept) && <Problem text={shown.problem ?? kept ?? ""} className="panel-card-note" inline />}
      </section>
    </Overlay>
  )
}

export function PanelSheetHost({ connection, workspace }: { connection: Connection; workspace: string | null }) {
  const shown = useAtomValue(panelSheetAtom)
  const registry = useContext(RegistryContext)
  if (shown === null || !peekShownIn(shown.peek, workspace)) return null
  return (
    <PanelCard
      key={shown.panel ?? "starting"}
      connection={connection}
      shown={shown}
      onDismiss={() => endPanelSheet(connection, registry)}
    />
  )
}
