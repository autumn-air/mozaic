const TYPING = "textarea, input, [contenteditable='true'], [contenteditable='']"

const ATTRIBUTE = "data-nav"

const KEYS = "keys"

export const isTyping = (target: EventTarget | null) => target instanceof Element && target.matches(TYPING)

export const startsTyping = (event: KeyboardEvent) =>
  event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey && isTyping(event.target)

export const installKeyNav = (root: HTMLElement = document.documentElement, target: Document = document) => {
  const on = () => root.setAttribute(ATTRIBUTE, KEYS)
  const off = () => root.removeAttribute(ATTRIBUTE)
  const onKey = (event: KeyboardEvent) => {
    if (event.key === "Tab") on()
    else if (startsTyping(event)) off()
  }
  target.addEventListener("keydown", onKey, true)
  target.addEventListener("pointerdown", off, true)
  return () => {
    target.removeEventListener("keydown", onKey, true)
    target.removeEventListener("pointerdown", off, true)
    off()
  }
}
