import { RegistryContext } from "@effect/atom-react"
import { type ComponentProps, useContext, useEffect, useId, useRef, useState } from "react"
import { rightClickedAtom } from "./atoms.ts"
import { ColorRow } from "./ColorRow.tsx"
import type { Point } from "./canvas.ts"
import { colorChoices } from "./colorRow.ts"
import { Menu, MenuGroup as MenuGroupLabel, MenuHeading, MenuItem, MenuSeparator } from "./kit/Menu.tsx"
import { MENU_ITEMS } from "./kit/menuFilter.ts"
import { headedLabel, useDescription } from "./MenuParts.tsx"
import { useSubmenuAim } from "./submenus.ts"
import {
  type Heading,
  isRule,
  isSection,
  type MenuAction,
  type MenuChoice,
  type MenuEntry,
  type MenuRule,
  type MenuSection,
  notOffered,
} from "./textMenu.ts"

export type Choice = MenuChoice

type Aside = { readonly left: number; readonly right: number; readonly top: number }

type Opened = { readonly aside: Aside; readonly focused: boolean }

type ChoiceRowProps = { choice: MenuAction; onChosen: () => void }

function ChoiceRow({ choice, onChosen }: ChoiceRowProps) {
  const description = useDescription(choice)
  return (
    <MenuItem
      label={choice.label}
      detail={description}
      icon={choice.icon}
      shortcut={choice.shortcut}
      checked={choice.current}
      onClick={() => {
        onChosen()
        choice.run()
      }}
    />
  )
}

type SubmenuProps = {
  label: string
  value?: string | null
  choices: readonly (MenuAction | MenuRule | MenuSection)[]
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
      if (focused) shown()?.querySelector<HTMLElement>(MENU_ITEMS)?.focus()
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
      const item = event.target instanceof Element ? event.target.closest(MENU_ITEMS) : null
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
      <MenuItem
        ref={trigger}
        label={label}
        value={value}
        submenu
        aria-expanded={isOpen}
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
      />
      {opened && (
        <Menu
          id={id}
          label={headedLabel(label, heading)}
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
        </Menu>
      )}
    </>
  )
}

export function MenuChoices({ choices, onChosen }: { choices: readonly MenuEntry[]; onChosen: () => void }) {
  let rules = 0
  return choices.map((choice) => {
    if (isRule(choice)) return <MenuSeparator key={`rule:${rules++}`} />
    if (isSection(choice)) return <MenuGroupLabel key={`section:${choice.section}`} label={choice.section} />
    if ("choices" in choice) {
      const colors = colorChoices(
        choice.choices.filter((each): each is MenuAction => !isRule(each) && !isSection(each)),
      )
      if (colors !== null)
        return (
          <ColorRow
            key={`group:${choice.label}`}
            label={choice.label}
            choices={colors.map((color) => ({
              ...color,
              run: () => {
                onChosen()
                color.run()
              },
            }))}
          />
        )
      return (
        <Submenu
          key={`group:${choice.label}`}
          label={choice.label}
          choices={choice.choices}
          heading={choice.heading}
          onChosen={onChosen}
        />
      )
    }
    return <ChoiceRow key={choice.label} choice={choice} onChosen={onChosen} />
  })
}

type RightClickProps = ComponentProps<typeof Menu> & { offered?: readonly MenuChoice[] }

export function RightClickBox({ offered = [], onClose, children, ...box }: RightClickProps) {
  const registry = useContext(RegistryContext)
  const [clicked] = useState(() => registry.get(rightClickedAtom))
  const added = notOffered(clicked, offered)
  return (
    <Menu {...box} onClose={onClose}>
      {children}
      {added.length > 0 && <MenuSeparator />}
      <MenuChoices choices={added} onChosen={onClose} />
    </Menu>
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
    <RightClickBox label={headedLabel(label, heading)} placed={{ at }} offered={choices} onClose={onClose}>
      {heading != null && <MenuHeading heading={heading} />}
      <MenuChoices choices={choices} onChosen={onClose} />
    </RightClickBox>
  )
}
