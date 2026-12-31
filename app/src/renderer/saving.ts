import { useEffect, useEffectEvent } from "react"

type Save = () => Promise<boolean>

const savers = new Map<string, Save>()

export const useSaver = (panel: string, save: Save) => {
  const run = useEffectEvent(save)
  useEffect(() => {
    const entry = () => run()
    savers.set(panel, entry)
    return () => {
      if (savers.get(panel) === entry) savers.delete(panel)
    }
  }, [panel])
}

export const savedPanel = (panel: string) => savers.get(panel)?.() ?? Promise.resolve(false)

export const AUTO_SAVE_AFTER_MS = 1000

export const autoSaveDue = (on: boolean, draft: string | undefined, held: boolean) => on && draft !== undefined && !held

export type Trouble = "changed" | "conflict" | "gone" | "returned"

export const TROUBLES: Record<Trouble, string> = {
  changed: "This changed on disk.",
  conflict: "This changed on disk since you started editing.",
  gone: "This file was moved or deleted, so your changes aren't saved.",
  returned: "A file is there again, so yours didn't replace it.",
}

export const saysGone = (message: string) => message.includes("was moved or deleted, so it wasn't saved")

export const saysThereAgain = (message: string) => message.includes("is there again, so it wasn't written over")

export const troubleOnceBack = (trouble: Trouble | undefined) => (trouble === "gone" ? undefined : trouble)

export const draftAfterSave = (now: string | undefined, saved: string) => (now === saved ? undefined : now)
