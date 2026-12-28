import type { Action, Block } from "../generated/mozaic_ui.ts"

export type ActionFailure = {
  readonly key: string
  readonly form: boolean
  readonly text: string
  readonly retry: () => void
}

export const exactKey = ({ label, request, payload }: Action) => `${label}\n${request}\n${payload}`

export const looseKey = ({ label, request }: Action) => `${label}\n${request}`

export const failureKey = (action: Action, form: boolean) => (form ? looseKey(action) : exactKey(action))

export const failureAfter = (
  before: ActionFailure | undefined,
  key: string,
  form: boolean,
  failed: string | undefined,
  retry: () => void,
): ActionFailure | undefined => {
  if (failed !== undefined) return { key, form, text: failed, retry }
  return before?.key === key ? undefined : before
}

export const failedIn = (failure: ActionFailure | undefined, actions: readonly Action[]) =>
  failure !== undefined && actions.some((action) => failureKey(action, failure.form) === failure.key)

const actionsOf = (block: Block): readonly Action[] => {
  if (block._tag === "action" || block._tag === "back" || block._tag === "primary") return [block]
  if (block._tag === "listing")
    return [...block.entries.flatMap(({ actions }) => actions), ...(block.selectable?.actions ?? [])]
  if (block._tag === "table")
    return [...(block.cells ?? []).flatMap(({ actions }) => actions), ...(block.selectable?.actions ?? [])]
  if (block._tag === "form") return block.buttons
  if (block._tag === "conflict") return block.take
  return []
}

export const placedBeside = (failure: ActionFailure, blocks: readonly Block[]) =>
  blocks.some((block) => failedIn(failure, actionsOf(block)))
