import { RegistryContext, useAtomValue } from "@effect/atom-react"
import { useContext, useRef, useState } from "react"
import { ranAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { CardForm } from "./FormView.tsx"
import { useAnchored } from "./fitted.ts"
import { Skeleton } from "./kit/Skeleton.tsx"
import { tip } from "./kit/tip.ts"
import { Overlay } from "./Overlay.tsx"
import { Problem } from "./Problem.tsx"
import { panelType } from "./panelTypes.tsx"
import { headingOf, headingText } from "./selections.ts"
import { endPanelSheet, type PanelSheet, panelSheetAtom } from "./sheets.ts"

type CardProps = { connection: Connection; shown: PanelSheet; onDismiss: () => void }

function PanelCard({ connection, shown, onDismiss }: CardProps) {
  const held = useRef<HTMLElement>(null)
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const ran = useAtomValue(ranAtom)
  const anchored = shown.beside !== null && ran?.selection.panel === shown.beside ? ran : null
  const style = useAnchored(held, anchored?.anchor ?? null)
  const heading = anchored === null ? null : headingOf(anchored.selection)
  const { title } = shown.offered.panel
  const type = panelType(shown.offered.kind)

  return (
    <Overlay layer="popover" away="none" onDismiss={onDismiss}>
      <section
        ref={held}
        className={anchored === null ? "panel-card docked" : "panel-card"}
        role="dialog"
        aria-label={title}
        data-panel={shown.panel ?? undefined}
        style={style}
      >
        <header className="panel-card-head">
          <b>{title}</b>
          <span className="grow" />
          <span ref={setSlot} className="panel-card-slot" />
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
        {shown.problem && <Problem text={shown.problem} className="panel-card-note" />}
      </section>
    </Overlay>
  )
}

export function PanelSheetHost({ connection }: { connection: Connection }) {
  const shown = useAtomValue(panelSheetAtom)
  const registry = useContext(RegistryContext)
  if (shown === null) return null
  return (
    <PanelCard
      key={shown.panel ?? "starting"}
      connection={connection}
      shown={shown}
      onDismiss={() => endPanelSheet(connection, registry)}
    />
  )
}
