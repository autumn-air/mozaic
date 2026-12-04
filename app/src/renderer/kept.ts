export type Kept<A> = Readonly<Record<string, A>>

const keeping = <A>(kept: Kept<A>, still: (stream: string) => boolean): Kept<A> =>
  Object.fromEntries(Object.entries(kept).filter(([stream]) => still(stream)))

export const withKept = <A>(kept: Kept<A>, stream: string, value: A | undefined): Kept<A> =>
  value === undefined ? keeping(kept, (each) => each !== stream) : { ...kept, [stream]: value }

export const keptOf = <A>(kept: Kept<A>, open: readonly string[]): Kept<A> => {
  const still = new Set(open)
  return keeping(kept, (stream) => still.has(stream))
}
