import { clockOf } from "./chapters.ts"

export const hintOf = (place: string | undefined, detail: string | null, at: bigint | null) => {
  const parts = [place, detail, at === null ? undefined : clockOf(Number(at))].filter(
    (part): part is string => part !== undefined && part !== null && part !== "",
  )
  return parts.length === 0 ? null : parts.join(" · ")
}
