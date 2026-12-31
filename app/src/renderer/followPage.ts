const SETTLE_MS = 1_000
const APART_MS = 5_000
const LONGEST = 2_048

const SECRET_NAMES = new Set([
  "apikey",
  "auth",
  "authorization",
  "code",
  "jwt",
  "nonce",
  "otp",
  "passwd",
  "pwd",
  "samlrequest",
  "samlresponse",
  "session",
  "sessionid",
  "sid",
  "sig",
  "ticket",
])

const SECRET_ENDINGS = ["token", "secret", "signature", "password", "credential"]

const decoded = (text: string) => {
  try {
    return decodeURIComponent(text)
  } catch {
    return text
  }
}

const isSecret = (name: string) => {
  const plain = decoded(name).toLowerCase().replace(/[-_.]/g, "")
  return SECRET_NAMES.has(plain) || SECRET_ENDINGS.some((ending) => plain.endsWith(ending))
}

const namesOf = (url: URL) =>
  `${url.search}&${url.hash}`
    .split(/[?&#;/]/)
    .filter((part) => part.includes("="))
    .map((part) => part.slice(0, part.indexOf("=")))

export const remembered = (address: string): string | null => {
  const url = URL.parse(address)
  if (url === null || (url.protocol !== "http:" && url.protocol !== "https:")) return null
  if (namesOf(url).some(isSecret)) return null
  url.username = ""
  url.password = ""
  return url.href.length > LONGEST ? null : url.href
}

export type Follower = {
  readonly moved: () => void
  readonly flush: () => void
  readonly stop: () => void
}

export const follower = (from: string, read: () => string, tell: (url: string) => void): Follower => {
  let told = from
  let toldAt = Number.NEGATIVE_INFINITY
  let waiting: ReturnType<typeof setTimeout> | undefined
  const stop = () => {
    clearTimeout(waiting)
    waiting = undefined
  }
  const settled = () => {
    stop()
    const url = remembered(read())
    if (url === null || url === told) return
    told = url
    toldAt = Date.now()
    tell(url)
  }
  return {
    moved: () => {
      waiting ??= setTimeout(settled, Math.max(SETTLE_MS, toldAt + APART_MS - Date.now()))
    },
    flush: () => {
      if (waiting !== undefined) settled()
    },
    stop,
  }
}
