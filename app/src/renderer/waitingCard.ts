import { scrollBehavior } from "./motion.ts"

export const anchorOf = (payload: string): string | null => {
  try {
    const { anchor } = JSON.parse(payload) as { anchor?: unknown }
    return typeof anchor === "string" && anchor !== "" ? anchor : null
  } catch {
    return null
  }
}

export const cardAt = (root: ParentNode, anchor: string): HTMLElement | null =>
  root.querySelector<HTMLElement>(`[data-anchor^="${CSS.escape(anchor)}"]`)

const reveal = (root: ParentNode, anchor: string): boolean => {
  const card = cardAt(root, anchor)
  if (card === null) return false
  card.scrollIntoView({ block: "start", behavior: scrollBehavior() })
  card.focus({ preventScroll: true })
  return true
}

const drawn = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())))

const foldedTurns = (root: ParentNode) =>
  Array.from(root.querySelectorAll<HTMLElement>('.chat-fold[aria-expanded="false"]')).reverse()

export const showCard = async (root: ParentNode, anchor: string): Promise<boolean> => {
  if (reveal(root, anchor)) return true
  for (const fold of foldedTurns(root)) {
    fold.click()
    await drawn()
    if (reveal(root, anchor)) return true
    fold.click()
    await drawn()
  }
  return false
}
