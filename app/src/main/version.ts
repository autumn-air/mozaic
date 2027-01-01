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
