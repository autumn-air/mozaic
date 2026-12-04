import { RegistryContext } from "@effect/atom-react"
import { type ComponentProps, useContext, useEffect, useId, useRef, useState } from "react"
import { rightClickedAtom } from "./atoms.ts"
import type { Point } from "./canvas.ts"
import { MenuBox } from "./MenuBox.tsx"
import { headedLabel, MenuChevron, MenuHeading, MenuIcon, useDescription } from "./MenuParts.tsx"
import { useSubmenuAim } from "./submenus.ts"
import {
  type Heading,
  iconed,
  isRule,
  type MenuAction,
  type MenuChoice,
  type MenuEntry,
  type MenuRule,
  notOffered,
} from "./textMenu.ts"

export type Choice = MenuChoice

type Aside = { readonly left: number; readonly right: number; readonly top: number }

type Opened = { readonly aside: Aside; readonly focused: boolean }

const ITEM = '[role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"]'

type ChoiceRowProps = { choice: MenuAction; icons: boolean; onChosen: () => void }

function ChoiceRow({ choice, icons, onChosen }: ChoiceRowProps) {
  const description = useDescription(choice)
  return (
    <button
      type="button"
      {...(choice.current === undefined
        ? { role: "menuitem" }
        : { role: "menuitemradio", "aria-checked": choice.current })}
      className="option-choice"
      onClick={() => {
        onChosen()
        choice.run()
      }}
    >
      {icons && <MenuIcon icon={choice.icon} label={choice.label} />}
      <span className="option-name">{choice.label}</span>
      {description !== null && <span className="option-description">{description}</span>}
    </button>
  )
}

type SubmenuProps = {
  label: string
  value?: string | null
  choices: readonly (MenuAction | MenuRule)[]
  heading: Heading | null | undefined
  onChosen: () => void
}

export function Submenu({ label, value, choices, heading, onChosen }: SubmenuProps) {
  const id = useId()
  const trigger = useRef<HTMLButtonElement>(null)
  const [opened, setOpened] = useState<Opened>()
  const { leave, stay } = useSubmenuAim()
  const shown = () => document.getElementById(id)
  const shut = () => setOpened(undefined)

  const open = (focused: boolean) => {
    if (opened) {
      if (focused) shown()?.querySelector<HTMLElement>(ITEM)?.focus()
      return
    }
    const box = trigger.current?.getBoundingClientRect()
    const menu = trigger.current?.closest('[role="menu"]')?.getBoundingClientRect() ?? box
    if (box && menu) setOpened({ aside: { left: menu.left, right: menu.right, top: box.top }, focused })
  }

  const isOpen = opened !== undefined
  useEffect(() => {
    const parent = trigger.current?.closest('[role="menu"]')
    const sub = document.getElementById(id)
    if (!isOpen || !parent || !sub) return
    const elsewhere = (event: Event) => {
      const item = event.target instanceof Element ? event.target.closest(ITEM) : null
      return item !== null && item !== trigger.current
    }
    const over = (event: Event) => {
      if (elsewhere(event)) leave(sub, () => setOpened(undefined))
    }
    const moved = (event: Event) => {
      if (elsewhere(event)) setOpened(undefined)
    }
    parent.addEventListener("pointerover", over)
    parent.addEventListener("focusin", moved)
    sub.addEventListener("pointerenter", stay)
    return () => {
      parent.removeEventListener("pointerover", over)
      parent.removeEventListener("focusin", moved)
      sub.removeEventListener("pointerenter", stay)
    }
  }, [isOpen, id, leave, stay])

  return (
    <>
      <button
        ref={trigger}
        type="button"
        role="menuitem"
        aria-haspopup="menu"
        aria-expanded={isOpen}
        className="option-choice submenu-choice"
        onPointerEnter={() => {
          stay()
          open(false)
        }}
        onClick={() => open(true)}
        onKeyDown={(event) => {
          if (event.key !== "ArrowRight") return
          event.preventDefault()
          event.stopPropagation()
          open(true)
        }}
      >
        <span className="option-name">{label}</span>
        {value != null && <span className="submenu-value">{value}</span>}
        <MenuChevron />
      </button>
      {opened && (
        <MenuBox
          id={id}
          label={headedLabel(label, heading)}
          className="option-menu floating-menu"
          placed={{ aside: opened.aside }}
          focused={opened.focused}
          onBack={shut}
          onClose={shut}
        >
          {heading != null && <MenuHeading heading={heading} />}
          <MenuChoices
            choices={choices}
            onChosen={() => {
              shut()
              onChosen()
            }}
          />
        </MenuBox>
      )}
    </>
  )
}

export function MenuChoices({ choices, onChosen }: { choices: readonly MenuEntry[]; onChosen: () => void }) {
  const icons = iconed(choices.filter((choice): choice is MenuAction => !isRule(choice) && !("choices" in choice)))
  let rules = 0
  return choices.map((choice) => {
    if (isRule(choice)) return <hr key={`rule:${rules++}`} className="text-menu-line" />
    if ("choices" in choice)
      return (
        <Submenu
          key={`group:${choice.label}`}
          label={choice.label}
          choices={choice.choices}
          heading={choice.heading}
          onChosen={onChosen}
        />
      )
    return <ChoiceRow key={choice.label} choice={choice} icons={icons} onChosen={onChosen} />
  })
}

type RightClickProps = ComponentProps<typeof MenuBox> & { offered?: readonly MenuChoice[] }

export function RightClickBox({ offered = [], onClose, children, ...box }: RightClickProps) {
  const registry = useContext(RegistryContext)
  const [clicked] = useState(() => registry.get(rightClickedAtom))
  const added = notOffered(clicked, offered)
  return (
    <MenuBox {...box} onClose={onClose}>
      {children}
      {added.length > 0 && <hr className="text-menu-line" />}
      <MenuChoices choices={added} onChosen={onClose} />
    </MenuBox>
  )
}

type Props = {
  at: Point
  label: string
  choices: readonly Choice[]
  heading?: Heading | null
  onClose: () => void
}

export function ChoiceMenu({ at, label, choices, heading, onClose }: Props) {
  return (
    <RightClickBox
      label={headedLabel(label, heading)}
      className="option-menu floating-menu"
      placed={{ at }}
      offered={choices}
      onClose={onClose}
    >
      {heading != null && <MenuHeading heading={heading} />}
      <MenuChoices choices={choices} onChosen={onClose} />
    </RightClickBox>
  )
}
