import type { BarItem } from "../generated/mozaic_ui.ts"

export const STOP = "stop"

export const WAITING = "waiting"

const STATUS: ReadonlySet<string> = new Set(["opened", "progress", WAITING, "running"])

const ACTIONS: ReadonlyArray<string> = ["pause", "resume", STOP]

export type BarRows = {
  status: ReadonlyArray<BarItem>
  actions: ReadonlyArray<BarItem>
  end: ReadonlyArray<BarItem>
}

export const splitBar = (items: ReadonlyArray<BarItem>): BarRows => ({
  status: items.filter((item) => STATUS.has(item.key)),
  actions: ACTIONS.flatMap((key) => items.filter((item) => item.key === key)),
  end: items.filter((item) => !STATUS.has(item.key) && !ACTIONS.includes(item.key)),
})
