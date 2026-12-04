export const grouped = <C extends { readonly group: string | null }>(choices: readonly C[]) => {
  const groups: { group: string | null; choices: C[] }[] = []
  for (const choice of choices) {
    const last = groups.at(-1)
    if (last && last.group === choice.group) last.choices.push(choice)
    else groups.push({ group: choice.group, choices: [choice] })
  }
  return groups
}
