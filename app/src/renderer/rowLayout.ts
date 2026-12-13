export const rowClass = (actions: number, answering: boolean) =>
  actions === 0 ? "flow-row" : answering && actions > 1 ? "flow-row with-actions answering" : "flow-row with-actions"

export const entryRowClass = (iconed: boolean, actions: number, answering: boolean) =>
  ["listing-row", iconed ? "iconed" : null, answering && actions > 1 ? "answering" : null].filter(Boolean).join(" ")
