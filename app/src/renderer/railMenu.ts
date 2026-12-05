import { type Opens, SIDES, type Side } from "./apps.ts"
import type { MenuAction, MenuChoice } from "./textMenu.ts"

export const RAIL_NAMES = { left: "Left rail", top: "Top rail", right: "Right rail" } as const

const OPEN_AS = [
  { where: "sidebar", label: "Sidebar" },
  { where: "panel", label: "Panel" },
  { where: "dialog", label: "Dialog" },
  { where: "popover", label: "Popover" },
] as const satisfies readonly { where: Opens; label: string }[]

export type ButtonMenu = {
  readonly side: Side
  readonly position: { readonly index: number; readonly count: number }
  readonly docked: boolean
  readonly opening: Opens | null
  readonly move: (by: 1 | -1) => void
  readonly moveTo: (side: Side) => void
  readonly hide: () => void
  readonly openAs: (where: Opens) => void
  readonly putBack: () => void
  readonly arrange: MenuAction
}

const nothing = () => {}

export const buttonMenu = (menu: ButtonMenu): readonly MenuChoice[] => {
  const along = menu.side === "top" ? (["Move left", "Move right"] as const) : (["Move up", "Move down"] as const)
  const choices: MenuChoice[] = []
  if (menu.position.index > 0) choices.push({ label: along[0], run: () => menu.move(-1) })
  if (menu.position.index < menu.position.count - 1) choices.push({ label: along[1], run: () => menu.move(1) })
  choices.push({
    label: "Rail",
    choices: [
      ...SIDES.map((side) => ({
        label: RAIL_NAMES[side],
        current: side === menu.side,
        run: side === menu.side ? nothing : () => menu.moveTo(side),
      })),
      { label: "Hide from rail", run: menu.hide },
    ],
  })
  if (menu.docked) choices.push({ label: "Put back on the canvas", run: menu.putBack })
  else if (menu.opening !== null) {
    const opening = menu.opening
    choices.push({
      label: "Open as",
      choices: OPEN_AS.map(({ where, label }) => ({
        label,
        current: where === opening,
        run: () => menu.openAs(where),
      })),
    })
  }
  choices.push(menu.arrange)
  return choices
}
