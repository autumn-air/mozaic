export const quoted = (text: string) => `'${text.replaceAll("'", "'\\''")}'`

export const ranAs = (command: string, text: string) => `${command} ${quoted(text)}`

export const noted = (text: string, at: Date) => {
  const day = at.toLocaleDateString([], { year: "numeric", month: "short", day: "numeric" })
  const time = at.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })
  return `\n## ${day}, ${time}\n\n${text.trim()}\n`
}
