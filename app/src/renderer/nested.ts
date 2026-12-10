import type { Entry, Item } from "../generated/mozaic_ui.ts"

type Section = "pick" | "more" | "detail"

export const isNested = ({ menu }: Pick<Item, "menu">) =>
  menu.some(({ does }) => does._tag === "submenu" || does._tag === "heading" || does._tag === "detail")

const sectionOf = ({ does }: Entry): Section =>
  does._tag === "submenu" ? "more" : does._tag === "detail" ? "detail" : "pick"

export const opensSection = (entry: Entry, before: Entry | undefined) =>
  before !== undefined && (entry.does._tag === "heading" || sectionOf(entry) !== sectionOf(before))
