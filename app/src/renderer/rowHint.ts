import { clockOf } from "./chapters.ts"

export const hintOf = (place: string | undefined, detail: string | null, at: bigint | null, closed = false) => {
  const parts = [place, detail, at === null ? undefined : clockOf(Number(at)), closed ? "closed" : undefined].filter(
    (part): part is string => part !== undefined && part !== null && part !== "",
  )
  return parts.length === 0 ? null : parts.join(" · ")
}
