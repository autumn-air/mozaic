import { Button } from "./kit/Button.tsx"
import type { Selecting } from "./useSelecting.ts"

export function SelectButton({ selecting }: { selecting: Selecting }) {
  return (
    <Button
      ref={selecting.button}
      emphasis="quiet"
      size="small"
      className="kit-select"
      onClick={selecting.on ? selecting.leave : selecting.start}
    >
      {selecting.on ? "Done" : "Select"}
    </Button>
  )
}
