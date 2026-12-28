export const foldedCrumbs = (widths: readonly number[], room: number, more: number, between: number): number => {
  const count = widths.length
  const total = widths.reduce((sum, width) => sum + width, 0) + between * Math.max(0, count - 1)
  if (count < 3 || total <= room) return 0
  const most = count - 2
  for (let hidden = 1; hidden <= most; hidden++) {
    const shown = (widths[0] ?? 0) + widths.slice(hidden + 1).reduce((sum, width) => sum + width, 0)
    if (shown + more + between * (count - hidden) <= room) return hidden
  }
  return most
}
