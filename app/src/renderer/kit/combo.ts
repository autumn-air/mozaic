export type ComboChoice = {
  readonly value: string
  readonly name: string
  readonly description: string | null
  readonly group: string | null
}

const holds = (choice: ComboChoice, words: string) =>
  [choice.name, choice.value, choice.description ?? ""].some((text) => text.toLowerCase().includes(words))

export const comboOptions = (choices: readonly ComboChoice[], text: string, saved: string) => {
  const words = text.trim()
  if (words === "" || text === saved) return { listed: choices, typed: null }
  const listed = choices.filter((choice) => holds(choice, words.toLowerCase()))
  return { listed, typed: choices.some(({ value }) => value === words) ? null : words }
}

export const movedActive = (active: number | null, count: number, by: 1 | -1): number | null => {
  if (count === 0) return null
  if (active === null) return by > 0 ? 0 : count - 1
  return (active + by + count) % count
}
