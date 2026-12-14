import { type ReactNode, useRef, useState } from "react"
import type { SectionHeading } from "../generated/mozaic_ui.ts"
import { Dropdown } from "./Dropdown.tsx"
import { useGroupFolds } from "./GroupHead.tsx"
import { groupFolds } from "./groupFolds.ts"
import { type Acting, FittedActions, type Placed } from "./KitPage.tsx"
import { leftOut, startsClosed, yields } from "./narrow.ts"
import { type Chose, useChosen } from "./settled.ts"
import { usePanelNarrow } from "./usePanelNarrow.ts"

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
  const { title, count, sort, actions, priority } = section
  const held = useRef<HTMLDivElement>(null)
  const narrow = usePanelNarrow(held, yields(priority))
  const [opened, setOpened] = useState<boolean | null>(null)
  const remembering = section.remember === true
  const folds = useGroupFolds(groupFolds, fitted.pkg)
  const closed =
    opened !== null
      ? !opened
      : remembering && folds.closed(title)
        ? true
        : startsClosed(section.closed, priority, narrow)
  const fold = () => {
    setOpened(closed)
    if (remembering) groupFolds.remember(fitted.pkg, { folds: { [title]: !closed } })
  }
  const named = (
    <span className="kit-section-label">
      <span className="kit-section-title">{title}</span>
      {count !== null && <span className="kit-section-count">{count}</span>}
    </span>
  )
  return (
    <>
      <div ref={held} className="kit-section" data-priority={priority ?? undefined}>
        <h3 className={`kit-section-head ${role}`}>
          {folded ? (
            <button type="button" className="kit-section-toggle" aria-expanded={!closed} onClick={fold}>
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
      {!closed && !leftOut(priority, narrow) && children}
    </>
  )
}
