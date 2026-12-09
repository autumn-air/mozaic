import { type MouseEvent, type ReactNode, useId, useRef, useState } from "react"
import { Button, type Emphasis } from "./kit/Button.tsx"
import { MenuBox } from "./MenuBox.tsx"
import { type Folds, foldsOf, grouped } from "./options.ts"

export type DropdownChoice = {
  readonly value: string
  readonly name: string
  readonly description: string | null
  readonly group: string | null
  readonly fold?: Folds
}

type Props = {
  label: string
  current: string | readonly string[]
  choices: readonly DropdownChoice[]
  title?: string
  name?: string
  emphasis?: Emphasis | null
  className?: string
  onOpen?: () => void
  children: ReactNode
  onChoose: (value: string) => void
}

export function Dropdown({
  label,
  current,
  choices,
  title,
  name,
  emphasis = "quiet",
  className,
  children,
  onChoose,
  onOpen,
}: Props) {
  const [anchor, setAnchor] = useState<DOMRect | null>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const id = useId()

  const toggle = () => {
    if (!anchor) onOpen?.()
    setAnchor(anchor ? null : (trigger.current?.getBoundingClientRect() ?? null))
  }

  const choose = (value: string) => {
    if (Array.isArray(current)) return onChoose(value)
    setAnchor(null)
    if (value !== current) onChoose(value)
  }

  const triggered = {
    "aria-haspopup": "menu",
    "aria-expanded": anchor !== null,
    "aria-label": name,
    title,
    "data-menu-trigger": id,
    onMouseDown: (event: MouseEvent) => event.preventDefault(),
    onClick: toggle,
  } as const
  const shown = (
    <>
      {name === undefined && <span className="sr-only">{label}: </span>}
      {children}
      <span aria-hidden="true">▾</span>
    </>
  )

  return (
    <>
      {emphasis === null ? (
        <button ref={trigger} type="button" className={className} {...triggered}>
          {shown}
        </button>
      ) : (
        <Button ref={trigger} emphasis={emphasis} size="small" className={className} {...triggered}>
          {shown}
        </Button>
      )}
      {anchor && (
        <MenuBox
          label={label}
          className="option-menu floating-menu"
          placed={{ below: anchor }}
          keeps={`[data-menu-trigger="${CSS.escape(id)}"]`}
          onClose={() => setAnchor(null)}
        >
          <Choices current={current} choices={choices} onChoose={choose} />
        </MenuBox>
      )}
    </>
  )
}

type ChoicesProps = {
  current: string | readonly string[]
  choices: readonly DropdownChoice[]
  onChoose: (value: string) => void
}

function Choices({ current, choices, onChoose }: ChoicesProps) {
  const many = Array.isArray(current)
  const checked = (value: string) => (Array.isArray(current) ? current.includes(value) : value === current)
  const picking = choices.some(({ value }) => checked(value))
  const runs = grouped(choices)
  const [shut, setShut] = useState<ReadonlySet<string>>(
    () => new Set(runs.flatMap(({ group, choices: each }) => (group && foldsOf(each)?.closed ? [group] : []))),
  )
  const toggled = (group: string) =>
    setShut((held) => {
      const next = new Set(held)
      if (!next.delete(group)) next.add(group)
      return next
    })
  return runs.map((run) => {
    const folds = run.group !== null && foldsOf(run.choices) !== undefined
    const closed = run.group !== null && folds && shut.has(run.group)
    return (
      <fieldset key={run.group ?? ""} className="option-run">
        {run.group &&
          (folds ? (
            <legend className="option-group">
              <button
                type="button"
                className="option-fold"
                aria-expanded={!closed}
                onClick={() => toggled(run.group as string)}
              >
                <span aria-hidden="true">{closed ? "▸" : "▾"}</span> {run.group}
                <span className="option-fold-count">{run.choices.length}</span>
              </button>
            </legend>
          ) : (
            <legend className="option-group">{run.group}</legend>
          ))}
        {!closed &&
          run.choices.map((choice) => {
            const shared = {
              type: "button" as const,
              className: "option-choice",
              title: choice.description ?? undefined,
              onClick: () => onChoose(choice.value),
            }
            const named = (
              <>
                <span className="option-name">{choice.name}</span>
                {choice.description && <span className="option-description">{choice.description}</span>}
              </>
            )
            return many ? (
              <button key={choice.value} {...shared} role="menuitemcheckbox" aria-checked={checked(choice.value)}>
                {named}
              </button>
            ) : picking ? (
              <button key={choice.value} {...shared} role="menuitemradio" aria-checked={checked(choice.value)}>
                {named}
              </button>
            ) : (
              <button key={choice.value} {...shared} role="menuitem">
                {named}
              </button>
            )
          })}
      </fieldset>
    )
  })
}
