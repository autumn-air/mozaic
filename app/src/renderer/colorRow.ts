import { swatchOf } from "./swatches.ts"
import type { MenuAction } from "./textMenu.ts"

export type ColorChoice = {
  readonly color: string
  readonly label: string
  readonly current: boolean
  readonly run: () => void
}

const colorChoice = ({ label, current, swatch, run }: MenuAction): ColorChoice | null => {
  const color = swatchOf(swatch)
  return color === null ? null : { color, label, current: current === true, run }
}

export const colorChoices = (choices: readonly MenuAction[]): readonly ColorChoice[] | null => {
  const colors = choices.map(colorChoice)
  return colors.length > 0 && colors.every((color) => color !== null) ? (colors as readonly ColorChoice[]) : null
}

export const colorName = (color: string): string => color.charAt(0).toUpperCase() + color.slice(1)
