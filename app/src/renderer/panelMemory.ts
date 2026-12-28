import { type Kept, keptOf, withKept } from "./kept.ts"

export type Scroll = { readonly top: number; readonly left: number }

export type Sorting = { readonly column: number; readonly descending: boolean }

export type Cursor = { readonly path: string; readonly anchor: number; readonly head: number }

export type Memory = {
  readonly scrolls?: Readonly<Record<string, Scroll>>
  readonly cursor?: Cursor
  readonly scale?: number
  readonly folds?: Readonly<Record<string, boolean>>
  readonly choices?: Readonly<Record<string, boolean>>
  readonly sorts?: Readonly<Record<string, Sorting>>
}

export type Memories = Kept<Memory>

export type Storing = Pick<Storage, "getItem" | "setItem">

const STORED = "mozaic-panel-memory"

const SAVE_AFTER_MS = 250

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value)

const isScroll = (value: unknown): value is Scroll =>
  isRecord(value) && Number.isFinite(value.top) && Number.isFinite(value.left)

const isCursor = (value: unknown): value is Cursor =>
  isRecord(value) && typeof value.path === "string" && Number.isInteger(value.anchor) && Number.isInteger(value.head)

const isSorting = (value: unknown): value is Sorting =>
  isRecord(value) && Number.isInteger(value.column) && typeof value.descending === "boolean"

const memoryFrom = (value: unknown): Memory | undefined => {
  if (!isRecord(value)) return undefined
  const scrolls = isRecord(value.scrolls)
    ? Object.fromEntries(Object.entries(value.scrolls).filter(([, each]) => isScroll(each)))
    : {}
  const scale = typeof value.scale === "number" && Number.isFinite(value.scale) ? value.scale : undefined
  const folds = isRecord(value.folds)
    ? Object.fromEntries(Object.entries(value.folds).filter(([, each]) => each === true))
    : {}
  const choices = isRecord(value.choices)
    ? Object.fromEntries(Object.entries(value.choices).filter(([, each]) => typeof each === "boolean"))
    : {}
  const sorts = isRecord(value.sorts)
    ? Object.fromEntries(Object.entries(value.sorts).filter(([, each]) => isSorting(each)))
    : {}
  const memory: Memory = {
    ...(Object.keys(sorts).length > 0 ? { sorts: sorts as Record<string, Sorting> } : {}),
    ...(Object.keys(choices).length > 0 ? { choices: choices as Record<string, boolean> } : {}),
    ...(Object.keys(folds).length > 0 ? { folds: folds as Record<string, boolean> } : {}),
    ...(Object.keys(scrolls).length > 0 ? { scrolls: scrolls as Record<string, Scroll> } : {}),
    ...(isCursor(value.cursor) ? { cursor: value.cursor } : {}),
    ...(scale !== undefined && scale !== 1 ? { scale } : {}),
  }
  return Object.keys(memory).length === 0 ? undefined : memory
}

export const decoded = (stored: string | null): Memories => {
  try {
    const value: unknown = stored === null ? null : JSON.parse(stored)
    if (!isRecord(value)) return {}
    return Object.fromEntries(
      Object.entries(value).flatMap(([panel, each]) => {
        const memory = memoryFrom(each)
        return memory === undefined ? [] : [[panel, memory] as const]
      }),
    )
  } catch {
    return {}
  }
}

export const encoded = (memories: Memories) => JSON.stringify(memories)

export const remembered = (memories: Memories, panel: string, patch: Memory): Memories => {
  const had = memories[panel] ?? {}
  const next = memoryFrom({
    ...had,
    ...patch,
    scrolls: { ...had.scrolls, ...patch.scrolls },
    folds: { ...had.folds, ...patch.folds },
    choices: { ...had.choices, ...patch.choices },
    sorts: { ...had.sorts, ...patch.sorts },
  })
  return withKept(memories, panel, next)
}

export type PanelMemory = {
  readonly recall: (panel: string) => Memory
  readonly remember: (panel: string, patch: Memory) => void
  readonly forgetOutside: (live: readonly string[]) => void
  readonly subscribe: (listener: () => void) => () => void
  readonly flush: () => void
}

export const panelMemory = (storage: Storing, stored = STORED): PanelMemory => {
  let memories = decoded(storage.getItem(stored))
  let waiting: ReturnType<typeof setTimeout> | undefined
  const listeners = new Set<() => void>()
  const flush = () => {
    clearTimeout(waiting)
    waiting = undefined
    storage.setItem(stored, encoded(memories))
  }
  const changed = () => {
    waiting ??= setTimeout(flush, SAVE_AFTER_MS)
    for (const listener of listeners) listener()
  }
  return {
    recall: (panel) => memories[panel] ?? {},
    remember: (panel, patch) => {
      const next = remembered(memories, panel, patch)
      if (JSON.stringify(next[panel]) === JSON.stringify(memories[panel])) return
      memories = next
      changed()
    },
    forgetOutside: (live) => {
      const next = keptOf(memories, live)
      if (Object.keys(next).length === Object.keys(memories).length) return
      memories = next
      changed()
    },
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    flush,
  }
}
