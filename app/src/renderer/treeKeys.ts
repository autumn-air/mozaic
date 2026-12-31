import { type RefObject, useEffect } from "react"

export type TreeRow = { readonly level: number; readonly expanded: boolean | null }

export type TreeMove = { readonly focus: number } | { readonly toggle: number } | null

export const treeMove = (key: string, rows: readonly TreeRow[], at: number): TreeMove => {
  const row = rows[at]
  if (!row) return rows.length > 0 && (key === "ArrowDown" || key === "Home") ? { focus: 0 } : null
  if (key === "ArrowDown") return at + 1 < rows.length ? { focus: at + 1 } : null
  if (key === "ArrowUp") return at > 0 ? { focus: at - 1 } : null
  if (key === "Home") return { focus: 0 }
  if (key === "End") return { focus: rows.length - 1 }
  if (key === "ArrowRight") {
    if (row.expanded === false) return { toggle: at }
    return row.expanded === true && (rows[at + 1]?.level ?? 0) > row.level ? { focus: at + 1 } : null
  }
  if (key !== "ArrowLeft") return null
  if (row.expanded === true) return { toggle: at }
  for (let up = at - 1; up >= 0; up--) if ((rows[up]?.level ?? 0) < row.level) return { focus: up }
  return null
}

const ROW = '[role="treeitem"]'

const rowOf = (row: HTMLElement): TreeRow => ({
  level: Number(row.getAttribute("aria-level") ?? 1),
  expanded: row.hasAttribute("aria-expanded") ? row.getAttribute("aria-expanded") === "true" : null,
})

export const useTreeKeys = (tree: RefObject<HTMLElement | null>) => {
  useEffect(() => {
    const held = tree.current
    if (!held) return
    const rows = () => [...held.querySelectorAll<HTMLElement>(ROW)]
    let current: HTMLElement | null = null
    const rove = () => {
      const all = rows()
      const kept = current && all.includes(current) ? current : all[0]
      for (const row of all) row.tabIndex = row === kept ? 0 : -1
    }
    const focused = (event: FocusEvent) => {
      if (!(event.target instanceof HTMLElement) || !event.target.matches(ROW)) return
      current = event.target
      rove()
    }
    const keyed = (event: KeyboardEvent) => {
      if (event.target instanceof HTMLInputElement) return
      const all = rows()
      const at = document.activeElement instanceof HTMLElement ? all.indexOf(document.activeElement) : -1
      const move = treeMove(event.key, all.map(rowOf), at)
      if (!move) return
      event.preventDefault()
      if ("focus" in move) all[move.focus]?.focus()
      else all[move.toggle]?.click()
    }
    const watcher = new MutationObserver(rove)
    watcher.observe(held, { childList: true, subtree: true })
    rove()
    held.addEventListener("focusin", focused)
    held.addEventListener("keydown", keyed)
    return () => {
      watcher.disconnect()
      held.removeEventListener("focusin", focused)
      held.removeEventListener("keydown", keyed)
    }
  }, [tree])
}
