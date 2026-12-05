import type { Bar } from "../generated/mozaic_ui.ts"
import { barTone, filled } from "./bar.ts"

export function BarView({ bar }: { bar: Bar }) {
  const { label, percent, detail, warnAt } = bar
  const shown = filled(percent)
  return (
    <div className={`kit-bar ${barTone(bar)}`}>
      <div className="kit-bar-line">
        <span className="kit-bar-label">{label}</span>
        <span className="kit-bar-value">{shown}%</span>
      </div>
      <div className="kit-bar-track">
        <meter min={0} max={100} value={shown} aria-label={label} />
        {warnAt !== null && <span className="kit-bar-mark" style={{ left: `${filled(warnAt)}%` }} />}
      </div>
      {detail !== null && <span className="kit-bar-detail">{detail}</span>}
    </div>
  )
}
