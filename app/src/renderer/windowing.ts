export const ROWS_PER_PAGE = 100

export const shownRows = (limit: number, total: number) => Math.min(limit, total)

export const hiddenRows = (limit: number, total: number) => Math.max(0, total - limit)

export const grown = (limit: number, total: number, page = ROWS_PER_PAGE) => shownRows(limit + page, total)

export const startsAt = (total: number, page = ROWS_PER_PAGE) => Math.min(page, total)

export const moreLabel = (hidden: number, page = ROWS_PER_PAGE) => `Show ${Math.min(hidden, page)} more of ${hidden}`

export const lastRows = <T>(rows: readonly T[], limit: number): readonly T[] =>
  rows.slice(Math.max(0, rows.length - limit))
