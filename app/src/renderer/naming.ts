export const numbered = <K>(names: readonly (readonly [K, string | null])[]): ReadonlyMap<K, string | null> => {
  const seen = new Map<string, number>()
  return new Map(
    names.map(([key, name]) => {
      if (name === null) return [key, null] as const
      const count = (seen.get(name) ?? 0) + 1
      seen.set(name, count)
      return [key, count === 1 ? name : `${name} ${count}`] as const
    }),
  )
}

export const shownName = (given: string | null | undefined, claude: string | null | undefined, own: string | null) =>
  given ?? claude ?? own
