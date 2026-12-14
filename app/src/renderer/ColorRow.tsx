import type { CSSProperties } from "react"
import { tip } from "./kit/tip.ts"
import type { ColorChoice } from "./colorRow.ts"

export function ColorRow({ label, choices }: { label: string; choices: readonly ColorChoice[] }) {
  return (
    <fieldset className="group-colors" aria-label={label}>
      {choices.map(({ color, label: name, current, run }) => (
        <button
          key={color}
          type="button"
          role="menuitemradio"
          aria-checked={current}
          aria-label={name}
          {...tip(name)}
          className="group-color"
          style={{ "--gc": `var(--${color})` } as CSSProperties}
          onClick={run}
        />
      ))}
    </fieldset>
  )
}
