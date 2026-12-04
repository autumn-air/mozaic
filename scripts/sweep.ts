import { readdirSync, rmSync, statSync } from "node:fs"
import path from "node:path"

const TARGET = path.join(import.meta.dir, "..", "target")
const DAY = 86_400_000
const HASHED = /^(.+)-([0-9a-f]{16})(\..*)?$/
const KEPT_BY_HASH = ["deps", "build", ".fingerprint"]
const KEPT_BY_AGE = ["incremental"]

type Entry = { readonly full: string; readonly name: string; readonly at: number }

const entries = (dir: string): readonly Entry[] => {
  try {
    return readdirSync(dir).map((name) => {
      const full = path.join(dir, name)
      return { full, name, at: statSync(full).mtimeMs }
    })
  } catch {
    return []
  }
}

const superseded = (dir: string, cutoff: number) => {
  const hashed = entries(dir).flatMap((entry) => {
    const named = HASHED.exec(entry.name)
    return named?.[1] && named[2] ? [{ ...entry, stem: named[1], hash: named[2] }] : []
  })
  const newest = new Map<string, { readonly hash: string; readonly at: number }>()
  for (const each of hashed) {
    const best = newest.get(each.stem)
    if (!best || each.at > best.at) newest.set(each.stem, { hash: each.hash, at: each.at })
  }
  return hashed.filter((each) => each.at < cutoff && newest.get(each.stem)?.hash !== each.hash)
}

const old = (dir: string, cutoff: number) => entries(dir).filter((entry) => entry.at < cutoff)

const profiles = () => {
  const direct = ["debug", "release"].map((profile) => path.join(TARGET, profile))
  const crossed = entries(TARGET)
    .filter(({ name }) => name.startsWith("wasm32-"))
    .flatMap(({ full }) => entries(full).map((profile) => profile.full))
  return [...direct, ...crossed]
}

const size = (full: string): number => {
  const stat = statSync(full, { throwIfNoEntry: false })
  if (!stat) return 0
  if (!stat.isDirectory()) return stat.size
  return readdirSync(full).reduce((sum, name) => sum + size(path.join(full, name)), 0)
}

const given = process.argv.slice(2)
const dry = given.includes("--dry")
const days = Number(given.find((arg) => arg !== "--dry") ?? 2)
if (!Number.isFinite(days) || days < 0) {
  console.error("usage: bun scripts/sweep.ts [days to keep, 2 by default] [--dry]")
  process.exit(2)
}
const cutoff = Date.now() - days * DAY
const going = profiles().flatMap((profile) => [
  ...KEPT_BY_HASH.flatMap((kind) => superseded(path.join(profile, kind), cutoff)),
  ...KEPT_BY_AGE.flatMap((kind) => old(path.join(profile, kind), cutoff)),
])
let freed = 0
for (const { full } of going) {
  freed += size(full)
  if (!dry) rmSync(full, { recursive: true, force: true })
}
const gigabytes = (freed / 1e9).toFixed(1)
console.log(
  dry
    ? `would sweep ${going.length} stale build files and caches from target, freeing ${gigabytes} GB`
    : `swept ${going.length} stale build files and caches from target, freeing ${gigabytes} GB`,
)
