import { useId, useState } from "react"
import type { MomentField } from "../generated/mozaic_ui.ts"
import { Chip } from "./kit/Chip.tsx"
import { Input } from "./kit/Field.tsx"
import { boundProblem, parsedMoment, saidDate, saidFromNow } from "./moment.ts"

type Props = {
  label: string
  moment: MomentField
  value: string
  onChange: (value: string) => void
}

export function MomentFieldView({ label, moment, value, onChange }: Props) {
  const [picking, setPicking] = useState(false)
  const [typed, setTyped] = useState("")
  const [chip, setChip] = useState<string>()
  const said = useId()
  const now = new Date()
  const min = moment.min === null ? null : Number(moment.min)
  const max = moment.max === null ? null : Number(moment.max)
  const chips = moment.quick.filter((each) => parsedMoment(each, now) !== null)
  const picked = value === "" ? null : Number(value)
  const unread = picking && typed.trim() !== "" && parsedMoment(typed, now) === null
  const typedAt = picking ? parsedMoment(typed, now) : null
  const out = typedAt === null ? null : boundProblem(typedAt, min, max, now)
  const take = (at: number | null) =>
    onChange(at === null || boundProblem(at, min, max, now) !== null ? "" : String(at))
  return (
    <div className="kit-moment">
      <div className="kit-moment-chips">
        {chips.map((each) => (
          <Chip
            key={each}
            label={each}
            pressed={!picking && chip === each && picked !== null}
            onClick={() => {
              setPicking(false)
              setChip(each)
              take(parsedMoment(each, new Date()))
            }}
          />
        ))}
        <Chip
          label="Pick…"
          pressed={picking}
          onClick={() => {
            setPicking(true)
            setChip(undefined)
            take(parsedMoment(typed, new Date()))
          }}
        />
      </div>
      {picking && (
        <Input
          size="wide"
          autoFocus
          aria-label={`${label}, date and time`}
          aria-describedby={said}
          aria-invalid={unread || out !== null ? true : undefined}
          placeholder="19 Dec 14:00, or in 3 days"
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value)
            take(parsedMoment(event.target.value, new Date()))
          }}
        />
      )}
      <span id={said} className="kit-moment-said" role="status">
        {unread ? (
          "Not a date I understand"
        ) : out !== null ? (
          out
        ) : picked === null ? null : (
          <>
            <span aria-hidden="true">✓ </span>
            {saidDate(picked, now)} <span className="kit-moment-from">· {saidFromNow(picked, now)}</span>
          </>
        )}
      </span>
    </div>
  )
}
