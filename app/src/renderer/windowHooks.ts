import type { Moment, WindowHook } from "../generated/mozaic_ui.ts"

export type OfferedHook = { readonly pkg: string; readonly value: WindowHook }

export type Sent = { readonly stream: string; readonly request: string }

export const hooksAt = (hooks: readonly OfferedHook[], moment: Moment): readonly Sent[] =>
  hooks
    .filter(({ value }) => value.when === moment)
    .map(({ pkg, value }) => ({ stream: pkg, request: `${pkg}/${value.request}` }))
