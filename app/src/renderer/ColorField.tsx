import type { ColorField } from "../generated/mozaic_ui.ts"
import { Swatches } from "./kit/Swatches.tsx"
import { SWATCHES } from "./swatches.ts"

type Props = {
  label: string
  color: ColorField
  value: string
  onChange: (value: string) => void
}

const spoken = (value: string) => value.charAt(0).toUpperCase() + value.slice(1)

export function ColorFieldView({ label, color, value, onChange }: Props) {
  return (
    <div className="kit-color">
      <Swatches label={label} value={value} swatches={color.palette ?? SWATCHES} onChange={onChange} />
      {value !== "" && <span className="kit-color-name">{spoken(value)}</span>}
    </div>
  )
}
