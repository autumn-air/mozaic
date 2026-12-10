export const tip = (text: string | null | undefined) =>
  text == null || text === "" ? {} : { "data-tip": text, "aria-description": text }
