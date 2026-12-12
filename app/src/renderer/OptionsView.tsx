import { useId } from "react"
import type { Options } from "../generated/mozaic_ui.ts"
import type { Connection } from "./connection.ts"
import { ImageBlock } from "./ImageBlock.tsx"
import { Badge } from "./kit/Badge.tsx"
import { type Chose, useChosen } from "./settled.ts"

type Props = { connection: Connection; stream: string; pkg: string; options: Options; onChoose: Chose }

const MARKS = { pro: "✓", con: "✕" } as const

function Reasons({ kind, reasons }: { kind: keyof typeof MARKS; reasons: readonly string[] }) {
  if (reasons.length === 0) return null
  return (
    <ul className={`kit-option-reasons ${kind}`}>
      {reasons.map((reason) => (
        <li key={reason}>
          <span className="kit-option-mark" aria-hidden="true">
            {MARKS[kind]}
          </span>
          {reason}
        </li>
      ))}
    </ul>
  )
}

export function OptionsView({ connection, stream, pkg, options, onChoose }: Props) {
  const [chosen, choose] = useChosen(options.chosen ?? "", onChoose)
  const name = useId()
  return (
    <fieldset className="kit-options">
      <legend className="kit-options-label">{options.label}</legend>
      {options.options.map((option) => (
        <label key={option.value} className="kit-option">
          <input
            type="radio"
            className="kit-option-pick"
            name={name}
            value={option.value}
            checked={option.value === chosen}
            onChange={() => choose(option.value)}
          />
          {option.picture !== null && (
            <ImageBlock connection={connection} stream={stream} pkg={pkg} image={option.picture} cornerOpen />
          )}
          <span className="kit-option-head">
            <b className="kit-option-label">{option.label}</b>
            {option.value === options.recommended && <Badge text="Recommended" tone="info" />}
            {option.value === options.built && <Badge text="Built" />}
          </span>
          {option.says !== null && <span className="kit-option-says">{option.says}</span>}
          <Reasons kind="pro" reasons={option.pros} />
          <Reasons kind="con" reasons={option.cons} />
        </label>
      ))}
    </fieldset>
  )
}
