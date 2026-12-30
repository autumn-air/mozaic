import { SKETCH_ALLOW, SKETCH_ASKING, SKETCH_DISMISS, SKETCH_PRESS } from "./hosts.ts"

export type Answer = "once" | "always" | "cancel"

export type Relay = {
  readonly id: string
  readonly request: string
  readonly payload: string
  readonly strm: string | null
  readonly what: string
  readonly detail: string
  readonly how: Answer | null
}

export const ALLOW = SKETCH_ALLOW

export const DISMISS = SKETCH_DISMISS

export const ASKING = SKETCH_ASKING

const SENT = ["id", "request", "payload", "strm", "what", "detail", "field", "_typed", "how"]

const text = (value: unknown): string | null => (typeof value === "string" ? value : null)

const answer = (value: unknown): Answer | null =>
  value === "once" || value === "always" || value === "cancel" ? value : null

export const relayed = (request: string, payload: string): Relay | null => {
  if (request !== SKETCH_PRESS) return null
  const sent: Record<string, unknown> = JSON.parse(payload)
  const id = text(sent.id)
  const original = text(sent.request)
  if (id === null || original === null) return null
  const inner: Record<string, unknown> = JSON.parse(text(sent.payload) ?? "{}")
  const field = text(sent.field)
  if (field !== null && typeof sent._typed === "string") inner[field] = sent._typed
  for (const [key, value] of Object.entries(sent)) if (!SENT.includes(key)) inner[key] = value
  return {
    id,
    request: original,
    payload: JSON.stringify(inner),
    strm: text(sent.strm),
    what: text(sent.what) ?? original,
    detail: text(sent.detail) ?? "",
    how: answer(sent.how),
  }
}

export const asked = ({ id, request, payload, strm, what, detail }: Relay) =>
  JSON.stringify({ id, request, payload, strm, what, detail })

export const ofId = ({ id }: Relay) => JSON.stringify({ id })
