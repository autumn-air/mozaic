import type { Meter, Sent, Toggle } from "../generated/mozaic_ui.ts"
import { Button } from "./kit/Button.tsx"
import { tip } from "./kit/tip.ts"
import { detailed, fractionUsed, measured, PIE_FROM } from "./meter.ts"

export function ToggleView({ toggle, onSend }: { toggle: Toggle; onSend: (sent: Sent) => void }) {
  return (
    <Button
      emphasis="quiet"
      size="small"
      aria-pressed={toggle.on}
      title={toggle.description ?? undefined}
      onMouseDown={(event) => event.preventDefault()}
      onClick={() => onSend(toggle.sent)}
    >
      {toggle.label}
    </Button>
  )
}

const RADIUS = 2.75
const AROUND = 2 * Math.PI * RADIUS

export function MeterView({ meter }: { meter: Meter }) {
  const { used, size, tone, title } = measured(meter)
  const { cost, left, lines } = detailed(meter)
  const fraction = fractionUsed(used, size)
  if (size === 0)
    return cost === null ? null : (
      <span
        className="claude-cost"
        {...tip([`${cost} API cost`, ...lines.map((line) => `${line.label}: ${line.cost}`)].join("\n"))}
      >
        {cost}
      </span>
    )
  if (fraction < PIE_FROM) return null
  return (
    <span className={`context-meter context-pie ${tone}`} {...tip(title)}>
      <svg viewBox="0 0 14 14" width="14" height="14" role="img" aria-label={`Context ${100 - left}% used`}>
        <circle className="pie-edge" cx="7" cy="7" r="6" />
        <circle
          className="pie-fill"
          cx="7"
          cy="7"
          r={RADIUS}
          strokeDasharray={`${fraction * AROUND} ${AROUND}`}
          transform="rotate(-90 7 7)"
        />
      </svg>
      <span className="pie-said">{left}% left</span>
    </span>
  )
}
