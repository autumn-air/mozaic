import { useSyncExternalStore } from "react"

export type AlertChoice = { readonly label: string; readonly value: string; readonly cancels?: boolean }

export type Alert = { readonly title: string; readonly detail: string | null; readonly choices: readonly AlertChoice[] }

export type ShownAlert = Alert & { readonly answer: (value: string) => void }

export const CANCEL = "cancel"

const CANCELS: AlertChoice = { label: "Cancel", value: CANCEL, cancels: true }

const listeners = new Set<() => void>()

let shown: ShownAlert | null = null

const show = (next: ShownAlert | null) => {
  shown = next
  for (const listener of listeners) listener()
}

export const ask = (alert: Alert) =>
  new Promise<string>((resolve) => {
    shown?.answer(CANCEL)
    show({
      ...alert,
      answer: (value) => {
        show(null)
        resolve(value)
      },
    })
  })

export const confirmed = (title: string, detail: string | null, action: string) =>
  ask({ title, detail, choices: [CANCELS, { label: action, value: action }] }).then((value) => value === action)

export const savesFirst = (title: string) =>
  ask({
    title: `Save changes to ${title}?`,
    detail: "Your changes are lost if you don't save them.",
    choices: [{ label: "Don't Save", value: "discard" }, CANCELS, { label: "Save", value: "save" }],
  })

export const questionParts = (question: string) => {
  const end = question.indexOf("? ")
  return end < 0
    ? { title: question, detail: null }
    : { title: question.slice(0, end + 1), detail: question.slice(end + 2) }
}

export const actionName = (label: string) => label.replace(/…$/, "")

export const useShownAlert = () =>
  useSyncExternalStore(
    (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    () => shown,
  )
