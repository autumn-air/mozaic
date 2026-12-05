import type { Block } from "../generated/mozaic_ui.ts"

export const SEGMENTS_UP_TO = 4

const isButton = (block: Block | undefined) => block?._tag === "action" || block?._tag === "primary"

export const buttonRun = (blocks: readonly Block[], at: number) => {
  let end = at
  while (isButton(blocks[end])) end++
  return end - at
}

export const segmented = (options: number, flag: boolean | null | undefined) =>
  options >= 2 && (flag ?? options <= SEGMENTS_UP_TO)
