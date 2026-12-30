import { SKETCH_ANSWER, SKETCH_PRESS, SKETCH_PRESSED } from "./hosts.ts"

export type Answer = "once" | "always" | "cancel"

export type Relay = {
  readonly id: string
  readonly request: string
  readonly payload: string
  readonly strm: string | null
  readonly what: string
  readonly detail: string
  readonly button: string
  readonly ticket: string
  readonly how: Answer | null
  readonly given: boolean
}

const SENT = ["id", "request", "payload", "strm", "what", "detail", "button", "ticket", "field", "_typed", "how"]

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
  const filled = Object.entries(sent).filter(([key]) => !SENT.includes(key))
  for (const [key, value] of filled) inner[key] = value
  return {
    id,
    request: original,
    payload: JSON.stringify(inner),
    strm: text(sent.strm),
    what: text(sent.what) ?? original,
    detail: text(sent.detail) ?? "",
    button: text(sent.button) ?? "",
    ticket: text(sent.ticket) ?? "",
    how: answer(sent.how),
    given: field !== null || filled.length > 0,
  }
}

export const asked = ({ id, request, payload, strm, what, detail, button, given }: Relay) =>
  JSON.stringify({ id, request, payload, strm, what, detail, button, given })

export const answering = ({ ticket, how }: Relay) => JSON.stringify({ ticket, how })

export const settled = async (
  relay: Relay,
  ask: (type: string, payload: string) => Promise<unknown>,
): Promise<boolean> => {
  if (relay.how === null) return (await ask(SKETCH_PRESSED, asked(relay))) === true
  await ask(SKETCH_ANSWER, answering(relay))
  return relay.how !== "cancel"
}
