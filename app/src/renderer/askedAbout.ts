const IN_EXTENSION = "{ in extension}"

export const extensionOf = (kind: string | null | undefined): string | null => {
  const name = (kind ?? "").split("/")[0]?.split(":").pop() ?? ""
  return name === "" ? null : name
}

export const extensionOfPanel = (
  selection: { readonly panel: string; readonly about?: string | null },
  kinds: ReadonlyMap<string, string>,
): string | null => extensionOf(selection.about ?? kinds.get(selection.panel))

export const extensionOfFront = (
  panels: readonly { readonly panel: string; readonly kind: string }[],
  front: readonly string[],
): string | null => extensionOf(panels.find(({ panel }) => front.includes(panel))?.kind)

export const askedAbout = (text: string, extension: string | null): string =>
  text.replace(IN_EXTENSION, extension === null ? "" : ` in ${extension}`)
