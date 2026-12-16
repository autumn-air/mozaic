import type { Block } from "../generated/mozaic_ui.ts"

export type ActionFailure = {
  readonly label: string
  readonly text: string
  readonly retry: () => void
}

export const failureAfter = (
  before: ActionFailure | undefined,
  label: string,
  failed: string | undefined,
  retry: () => void,
): ActionFailure | undefined => {
  if (failed !== undefined) return { label, text: failed, retry }
  return before?.label === label ? undefined : before
}

export const buttonLabels = (blocks: readonly Block[]): ReadonlySet<string> =>
  new Set(
    blocks.flatMap((block) =>
      block._tag === "action" || block._tag === "back" || block._tag === "primary" ? [block.label] : [],
    ),
  )
