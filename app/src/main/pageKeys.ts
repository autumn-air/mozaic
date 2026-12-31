export type PageKey = "find" | "next" | "previous"

type Input = {
  readonly type: string
  readonly key: string
  readonly meta: boolean
  readonly shift: boolean
  readonly alt: boolean
  readonly control: boolean
}

export const pageKey = ({ type, key, meta, shift, alt, control }: Input, finding: boolean): PageKey | null => {
  if (type !== "keyDown" || !meta || alt || control) return null
  const pressed = key.toLowerCase()
  if (pressed === "f") return shift ? null : "find"
  if (pressed === "g" && finding) return shift ? "previous" : "next"
  return null
}
