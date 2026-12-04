import { type ReactNode, useId, useRef, useState } from "react"
import { MenuBox } from "./MenuBox.tsx"
import { grouped } from "./options.ts"

export type DropdownChoice = {
  readonly value: string
  readonly name: string
  readonly description: string | null
  readonly group: string | null
}

type Props = {
  label: string
  current: string | readonly string[]
  choices: readonly DropdownChoice[]
  title?: string
  name?: string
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
  className = "btn ghost sm",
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

  return (
    <>
      <button
        ref={trigger}
        type="button"
        className={className}
        aria-haspopup="menu"
        aria-expanded={anchor !== null}
        aria-label={name}
        title={title}
        data-menu-trigger={id}
        onMouseDown={(event) => event.preventDefault()}
        onClick={toggle}
      >
        {name === undefined && <span className="sr-only">{label}: </span>}
        {children}
        <span aria-hidden="true">▾</span>
      </button>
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
  return grouped(choices).map((run) => (
    <fieldset key={run.group ?? ""} className="option-run">
      {run.group && <legend className="option-group">{run.group}</legend>}
      {run.choices.map((choice) => {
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
  ))
}
