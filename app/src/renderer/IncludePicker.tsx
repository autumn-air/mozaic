import { useAtomValue } from "@effect/atom-react"
import { type CSSProperties, useEffect, useRef, useState } from "react"
import type { Workspace } from "../generated/mozaic_workspace.ts"
import { aboutAtom, workspaceColorsAtom } from "./atoms.ts"
import { useAway } from "./away.ts"
import type { Point } from "./canvas.ts"
import { tip } from "./kit/tip.ts"
import { panelType, TypeTag } from "./panelTypes.tsx"
import { type About, includable, type Pooled } from "./pool.ts"

export const PICKER = { w: 340, h: 420 }

const UNKNOWN: About = { cwd: null, key: null, name: null }

export type Making = { readonly kind: string; readonly label: string; readonly make: () => void }

type Props = {
  workspaces: readonly Workspace[]
  here: Workspace
  at: Point
  making?: Making
  onPick: (panel: Pooled) => void
  onClose: () => void
}

export function IncludePicker({ workspaces, here, at, making, onPick, onClose }: Props) {
  const abouts = useAtomValue(aboutAtom)
  const [query, setQuery] = useState("")
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set())
  const box = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLInputElement>(null)
  useAway(box, onClose)

  useEffect(() => {
    field.current?.focus({ preventScroll: true })
    const held = box.current
    const keep = (event: WheelEvent) => event.stopPropagation()
    held?.addEventListener("wheel", keep)
    return () => held?.removeEventListener("wheel", keep)
  }, [])

  const title = ({ panel, kind }: Pooled) => panelType(kind).title(abouts.get(panel) ?? UNKNOWN, kind)
  const where = ({ panel }: Pooled) => {
    const about = abouts.get(panel)
    return about?.key ?? about?.cwd
  }
  const wanted = query.trim().toLowerCase()
  const { shared, byWorkspace } = includable(
    workspaces,
    here.workspace,
    (each) => (!making || each.kind === making.kind) && title(each).toLowerCase().includes(wanted),
  )
  const first = shared[0] ?? byWorkspace[0]?.panels[0]

  const toggle = (workspace: string) =>
    setOpen((before) => {
      const after = new Set(before)
      if (!after.delete(workspace)) after.add(workspace)
      return after
    })

  const row = (each: Pooled, owners: boolean) => (
    <button
      key={each.panel}
      type="button"
      className="include-row"
      {...tip(where(each) ?? undefined)}
      onClick={() => onPick(each)}
    >
      <TypeTag kind={each.kind} />
      <span className="include-name">{title(each)}</span>
      {owners && (
        <span className="include-owners">
          {each.owners.map((owner) => (
            <span key={owner.workspace} className="include-owner">
              <Glyph workspace={owner} />
              {owner.name}
            </span>
          ))}
        </span>
      )}
    </button>
  )

  return (
    <div
      ref={box}
      className="include-picker"
      role="dialog"
      aria-label={making ? `${making.label}, or include one` : `Include a panel in ${here.name}`}
      style={{ left: at.x, top: at.y, width: PICKER.w, maxHeight: PICKER.h }}
    >
      <div className="include-head">
        <b>{making ? `${making.label}, or include one` : `Include a panel in ${here.name}`}</b>
        <input
          ref={field}
          className="include-search"
          aria-label="Search panels"
          placeholder="Search panels"
          value={query}
          onChange={(event) => setQuery(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === "Escape") onClose()
            if (event.key === "Enter" && first) onPick(first)
          }}
        />
      </div>
      <div className="include-body">
        {making && (
          <button type="button" className="include-new" onClick={making.make}>
            + {making.label}
          </button>
        )}
        {shared.length > 0 && <h3 className="slot-title">Shared</h3>}
        {shared.map((each) => row(each, true))}
        {byWorkspace.length > 0 && <h3 className="slot-title">By workspace</h3>}
        {byWorkspace.map(({ workspace, panels }) => {
          const shown = wanted !== "" || open.has(workspace.workspace)
          return (
            <div key={workspace.workspace} className="include-tier">
              <button
                type="button"
                className="include-tier-head"
                aria-expanded={shown}
                onClick={() => toggle(workspace.workspace)}
              >
                <span className="include-caret" aria-hidden="true">
                  ▾
                </span>
                <Glyph workspace={workspace} />
                <b>{workspace.name}</b>
                <span className="hint">{panels.length}</span>
              </button>
              {shown && panels.map((each) => row(each, false))}
            </div>
          )
        })}
        {!first && <p className="hint">{wanted ? "No panels match." : "Every panel is already here."}</p>}
      </div>
    </div>
  )
}

function Glyph({ workspace }: { workspace: Workspace }) {
  const color = useAtomValue(workspaceColorsAtom).get(workspace.workspace)
  return (
    <span className="glyph mini" aria-hidden="true" style={{ "--c": `var(--${color})` } as CSSProperties}>
      {workspace.glyph}
    </span>
  )
}
