import { type ReactNode, useRef } from "react"
import type { HeadingCheck, SectionHeading, Sent } from "../generated/mozaic_ui.ts"
import { Dropdown } from "./Dropdown.tsx"
import { useFoldChoices } from "./foldChoices.ts"
import { useGroupFolds } from "./GroupHead.tsx"
import { groupFolds } from "./groupFolds.ts"
import { type Acting, FittedActions, type Placed } from "./KitPage.tsx"
import { leftOut, startsClosed, yields } from "./narrow.ts"
import { kept } from "./panelsKept.ts"
import { Renamable, type Renaming } from "./Renamable.tsx"
import { SelectButton } from "./SelectButton.tsx"
import { sectionKey } from "./section.ts"
import { type Chose, useChosen, useSettled } from "./settled.ts"
import { usePanelNarrow } from "./usePanelNarrow.ts"
import type { Selecting } from "./useSelecting.ts"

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

function CheckView({
  check,
  title,
  onCheck,
}: {
  check: HeadingCheck
  title: string
  onCheck: (sent: Sent) => unknown
}) {
  const [checked, setChecked] = useSettled(check.checked)
  const flip = () => {
    const sent = onCheck(check.sent)
    if (!(sent instanceof Promise)) return
    setChecked(!checked)
    sent.then((worked) => {
      if (worked === false) setChecked(check.checked)
    })
  }
  return (
    <input
      type="checkbox"
      className="kit-heading-check"
      checked={checked}
      aria-label={check.label ?? title}
      onChange={flip}
    />
  )
}

type Props = Acting &
  Placed & {
    section: SectionHeading
    occurrence?: number
    role: string
    folded: boolean
    onChoose: Chose
    onCheck?: (sent: Sent) => unknown
    onRename?: Renaming
    selecting?: Selecting | undefined
    children: readonly ReactNode[]
  }

export function SectionView({
  section,
  occurrence = 0,
  role,
  folded,
  onChoose,
  onCheck,
  onRename,
  selecting,
  children,
  ...fitted
}: Props) {
  const { title, count, sort, actions, priority } = section
  const held = useRef<HTMLDivElement>(null)
  const narrow = usePanelNarrow(held, yields(priority))
  const chosen = useFoldChoices(kept, fitted.stream)
  const key = sectionKey(title, occurrence)
  const choice = chosen.chosen(key)
  const remembering = section.remember === true
  const folds = useGroupFolds(groupFolds, fitted.pkg)
  const closed =
    choice !== undefined
      ? !choice
      : remembering && folds.closed(title)
        ? true
        : startsClosed(section.closed, priority, narrow)
  const fold = () => {
    chosen.choose(key, closed)
    if (remembering) groupFolds.remember(fitted.pkg, { folds: { [title]: !closed } })
  }
  const named = (
    <span className="kit-section-label">
      <span className="kit-section-title">{title}</span>
      {count !== null && <span className="kit-section-count">{count}</span>}
    </span>
  )
  const ends = (
    <>
      {sort !== null && <SortView sort={sort} onChoose={onChoose} />}
      <FittedActions className="kit-section-actions" primary={null} actions={actions} {...fitted} />
    </>
  )
  return (
    <>
      <div ref={held} className="kit-section" data-priority={priority ?? undefined}>
        {section.check !== null && onCheck !== undefined && (
          <CheckView check={section.check} title={title} onCheck={onCheck} />
        )}
        <Renamable
          asked={onRename === undefined ? null : section.rename}
          title={title}
          onRename={onRename ?? (() => {})}
        >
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
        </Renamable>
        {selecting === undefined ? (
          <>
            <span className="grow" />
            {ends}
          </>
        ) : (
          <span className="kit-section-end">
            {ends}
            <SelectButton selecting={selecting} />
          </span>
        )}
      </div>
      {!closed && !leftOut(priority, narrow) && children}
    </>
  )
}
