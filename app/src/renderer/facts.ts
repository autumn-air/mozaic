import type { Block, Fact } from "../generated/mozaic_ui.ts"

export const valueClass = ({ tone, quoted }: Fact) =>
  [tone ?? "", quoted === true ? "quoted" : ""].filter(Boolean).join(" ") || undefined

export const besideOthers = (block: Block) => block._tag === "facts" && block.rows !== true

const PASSED = " · passed with Next"

export const withAside = (value: string): { text: string; aside: string | null } =>
  value.endsWith(PASSED) ? { text: value.slice(0, -PASSED.length), aside: PASSED } : { text: value, aside: null }
