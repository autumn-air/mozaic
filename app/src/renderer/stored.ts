import { Schema } from "effect"
import { Content } from "../generated/mozaic_ui.ts"

export type StoredDrawing = { readonly blocks: Content } | { readonly problem: string }

export const CLEARED = "What this draws was cleared from storage."

const decode = Schema.decodeUnknownSync(Schema.fromJsonString(Content))

export const storedDrawing = (text: string | null): StoredDrawing => {
  if (text === null) return { problem: CLEARED }
  try {
    return { blocks: decode(text) }
  } catch (error) {
    return { problem: `It isn't blocks Mozaic can draw: ${error instanceof Error ? error.message : error}` }
  }
}
