import { useState } from "react"
import type { Action } from "../generated/mozaic_ui.ts"
import { lookOf } from "./actionLook.tsx"
import { ChoiceMenu } from "./ChoiceMenu.tsx"
import type { Point } from "./canvas.ts"
import { Button } from "./kit/Button.tsx"

type Props = { actions: readonly Action[]; row: string; onAct: (action: Action) => unknown }

export function RowActions({ actions, row, onAct }: Props) {
  const [at, setAt] = useState<Point>()
  const [main, ...rest] = actions
  if (main === undefined) return null
  return (
    <span className="kit-row-actions">
      <Button
        {...lookOf(main, "secondary")}
        size="small"
        aria-label={`${main.label}: ${row}`}
        onClick={() => onAct(main)}
      >
        {main.label}
      </Button>
      {rest.length > 0 && (
        <Button
          emphasis="quiet"
          size="small"
          className="kit-row-more"
          aria-label={`More for ${row}`}
          aria-haspopup="menu"
          aria-expanded={at !== undefined}
          onClick={(event) => {
            const box = event.currentTarget.getBoundingClientRect()
            setAt({ x: box.left, y: box.bottom })
          }}
        >
          ⋯
        </Button>
      )}
      {at && (
        <ChoiceMenu
          at={at}
          label={row}
          choices={rest.map((action) => ({ label: action.label, run: () => void onAct(action) }))}
          onClose={() => setAt(undefined)}
        />
      )}
    </span>
  )
}
