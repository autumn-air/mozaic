export const EDITS = ["cut", "copy", "paste", "selectAll"] as const

export type Edit = (typeof EDITS)[number]

export const isEdit = (action: unknown): action is Edit => EDITS.some((edit) => edit === action)
