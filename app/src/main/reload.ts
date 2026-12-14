import { createHash } from "node:crypto"
import fs from "node:fs"
import path from "node:path"

export const MAIN_FILE = "main.cjs"

export const QUIET_AFTER_MS = 10_000

const SETTLE_MS = 300

export type Fingerprint = { readonly main: string; readonly window: string }

export type Change = "nothing" | "reload" | "restart"

const filesIn = (dist: string, folder = ""): string[] =>
  fs
    .readdirSync(path.join(dist, folder), { withFileTypes: true })
    .flatMap((entry) => {
      const name = path.posix.join(folder, entry.name)
      return entry.isDirectory() ? filesIn(dist, name) : [name]
    })
    .sort()

const digest = (dist: string, names: readonly string[]) => {
  const hash = createHash("sha256")
  for (const name of names)
    hash
      .update(name)
      .update("\0")
      .update(fs.readFileSync(path.join(dist, name)))
      .update("\0")
  return hash.digest("hex")
}

export const readFingerprint = (dist: string): Fingerprint | null => {
  try {
    const names = filesIn(dist)
    if (!names.includes(MAIN_FILE) || !names.includes("index.html")) return null
    return {
      main: digest(dist, [MAIN_FILE]),
      window: digest(
        dist,
        names.filter((name) => name !== MAIN_FILE),
      ),
    }
  } catch {
    return null
  }
}

export const whatChanged = (loaded: Fingerprint, now: Fingerprint): Change => {
  if (loaded.main !== now.main) return "restart"
  return loaded.window === now.window ? "nothing" : "reload"
}

export type Moment = {
  readonly now: number
  readonly lastActive: number
  readonly focused: boolean
}

export const isQuiet = ({ now, lastActive, focused }: Moment) => !focused || now - lastActive >= QUIET_AFTER_MS

export type Step = "wait" | "reload" | "restart" | "drop"

export const nextStep = (loaded: Fingerprint, now: Fingerprint | null, moments: readonly Moment[]): Step => {
  const change = now === null ? "nothing" : whatChanged(loaded, now)
  if (change === "nothing") return "drop"
  return moments.every(isQuiet) ? change : "wait"
}

export const watchBuilds = (appPath: string, changed: () => void) => {
  let settling: ReturnType<typeof setTimeout> | undefined
  try {
    const watcher = fs.watch(appPath, (_, name) => {
      if (name !== null && !name.startsWith("dist")) return
      clearTimeout(settling)
      settling = setTimeout(changed, SETTLE_MS)
    })
    watcher.on("error", () => watcher.close())
    return () => {
      clearTimeout(settling)
      watcher.close()
    }
  } catch {
    return () => {}
  }
}
