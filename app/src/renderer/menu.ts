import { useEffect, useEffectEvent } from "react"
import { isDirection } from "./canvas.ts"
import { closeTopOverlay } from "./overlays.ts"

export const CLOSE = "close"

export const OPEN_SETTINGS = "open-settings"

export const NEW_TERMINAL_COMMAND = "new-terminal"

export const askMenuCommand = (command: string) => window.postMessage({ menu: command }, "*")

export const askNewTerminalTyping = (text: string) => window.postMessage({ menu: NEW_TERMINAL_COMMAND, text }, "*")

export const menuTextOf = (data: unknown) =>
  typeof data === "object" && data !== null && "text" in data && typeof data.text === "string" ? data.text : undefined

type MaybeCloser = () => boolean

const beneath = new Set<MaybeCloser>()

export const menuOf = (data: unknown) =>
  typeof data === "object" && data !== null && "menu" in data && typeof data.menu === "string" ? data.menu : null

export const isMenu = (data: unknown, command: string) => menuOf(data) === command

export const panelArranged = (command: string) => {
  const [, how, direction] = /^(move|resize)-(left|right|up|down)$/.exec(command) ?? []
  return how === undefined || !isDirection(direction) ? null : { resize: how === "resize", direction }
}

export const panelSnapped = (command: string) => {
  const direction = /^snap-(left|right|up|down)$/.exec(command)?.[1]
  return isDirection(direction) ? direction : null
}

export const workspaceNumbered = (command: string) => {
  const number = /^workspace-([1-9])$/.exec(command)?.[1]
  return number === undefined ? null : Number(number) - 1
}

addEventListener("message", (event) => {
  if (event.source !== window || !isMenu(event.data, CLOSE)) return
  if (closeTopOverlay()) return
  for (const close of beneath) if (close()) break
})

export const useMenuCommands = (run: (command: string, text?: string) => void) => {
  const ran = useEffectEvent(run)
  useEffect(() => {
    const heard = (event: MessageEvent) => {
      const command = event.source === window ? menuOf(event.data) : null
      if (command !== null) ran(command, menuTextOf(event.data))
    }
    addEventListener("message", heard)
    return () => removeEventListener("message", heard)
  }, [])
}

export const useCloses = (close: MaybeCloser) => {
  const run = useEffectEvent(close)
  useEffect(() => {
    const entry = () => run()
    beneath.add(entry)
    return () => {
      beneath.delete(entry)
    }
  }, [])
}
