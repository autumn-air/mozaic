import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { type ReactNode, type RefObject, useEffect, useEffectEvent, useLayoutEffect, useRef, useState } from "react"
import { rightClickedAtom, textMenuAtom } from "./atoms.ts"
import { edit } from "./bridge.ts"
import type { Connection } from "./connection.ts"
import { edges, useFitted } from "./fitted.ts"
import { headedLabel, MenuChevron, MenuHeading, MenuIcon, useDescription } from "./MenuParts.tsx"
import { Overlay } from "./Overlay.tsx"
import { useSelectionMenu } from "./Selections.tsx"
import { useSubmenuAim } from "./submenus.ts"
import {
  clickedSelection,
  type Heading,
  type Item,
  iconed,
  itemKey,
  keyedMenuAt,
  opensMenu,
  plainMenu,
  step,
  type TextMenu,
} from "./textMenu.ts"

type HostProps = { connection: Connection; workspace: string | null }

export function TextMenuHost({ connection, workspace }: HostProps) {
  const menu = useAtomValue(textMenuAtom)
  const setMenu = useAtomSet(textMenuAtom)
  const setRightClicked = useAtomSet(rightClickedAtom)
  const actionsFor = useSelectionMenu(connection)

  const noted = useEffectEvent((event: MouseEvent) => {
    const clicked = event.target instanceof Element ? clickedSelection(event.target, workspace) : null
    setRightClicked(clicked === null ? [] : actionsFor(clicked, { x: event.clientX, y: event.clientY }))
  })

  const forgotten = useEffectEvent(() => setRightClicked([]))

  const offer = useEffectEvent((event: MouseEvent) => {
    const at = { x: event.clientX, y: event.clientY }
    const plain = plainMenu(event, workspace, (selection) => actionsFor(selection, at))
    if (!plain) return
    event.preventDefault()
    setMenu(plain)
  })

  const keyed = useEffectEvent((event: KeyboardEvent) => {
    if (!opensMenu(event)) return
    const shown = keyedMenuAt(document.activeElement, getSelection())
    if (!shown) return
    event.preventDefault()
    const { target, at } = shown
    target.dispatchEvent(
      new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: at.x, clientY: at.y }),
    )
  })

  useEffect(() => {
    addEventListener("pointerdown", forgotten, true)
    addEventListener("keydown", forgotten, true)
    addEventListener("contextmenu", noted, true)
    addEventListener("contextmenu", offer)
    addEventListener("keydown", keyed)
    return () => {
      removeEventListener("pointerdown", forgotten, true)
      removeEventListener("keydown", forgotten, true)
      removeEventListener("contextmenu", noted, true)
      removeEventListener("contextmenu", offer)
      removeEventListener("keydown", keyed)
    }
  }, [])

  return menu ? <Shown key={`${menu.at.x}:${menu.at.y}`} menu={menu} onClose={() => setMenu(null)} /> : null
}

const submenuOf = (item: Item | undefined) => (item?.kind === "submenu" ? item.items : [])

function Shown({ menu, onClose }: { menu: TextMenu; onClose: () => void }) {
  const { items } = menu
  const box = useRef<HTMLDivElement>(null)
  const sub = useRef<HTMLDivElement>(null)
  const place = useFitted(box, menu.at)
  const [active, setActive] = useState<number | null>(null)
  const [opened, setOpened] = useState<number | null>(null)
  const [inner, setInner] = useState<number | null>(null)
  const { leave, stay } = useSubmenuAim()
  const openedItem = opened === null ? undefined : items[opened]
  const inside = submenuOf(openedItem)

  const open = (at: number, first: boolean) => {
    const held = submenuOf(items[at])
    setActive(at)
    setOpened(at)
    setInner(first ? step(held, null, 1) : null)
  }

  const shut = () => {
    setOpened(null)
    setInner(null)
  }

  const run = (item: Item, at: number | null) => {
    if (item.kind === "submenu") return at === null ? undefined : open(at, true)
    if (item.kind === "action" && item.enabled === false) return
    onClose()
    if (item.kind === "edit" && item.enabled) (menu.edit ?? edit)(item.edit)
    if (item.kind === "action") item.run()
  }

  const keys = useEffectEvent((event: KeyboardEvent) => {
    const within = opened !== null && inner !== null
    const by = event.key === "ArrowDown" ? 1 : -1
    const current = active === null ? undefined : items[active]
    if (event.key === "Escape") {
      if (opened !== null) shut()
      else onClose()
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (within) setInner(step(inside, inner, by))
      else {
        shut()
        setActive(step(items, active, by))
      }
    } else if (event.key === "ArrowRight") {
      if (current?.kind === "submenu" && active !== null) open(active, true)
    } else if (event.key === "ArrowLeft") {
      if (opened !== null) setActive(opened)
      shut()
    } else if (event.key === "Enter" || event.key === " ") {
      const chosen = within ? inside[inner] : current
      if (chosen) run(chosen, within ? null : active)
    } else {
      return
    }
    event.preventDefault()
    event.stopPropagation()
  })

  const close = useEffectEvent(onClose)

  useEffect(() => {
    addEventListener("keydown", keys, true)
    addEventListener("resize", close)
    addEventListener("blur", close)
    return () => {
      removeEventListener("keydown", keys, true)
      removeEventListener("resize", close)
      removeEventListener("blur", close)
    }
  }, [])

  const hover = (at: number) => {
    const now = () => {
      if (items[at]?.kind === "submenu") open(at, false)
      else {
        setActive(at)
        shut()
      }
    }
    if (opened !== null && at !== opened) leave(sub.current, now)
    else {
      stay()
      now()
    }
  }

  return (
    <Overlay layer="menu" onDismiss={onClose}>
      <div
        ref={box}
        className={iconed(items) ? "text-menu iconed" : "text-menu"}
        role="menu"
        aria-label={menu.label}
        style={{ left: place.x, top: place.y }}
        onMouseDown={(event) => event.preventDefault()}
        onContextMenu={(event) => event.preventDefault()}
      >
        <Rows
          items={items}
          active={active}
          opened={opened}
          onHover={hover}
          onRun={run}
          submenu={
            openedItem?.kind !== "submenu" ? null : (
              <Inner
                held={sub}
                label={openedItem.label}
                heading={openedItem.heading}
                icons={iconed(inside)}
                onEnter={stay}
              >
                <Rows
                  items={inside}
                  active={inner}
                  opened={null}
                  onHover={(at) => {
                    stay()
                    setInner(at)
                  }}
                  onRun={(item) => run(item, null)}
                />
              </Inner>
            )
          }
        />
      </div>
    </Overlay>
  )
}

