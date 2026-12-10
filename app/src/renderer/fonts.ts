type LocalFont = { readonly family: string }

type Measure = (family: string, text: string) => number

export const FONT_SAMPLE = "Aa 0O"

export const MONOSPACE = "Monospace"

export const OTHER_FONTS = "Other fonts"

export const fontFace = (family: string) => `${JSON.stringify(family)}, var(--font-ui)`

export const familiesOf = (fonts: readonly LocalFont[]): readonly string[] =>
  [...new Set(fonts.map(({ family }) => family))].sort((one, other) => one.localeCompare(other))

export const isMonospace = (measure: Measure, family: string) => measure(family, "iiiiii") === measure(family, "WWWWWW")

export const fontGroups = (families: readonly string[], measure: Measure) => {
  const mono = families.filter((family) => isMonospace(measure, family))
  return [
    ...mono.map((family) => ({ family, group: MONOSPACE })),
    ...families.filter((family) => !mono.includes(family)).map((family) => ({ family, group: OTHER_FONTS })),
  ]
}

const canvasMeasure = (): Measure => {
  const context = document.createElement("canvas").getContext("2d")
  return (family, text) => {
    if (!context) return 0
    context.font = `16px ${JSON.stringify(family)}, serif`
    return context.measureText(text).width
  }
}

let known: ReturnType<typeof fontGroups> = []

export const installedFonts = async () => {
  const query = Reflect.get(window, "queryLocalFonts") as (() => Promise<readonly LocalFont[]>) | undefined
  if (known.length > 0 || query === undefined) return known
  try {
    known = fontGroups(familiesOf(await query.call(window)), canvasMeasure())
  } catch {
    known = []
  }
  return known
}
