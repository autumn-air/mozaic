export type HelpItem = { readonly command: string; readonly label: string }

const SMALL = new Set(["a", "an", "and", "as", "at", "but", "by", "for", "in", "of", "on", "or", "the", "to", "with"])

export const menuTitle = (label: string) =>
  label
    .split(" ")
    .map((word, at) => (at > 0 && SMALL.has(word) ? word : `${word.charAt(0).toUpperCase()}${word.slice(1)}`))
    .join(" ")

const isHelpItem = (item: unknown): item is HelpItem =>
  typeof item === "object" &&
  item !== null &&
  typeof (item as { command?: unknown }).command === "string" &&
  typeof (item as { label?: unknown }).label === "string"

export const isHelpItems = (items: unknown): items is readonly HelpItem[] =>
  Array.isArray(items) && items.every(isHelpItem)
