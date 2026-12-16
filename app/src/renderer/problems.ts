import type { ToWindow } from "../generated/mozaic_window.ts"

export const problemOf = (message: ToWindow, stream: string): string | undefined => {
  if (message._tag === "error" && message.id === null) return message.reason
  if (message._tag !== "notice" || (message.strm !== null && message.strm !== stream)) return undefined
  return message.failed ? `${message.pkg} stopped: ${message.reason}` : `${message.pkg}: ${message.reason}`
}

export const homeless = (text: string, home: string) => (home === "" ? text : text.replaceAll(`${home}/`, "~/"))

export const firstLine = (text: string) => {
  const [first = "", ...rest] = text.split("\n")
  return { first, rest: rest.join("\n") }
}

export type Said = { readonly code: boolean; readonly text: string; readonly from: number }

export const codeSpans = (text: string): readonly Said[] => {
  let from = 0
  return text
    .split(/(`[^`\n]+`)/)
    .filter((part) => part !== "")
    .map((part) => {
      const at = from
      from += part.length
      return part.length > 2 && part.startsWith("`") && part.endsWith("`")
        ? { code: true, text: part.slice(1, -1), from: at }
        : { code: false, text: part, from: at }
    })
}

export const couldntDraw = (name: string | null | undefined) =>
  name ? `${name} couldn't draw this page` : "This page couldn't be drawn"

export const askToFix = (title: string, details: string) =>
  `${title}. Find out why and fix it. What Mozaic said:\n\n${details}`

export const copiedError = (plain: string, where: string | undefined, details: string | null) =>
  [plain, where ? `Where: ${where}` : null, details === null ? null : `\n${details}`]
    .filter((part) => part !== null)
    .join("\n")

export const stoppedTitle = (name: string | null | undefined) =>
  name ? `${name}'s panel stopped` : "This panel stopped"

export const crashDetails = (error: unknown, stack: string | null | undefined) => {
  const said = error instanceof Error ? `${error.name}: ${error.message}` : String(error)
  return stack ? `${said}${stack.trimEnd()}` : said
}

export const BLOCK_STOPPED = "This block stopped"

export const AGENT_DOWN = "Your agent can't start yet"

export const agentDownReason = (problem: string | undefined) => {
  if (problem === undefined || !problem.startsWith(AGENT_DOWN)) return null
  return problem.slice(AGENT_DOWN.length).replace(/^:\s*/, "")
}
