export type Named = { readonly id: string; readonly name: string }

export type MenuLists = {
  readonly workspaces: readonly Named[]
  readonly rails: readonly string[]
  readonly themes: readonly Named[]
  readonly theme: string
  readonly stoppable: boolean
}

export const NO_LISTS: MenuLists = { workspaces: [], rails: [], themes: [], theme: "", stoppable: false }

const isNamed = (value: unknown): value is Named =>
  typeof value === "object" &&
  value !== null &&
  typeof (value as { id?: unknown }).id === "string" &&
  typeof (value as { name?: unknown }).name === "string"

const everyOf = <T>(value: unknown, is: (each: unknown) => each is T): value is readonly T[] =>
  Array.isArray(value) && value.every(is)

const isText = (value: unknown): value is string => typeof value === "string"

export const isMenuLists = (value: unknown): value is MenuLists =>
  typeof value === "object" &&
  value !== null &&
  everyOf((value as { workspaces?: unknown }).workspaces, isNamed) &&
  everyOf((value as { rails?: unknown }).rails, isText) &&
  everyOf((value as { themes?: unknown }).themes, isNamed) &&
  isText((value as { theme?: unknown }).theme) &&
  typeof (value as { stoppable?: unknown }).stoppable === "boolean"

export const OPEN_WORKSPACE = "open-workspace:"

export const THEME = "theme:"

export const idAfter = (prefix: string, command: string) =>
  command.startsWith(prefix) ? command.slice(prefix.length) : null
