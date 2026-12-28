import { Option, Schema } from "effect"
import { createContext } from "react"
import { Undo } from "../generated/mozaic_ui.ts"

export type Offer = (undo: Undo, strm: string) => void

export const UndoOffers = createContext<Offer | null>(null)

const DEFAULT_SECONDS = 10

const decoded = Schema.decodeUnknownOption(Undo)

export const undoIn = (value: unknown): Undo | null => {
  if (typeof value !== "object" || value === null || !("undo" in value)) return null
  return Option.getOrNull(decoded(value.undo))
}

export const lifeOf = ({ seconds }: Undo): number => (seconds ?? DEFAULT_SECONDS) * 1000
