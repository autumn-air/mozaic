import { type ReactNode, useState } from "react"
import type { SectionHeading } from "../generated/mozaic_ui.ts"
import { Dropdown } from "./Dropdown.tsx"
import { type Acting, FittedActions, type Placed } from "./KitPage.tsx"
import { type Chose, useChosen } from "./settled.ts"

function SortView({ sort, onChoose }: { sort: NonNullable<SectionHeading["sort"]>; onChoose: Chose }) {
  const [chosen, choose] = useChosen(sort.chosen, onChoose)
  const picked = sort.options.find(({ value }) => value === chosen)
  return (
    <Dropdown
      label={sort.label}
      current={chosen}
      choices={sort.options.map(({ value, label }) => ({ value, name: label, description: null, group: null }))}
      emphasis="secondary"
      onChoose={choose}
    >
      {picked?.label ?? chosen}
    </Dropdown>
  )
}

type Props = Acting &
  Placed & {
    section: SectionHeading
    role: string
    folded: boolean
    onChoose: Chose
    children: readonly ReactNode[]
  }

export function SectionView({ section, role, folded, onChoose, children, ...fitted }: Props) {
  const { title, count, sort, actions } = section
  const [closed, setClosed] = useState(section.closed === true)
  const named = (
    <>
      <span className="kit-section-title">{title}</span>
      {count !== null && <span className="kit-section-count">{count}</span>}
    </>
  )
  return (
    <>
      <div className="kit-section">
        <h3 className={`kit-section-head ${role}`}>
          {folded ? (
            <button
              type="button"
              className="kit-section-toggle"
              aria-expanded={!closed}
              onClick={() => setClosed(!closed)}
            >
              <span className="kit-section-caret" aria-hidden="true">
                {closed ? "▸" : "▾"}
              </span>
              {named}
            </button>
          ) : (
            named
          )}
        </h3>
        <span className="grow" />
        {sort !== null && <SortView sort={sort} onChoose={onChoose} />}
        <FittedActions className="kit-section-actions" primary={null} actions={actions} {...fitted} />
      </div>
      {!closed && children}
    </>
  )
}
