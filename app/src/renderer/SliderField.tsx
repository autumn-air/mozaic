import type { Slider } from "../generated/mozaic_ui.ts"
import { sliderValue } from "./forms.ts"

type Props = {
  id: string
  slider: Slider
  value: string
  onChange: (value: string) => void
}

export function SliderFieldView({ id, slider, value, onChange }: Props) {
  const shown = sliderValue(slider, value)
  const said = `${shown}${slider.suffix === null ? "" : ` ${slider.suffix}`}`
  return (
    <div className="kit-slider">
      <input
        id={id}
        type="range"
        min={slider.min}
        max={slider.max}
        step={slider.step ?? 1}
        value={shown}
        aria-valuetext={said}
        onChange={(event) => onChange(event.target.value)}
      />
      <output htmlFor={id} className="kit-slider-value">
        {said}
      </output>
    </div>
  )
}
