export type Claimed = { readonly block: string; readonly claude: string }

export const claudeOf = (claimed: readonly Claimed[], block: string): string | null =>
  claimed.findLast((each) => each.block === block)?.claude ?? null

export const fromClaudeTip = (name: string | null) =>
  name === null ? "Claude ran this command" : `Claude ran this command from ${name}. Click to open it.`