type InnerProps = {
  held: RefObject<HTMLDivElement | null>
  label: string
  heading: Heading | null | undefined
  icons: boolean
  onEnter: () => void
  children: ReactNode
}

function Inner({ held, label, heading, icons, onEnter, children }: InnerProps) {
  const [flip, setFlip] = useState(false)
  const [lift, setLift] = useState(0)

  useLayoutEffect(() => {
    const shown = held.current?.getBoundingClientRect()
    if (!shown) return
    const { right, bottom } = edges()
    setFlip(shown.right > right)
    setLift(Math.max(0, shown.bottom - bottom))
  }, [held])

  const className = ["text-menu sub", flip ? "flip" : "", icons ? "iconed" : ""].filter(Boolean).join(" ")
  return (
    <div
      ref={held}
      className={className}
      role="menu"
      aria-label={headedLabel(label, heading)}
      style={{ marginTop: -lift }}
      onPointerEnter={onEnter}
    >
      {heading != null && <MenuHeading heading={heading} />}
      {children}
    </div>
  )
}

type Action = Extract<Item, { kind: "action" }>

type ActionRowProps = { item: Action; className: string; icons: boolean; onHover: () => void; onRun: () => void }

function ActionRow({ item, className, icons, onHover, onRun }: ActionRowProps) {
  const description = useDescription(item)
  return (
    <button
      type="button"
      role="menuitem"
      tabIndex={-1}
      disabled={item.enabled === false}
      className={description === null ? className : `${className} described`}
      onMouseEnter={onHover}
      onClick={onRun}
    >
      {icons && <MenuIcon icon={item.icon} label={item.label} />}
      <span className="menu-text">
        {item.label}
        {description !== null && <small className="menu-detail">{description}</small>}
      </span>
    </button>
  )
}

type RowsProps = {
  items: readonly Item[]
  active: number | null
  opened: number | null
  onHover: (at: number) => void
  onRun: (item: Item, at: number) => void
  submenu?: ReactNode
}

function Rows({ items, active, opened, onHover, onRun, submenu }: RowsProps) {
  const icons = iconed(items)
  return items.map((item, at) => {
    const key = itemKey(item)
    const className = at === active ? "text-menu-item active" : "text-menu-item"
    if (item.kind === "separator") return <hr key={key} className="text-menu-line" />
    if (item.kind === "action")
      return (
        <ActionRow
          key={key}
          item={item}
          className={className}
          icons={icons}
          onHover={() => onHover(at)}
          onRun={() => onRun(item, at)}
        />
      )
    if (item.kind === "submenu") {
      return (
        <div key={key} className="text-menu-holder">
          <button
            type="button"
            role="menuitem"
            tabIndex={-1}
            aria-haspopup="menu"
            aria-expanded={at === opened}
            className={className}
            onMouseEnter={() => onHover(at)}
            onClick={() => onRun(item, at)}
          >
            {icons && <MenuIcon icon={null} label={item.label} />}
            <span className="menu-text">{item.label}</span>
            <MenuChevron />
          </button>
          {at === opened && submenu}
        </div>
      )
    }
    return (
      <button
        key={key}
        type="button"
        role="menuitem"
        tabIndex={-1}
        disabled={!item.enabled}
        className={className}
        onMouseEnter={() => onHover(at)}
        onClick={() => onRun(item, at)}
      >
        {icons && <MenuIcon icon={null} label={item.label} />}
        <span className="menu-text">{item.label}</span>
        <kbd>{item.keys}</kbd>
      </button>
    )
  })
}
