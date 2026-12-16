type Remembered = { readonly key: string; readonly value: string }

export const ICON_KEY = "#icon"

export const rememberedIcon = (values: readonly Remembered[]): string | undefined => {
  const kept = values.find(({ key }) => key === ICON_KEY)
  if (kept === undefined) return undefined
  try {
    const icon: unknown = JSON.parse(kept.value)
    return typeof icon === "string" && icon.length > 0 ? icon : undefined
  } catch {
    return undefined
  }
}
