import { useEffect, useRef } from "react"
import type { MenuGroup } from "../generated/mozaic_ui.ts"
import { type MenuRow, sectioned } from "./skillMenu.ts"

type Props = {
  groups: readonly MenuGroup[]
  active: number
  label: string
  onPick: (row: MenuRow) => void
}

export const optionId = (at: number) => `skill-menu-${at}`

export const MENU_ID = "skill-menu"

export function SkillMenu({ groups, active, label, onPick }: Props) {
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    box.current?.querySelector(`#${optionId(active)}`)?.scrollIntoView({ block: "nearest" })
  }, [active])
  return (
    <div className="skill-menu" id={MENU_ID} role="listbox" aria-label={label} ref={box}>
      <div className="skill-menu-list">
        {sectioned(groups).map(({ group, rows }) => (
          <div key={group.title} className="skill-group">
            <div className="skill-group-head" aria-hidden="true">
              <b>{group.title}</b>
              {group.detail !== null && <span> · {group.detail}</span>}
            </div>
            {rows.map((row) => (
              <div
                key={row.entry.name}
                id={optionId(row.at)}
                role="option"
                aria-label={`${row.entry.name} ${row.entry.hint ?? ""}, ${row.entry.description}, ${group.title}`}
                aria-selected={row.at === active}
                tabIndex={-1}
                className="skill-row"
                onMouseDown={(event) => {
                  event.preventDefault()
                  onPick(row)
                }}
              >
                <code className="skill-name">{row.entry.name}</code>
                {row.entry.hint !== null && <span className="skill-hint">{row.entry.hint}</span>}
                <span className="skill-about">{row.entry.description}</span>
              </div>
            ))}
          </div>
        ))}
      </div>
      <div className="skill-keys" aria-hidden="true">
        <kbd>↑↓</kbd> pick · <kbd>⇥</kbd> or <kbd>↩</kbd> puts it in the field · <kbd>Esc</kbd>
      </div>
    </div>
  )
}
