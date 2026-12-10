import { useEffect, useState } from "react"
import { SKELETON_AFTER, skeletonRows } from "../waiting.ts"

type Props = { label: string; rows?: number; inline?: boolean }

const useShownAfter = (wait: number) => {
  const [shown, setShown] = useState(false)
  useEffect(() => {
    const timer = setTimeout(() => setShown(true), wait)
    return () => clearTimeout(timer)
  }, [wait])
  return shown
}

export function Skeleton({ label, rows = 4, inline = false }: Props) {
  const shown = useShownAfter(SKELETON_AFTER)
  if (inline)
    return (
      <span className="kit-skeleton inline" role="status" aria-label={label}>
        {shown && <i aria-hidden="true" />}
      </span>
    )
  return (
    <div className="kit-skeleton" role="status" aria-label={label}>
      {shown &&
        skeletonRows(rows).map((row) => (
          <div key={row.key} className="kit-skeleton-row" aria-hidden="true">
            <i className="tile" />
            <span className="lines">
              <i style={{ width: row.first }} />
              <i style={{ width: row.second }} />
            </span>
          </div>
        ))}
      {shown && <span className="kit-skeleton-note">{label}</span>}
    </div>
  )
}
