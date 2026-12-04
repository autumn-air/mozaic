import { Schema } from "effect"
import { PlacedItem } from "../generated/mozaic_ui.ts"
import type { OfferedContribution } from "../generated/mozaic_window.ts"

const decodePlaced = Schema.decodeUnknownSync(PlacedItem)

export type Placed = {
  readonly pkg: string
  readonly query: string
  readonly order: number
  readonly stream: string
  readonly shownWhile: string | null
}

export const itemsIn = (offered: readonly OfferedContribution[], place: string | null): readonly Placed[] =>
  offered
    .flatMap(({ pkg, table }) => {
      try {
        const item = decodePlaced(JSON.parse(table))
        return item.place === place
          ? [
              {
                pkg,
                query: item.query,
                order: item.order ?? Number.MAX_SAFE_INTEGER,
                stream: item.strm ?? pkg,
                shownWhile: item.shownWhile ?? null,
              },
            ]
          : []
      } catch {
        return []
      }
    })
    .sort((one, other) => one.order - other.order)

export const merged = (payload: string, field: string, value: string): string =>
  JSON.stringify({ ...JSON.parse(payload), [field]: value })
