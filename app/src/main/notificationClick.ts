export const SHOW_INBOX = "show-inbox"

type Window = {
  readonly show: () => void
  readonly focus: () => void
  readonly webContents: { readonly send: (channel: string, command: string) => void }
}

export const openedByNotification = (window: Window) => {
  window.show()
  window.focus()
  window.webContents.send("menu", SHOW_INBOX)
}
