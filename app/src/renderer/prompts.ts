export const recalled = (asked: readonly string[], at: number | undefined, step: 1 | -1) => {
  const next = Math.min((at ?? -1) + step, asked.length - 1)
  return next < 0 ? undefined : next
}

export const onFirstLine = (text: string, caret: number) => !text.slice(0, caret).includes("\n")

export const onLastLine = (text: string, caret: number) => !text.slice(caret).includes("\n")

export const unsentAfterSending = (now: string, sent: string) => (now.startsWith(sent) ? now.slice(sent.length) : now)
