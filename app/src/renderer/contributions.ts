import type { OfferedContribution } from "../generated/mozaic_window.ts"

export const decodedTables = <A>(tables: readonly OfferedContribution[], decode: (table: unknown) => A) =>
  tables.flatMap(({ pkg, table }) => {
    try {
      return [{ pkg, value: decode(JSON.parse(table)) }]
    } catch {
      return []
    }
  })
