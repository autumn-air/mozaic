import { DOCKING_SIDES, type DockingSide } from "./apps.ts"
import type { MenuChoice } from "./textMenu.ts"

const DOCK_NAMES = { left: "Left sidebar", right: "Right sidebar" } as const satisfies Record<DockingSide, string>

export const dockChoice = (onDock: (side: DockingSide) => void): MenuChoice => ({
  label: "Dock in",
  choices: DOCKING_SIDES.map((side) => ({ label: DOCK_NAMES[side], run: () => onDock(side) })),
})
