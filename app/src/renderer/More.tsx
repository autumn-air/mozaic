import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "./kit/Button.tsx"
import { grown, hiddenRows, moreLabel, ROWS_PER_PAGE, shownRows } from "./windowing.ts"

const NEAR = "600px"

export const useRows = (total: number, resetKey = "") => {
  const [limit, setLimit] = useState(ROWS_PER_PAGE)
  const [last, setLast] = useState(resetKey)
  if (last !== resetKey) {
    setLast(resetKey)
    setLimit(ROWS_PER_PAGE)
  }
  const grow = useCallback(() => setLimit((now) => grown(now, total)), [total])
  return { shown: shownRows(limit, total), hidden: hiddenRows(limit, total), grow }
}

export function More({ hidden, onMore, className }: { hidden: number; onMore: () => void; className?: string }) {
  const button = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    const element = button.current
    if (hidden === 0 || !element || typeof IntersectionObserver === "undefined") return
    const observer = new IntersectionObserver(([seen]) => seen?.isIntersecting && onMore(), { rootMargin: NEAR })
    observer.observe(element)
    return () => observer.disconnect()
  }, [hidden, onMore])
  if (hidden === 0) return null
  return (
    <Button
      ref={button}
      size="small"
      emphasis="quiet"
      className={className ? `more-rows ${className}` : "more-rows"}
      onClick={onMore}
    >
      {moreLabel(hidden)}
    </Button>
  )
}
