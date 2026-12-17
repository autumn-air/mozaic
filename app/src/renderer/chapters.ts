import type { Noun, Placed, Row } from "./stream.ts"

export type Chapter<T> = {
  readonly _tag: "chapter"
  readonly key: string
  readonly folder: string | null
  readonly items: readonly Placed<T>[]
  readonly gap: number | null
}

export type Grouped<T> = Chapter<T> | Row<T>

type Open<T> = { key: string; folder: string | null; items: Placed<T>[]; gap: number | null; ended: number }

const within = (folder: string, path: string) =>
  path === folder || path.startsWith(folder.endsWith("/") ? folder : `${folder}/`)

const vague = (cwd: string | null, home: string): cwd is null =>
  cwd === null || cwd === "" || (home !== "" && within(cwd, home))

const strays = (folder: string | null, cwd: string | null, home: string) =>
  folder !== null && !vague(cwd, home) && !within(folder, cwd) && !within(cwd, folder)

const closed = <T>({ key, folder, items, gap }: Open<T>): Chapter<T> => ({ _tag: "chapter", key, folder, items, gap })

export const chaptered = <T>(rows: readonly Row<T>[], breakAfter: number, home: string): Grouped<T>[] => {
  const out: (Grouped<T> | Open<T>)[] = []
  let current: Open<T> | null = null
  for (const row of rows) {
    if (row._tag === "divider") {
      current = null
      out.push(row)
      continue
    }
    const { item } = row
    if (item.flat) {
      current = null
      out.push(row)
      continue
    }
    const gap: number | null = current === null ? null : item.at - current.ended
    const stepped: boolean = breakAfter > 0 && gap !== null && gap >= breakAfter
    if (current === null || stepped || strays(current.folder, item.folder, home)) {
      current = { key: item.key, folder: null, items: [], gap: stepped ? gap : null, ended: 0 }
      out.push(current)
    }
    if (current.folder === null && !vague(item.folder, home)) current.folder = item.folder
    current.items.push(item)
    current.ended = Math.max(current.ended, item.ended)
  }
  return out.map((group) => ("_tag" in group ? group : closed(group)))
}

const counted = (count: number, { one, many }: Noun) => `${count} ${count === 1 ? one : many}`

export const titleOf = <T>(chapter: Chapter<T>) =>
  chapter.folder === null ? "Home" : (chapter.folder.split("/").filter(Boolean).at(-1) ?? chapter.folder)

export const summaryOf = <T>(chapter: Chapter<T>, clock: (at: number) => string) => {
  const nouns = [...new Set(chapter.items.map((item) => item.noun))]
  const ran = nouns.map((noun) => {
    const items = chapter.items.filter((item) => item.noun === noun)
    const failed = items.filter((item) => item.failed).length
    const stopped = items.filter((item) => item.stopped).length
    return `${counted(items.length, noun)}${failed > 0 ? `, ${failed} failed` : ""}${stopped > 0 ? `, ${stopped} stopped` : ""}`
  })
  const from = clock(chapter.items[0]?.at ?? 0)
  const to = clock(Math.max(...chapter.items.map((item) => item.ended)))
  return [...ran, from === to ? from : `${from}–${to}`].join(" · ")
}

export const away = (ms: number) => {
  const minutes = Math.round(ms / 60_000)
  if (minutes < 60) return `${minutes}m`
  const hours = Math.floor(minutes / 60)
  if (hours < 24) return minutes % 60 === 0 ? `${hours}h` : `${hours}h ${minutes % 60}m`
  const days = Math.floor(hours / 24)
  return hours % 24 === 0 ? `${days}d` : `${days}d ${hours % 24}h`
}

export const clockOf = (at: number) => new Date(at).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })
