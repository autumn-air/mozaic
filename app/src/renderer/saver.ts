export type Saver = { typed: (text: string) => void; flush: () => void; revert: (text: string) => void }

export const QUIET_MS = 600

export function saver(kept: string, send: (text: string) => Promise<boolean>, quiet = QUIET_MS): Saver {
  let saved = kept
  let latest = kept
  let timer: ReturnType<typeof setTimeout> | undefined
  const flush = () => {
    clearTimeout(timer)
    timer = undefined
    if (latest === saved) return
    const sending = latest
    const before = saved
    saved = sending
    send(sending).then((sent) => {
      if (!sent && saved === sending) saved = before
    })
  }
  const typed = (text: string) => {
    latest = text
    clearTimeout(timer)
    timer = setTimeout(flush, quiet)
  }
  const revert = (text: string) => {
    latest = text
    flush()
  }
  return { typed, flush, revert }
}
