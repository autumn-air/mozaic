export const GETTING_READY = "Getting your agent ready…"

export const HOLD_AFTER_MS = 400

export const isHeld = (sentAt: number | undefined, now: number) => sentAt !== undefined && now - sentAt >= HOLD_AFTER_MS

export const holdDelay = (sentAt: number, now: number) => Math.max(0, HOLD_AFTER_MS - (now - sentAt))
