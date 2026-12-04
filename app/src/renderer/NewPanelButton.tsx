import { useLayoutEffect, useRef, useState } from "react"
import { MenuChoices } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import type { Anchor } from "./fitted.ts"
import { NamedIcon } from "./icons.tsx"
import { MenuBox } from "./MenuBox.tsx"
import type { MenuAction, MenuRule } from "./textMenu.ts"

const BUTTON = "new-panel-button"
const BELOW = 4

type Props = {
  open: boolean
  entries: (at: Point) => readonly (MenuAction | MenuRule)[]
  onOpen: () => void
  onClose: () => void
}

type Opened = { readonly anchor: Anchor; readonly at: Point }

export function NewPanelButton({ open, entries, onOpen, onClose }: Props) {
  const button = useRef<HTMLButtonElement>(null)
  const [opened, setOpened] = useState<Opened>()

  useLayoutEffect(() => {
    const box = button.current?.getBoundingClientRect()
    const tools = button.current?.closest<HTMLElement>(".view-tools")
    if (!open || !box || !tools) return setOpened(undefined)
    setOpened({
      anchor: { left: box.left, top: box.top, bottom: box.bottom },
      at: { x: tools.offsetLeft, y: tools.offsetTop + tools.offsetHeight + BELOW },
    })
  }, [open])

  return (
    <>
      <button
        ref={button}
        type="button"
        className={BUTTON}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={open ? onClose : onOpen}
      >
        <NamedIcon name="add" title="New panel" />
        New panel
      </button>
      {open && opened && (
        <MenuBox
          label="New panel"
          className="option-menu floating-menu"
          placed={{ below: opened.anchor }}
          keeps={`.${BUTTON}`}
          focused
          onClose={onClose}
        >
          <MenuChoices choices={entries(opened.at)} onChosen={onClose} />
        </MenuBox>
      )}
    </>
  )
}
