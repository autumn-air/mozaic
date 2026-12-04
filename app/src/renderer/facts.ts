import type { Block, Fact } from "../generated/mozaic_ui.ts"

export const valueClass = ({ tone, quoted }: Fact) =>
  [tone ?? "", quoted === true ? "quoted" : ""].filter(Boolean).join(" ") || undefined

export const besideOthers = (block: Block) => block._tag === "facts" && block.rows !== true
