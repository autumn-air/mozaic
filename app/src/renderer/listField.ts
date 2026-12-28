import { pickedValues } from "./forms.ts"

export const listValues = pickedValues

export const added = (value: string, typed: string): string => {
  const words = typed
    .split(/[\n,]/)
    .map((word) => word.trim())
    .filter((word) => word !== "")
  return words.length === 0 ? value : JSON.stringify([...listValues(value), ...words])
}

export const keyedWords = (words: readonly string[]) => words.map((word, at) => ({ word, at, key: `${at}:${word}` }))

export const removedAt = (value: string, at: number): string =>
  JSON.stringify(listValues(value).filter((_, index) => index !== at))
