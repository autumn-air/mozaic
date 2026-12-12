export const rowClass = (actions: number, answering: boolean) =>
  actions === 0 ? "flow-row" : answering && actions > 1 ? "flow-row with-actions answering" : "flow-row with-actions"
