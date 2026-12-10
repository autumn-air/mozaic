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

export const draftAfterSave = (now: string | undefined, saved: string) => (now === saved ? undefined : now)
