export const searched = (query: string, texts: readonly string[]): boolean | null => {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  if (words.length === 0) return null
  const haystack = texts.join(" ").toLowerCase()
  return words.every((word) => haystack.includes(word))
}
