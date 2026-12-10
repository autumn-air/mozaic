import { type CSSProperties, useEffect, useRef } from "react"
import { tip } from "./tip.ts"

type Props = {
  label: string
  value: string
  swatches: readonly string[]
  onChange: (value: string) => void
}

const HEX = /^#[0-9a-f]{6}$/i

export const wellValue = (value: string) => (HEX.test(value) ? value.toLowerCase() : "#808080")

export function Swatches({ label, value, swatches, onChange }: Props) {
  const well = useRef<HTMLInputElement>(null)
  const shown = wellValue(value)
  const another = value !== "" && !swatches.includes(value)

  useEffect(() => {
    const field = well.current
    if (!field) return
    field.value = shown
    const picked = () => onChange(field.value)
    field.addEventListener("change", picked)
    return () => field.removeEventListener("change", picked)
  }, [onChange, shown])

  return (
    <fieldset className="kit-swatches" aria-label={label}>
      {swatches.map((name) => (
        <button
          key={name}
          type="button"
          aria-pressed={name === value}
          aria-label={name}
          {...tip(name)}
          className="kit-swatch"
          style={{ "--c": `var(--${name})` } as CSSProperties}
          onClick={() => onChange(name)}
        />
      ))}
      <input
        ref={well}
        type="color"
        className={another ? "kit-swatch-well chosen" : "kit-swatch-well"}
        aria-label={`${label}: another color`}
        defaultValue={shown}
      />
    </fieldset>
  )
}
