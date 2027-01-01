export type Version = {
  readonly numbers: readonly [number, number, number]
  readonly prerelease: readonly string[]
  readonly build: string
}

const LONGEST = 256
const NUMBER = "0|[1-9]\\d*"
const PRERELEASE = `(?:${NUMBER}|\\d*[a-zA-Z-][0-9a-zA-Z-]*)`
const BUILD = "[0-9a-zA-Z-]+"
const SEMVER = new RegExp(
  `^(${NUMBER})\\.(${NUMBER})\\.(${NUMBER})(?:-(${PRERELEASE}(?:\\.${PRERELEASE})*))?(?:\\+(${BUILD}(?:\\.${BUILD})*))?$`,
)

export const parseVersion = (text: string): Version | null => {
  const parts = text.length <= LONGEST ? SEMVER.exec(text) : null
  if (!parts) return null
  const [, major, minor, patch, prerelease, build] = parts
  return {
    numbers: [Number(major), Number(minor), Number(patch)],
    prerelease: prerelease?.split(".") ?? [],
    build: build ?? "",
  }
}

export const OWN_VERSION = process.env.MOZAIC_VERSION ?? ""

const isNumber = (part: string) => /^\d+$/.test(part)

const compareNumbers = (one: string, other: string) =>
  one.length - other.length || (one === other ? 0 : one < other ? -1 : 1)

const compareParts = (one: string, other: string) => {
  if (isNumber(one) && isNumber(other)) return compareNumbers(one, other)
  if (isNumber(one) !== isNumber(other)) return isNumber(one) ? -1 : 1
  return one === other ? 0 : one < other ? -1 : 1
}

const firstDifference = (differences: readonly number[]) => differences.find((difference) => difference !== 0) ?? 0

const comparePrereleases = (one: readonly string[], other: readonly string[]) => {
  if (one.length === 0 || other.length === 0) return other.length - one.length
  const shared = one.slice(0, other.length).map((part, at) => compareParts(part, other[at] ?? ""))
  return firstDifference([...shared, one.length - other.length])
}

export const compareVersions = (one: Version, other: Version) =>
  firstDifference([
    ...one.numbers.map((number, at) => number - (other.numbers[at] ?? 0)),
    comparePrereleases(one.prerelease, other.prerelease),
  ])

export type Running =
  | { readonly kind: "said"; readonly text: string }
  | { readonly kind: "silent" }
  | { readonly kind: "unknown" }

export type Origin = "app" | "elsewhere"

export type Newer = { readonly own: string; readonly running: string; readonly from: Origin }

export type VersionStep =
  | { readonly kind: "build" | "replace" | "ask" }
  | { readonly kind: "unreadable"; readonly text: string }
  | { readonly kind: "newer"; readonly newer: Newer }

type Found = { readonly own: string | null; readonly running: Running; readonly from: Origin }

const withoutBuild = (text: string) => text.replace(/\+.*$/, "")

const olderStep = (from: Origin): VersionStep => ({ kind: from === "app" ? "replace" : "ask" })

export const versionStep = ({ own, running, from }: Found): VersionStep => {
  const ownVersion = parseVersion(own ?? "")
  if (own === null || ownVersion === null || running.kind === "unknown") return { kind: "build" }
  if (running.kind === "silent") return olderStep(from)
  const { text } = running
  const version = parseVersion(text)
  if (version === null) return { kind: "unreadable", text }
  const difference = compareVersions(version, ownVersion)
  if (difference === 0) return { kind: "build" }
  if (difference < 0) return olderStep(from)
  return { kind: "newer", newer: { own: withoutBuild(own), running: withoutBuild(text), from } }
}

export const newerDialog = ({ own, running, from }: Newer) => {
  const [where, instead] =
    from === "app"
      ? ["", "Quit this one and open the newer app."]
      : [" from a checkout", "Quit this one, or run mozaic stop in that checkout and open this one again."]
  return {
    message: "A newer Mozaic is already running",
    detail: `Mozaic ${running} is running in the background${where}, and this is Mozaic ${own}. ${instead} If you open this one anyway, some things may not work.`,
  }
}
