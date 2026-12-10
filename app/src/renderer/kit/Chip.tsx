import type { ReactNode } from "react"
import { tip } from "./tip.ts"

export type ChipTone = "accent" | "ok" | "warn" | "bad"

type Props = {
  label: ReactNode
  tone?: ChipTone | null
  count?: number | null
  leading?: ReactNode
  pressed?: boolean
  disabled?: boolean
  openLabel?: string
  onClick?: () => void
  onRemove?: () => void
  removeLabel?: string
  className?: string
}

const chipClass = (tone: ChipTone | null, className: string | undefined) =>
  ["kit-chip", tone, className].filter(Boolean).join(" ")

function ChipBody({ label, count, leading }: Pick<Props, "label" | "count" | "leading">) {
  return (
    <>
      {leading}
      <span className="kit-chip-label">{label}</span>
      {count != null && <b className="kit-chip-count">{count}</b>}
    </>
  )
}

export function Chip({
  label,
  tone = null,
  count,
  leading,
  pressed,
  disabled,
  openLabel,
  onClick,
  onRemove,
  removeLabel,
  className,
}: Props) {
  const body = <ChipBody label={label} count={count} leading={leading} />
  if (onRemove === undefined && onClick !== undefined)
    return (
      <button
        type="button"
        className={chipClass(tone, className)}
        aria-pressed={pressed}
        aria-label={openLabel}
        disabled={disabled}
        onClick={onClick}
      >
        {body}
      </button>
    )
  return (
    <span className={chipClass(tone, className)}>
      {onClick === undefined ? (
        body
      ) : (
        <button type="button" className="kit-chip-open" aria-label={openLabel} disabled={disabled} onClick={onClick}>
          {body}
        </button>
      )}
      {onRemove !== undefined && (
        <button
          type="button"
          className="kit-chip-remove"
          aria-label={removeLabel}
          {...tip(removeLabel)}
          onClick={onRemove}
        >
          ×
        </button>
      )}
    </span>
  )
}
