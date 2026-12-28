import { useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useRef } from "react"
import { answer, keysAtom, panelKindsAtom, sketchPanelsWantedAtom, sketchPicturesWantedAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { SKETCH_PANEL_PICTURED, SKETCH_PICTURED } from "./hosts.ts"
import { SKETCH } from "./kinds.ts"
import { takeHiddenPicture, takePicture } from "./panelPicture.ts"
import { answered } from "./requests.ts"
import {
  found,
  hiddenSizeOf,
  kindOfWanted,
  NARROW_WIDTH,
  newlyWanted,
  newWishes,
  noPanelWith,
  noPanelYet,
  type PanelWish,
  panelsShowing,
  type Taken,
  tried,
  wishKey,
} from "./sketchPictures.ts"

const NOTHING: readonly string[] = []

const NO_WISHES: readonly PanelWish[] = []

const sent = (connection: Connection, path: string, canvas: Taken, narrow: Taken) =>
  answered(
    { connection, stream: SKETCH },
    SKETCH_PICTURED,
    JSON.stringify({ path, canvas: canvas.path, narrow: narrow.path, why: canvas.why ?? narrow.why }),
  ).catch(() => {})

const panelSent = (connection: Connection, { panel, width }: PanelWish, { path, why }: Taken) =>
  answered(
    { connection, stream: SKETCH },
    SKETCH_PANEL_PICTURED,
    JSON.stringify({ panel, width, picture: path, why }),
  ).catch(() => {})

const shownBox = (panel: string) => {
  const drawn = document.querySelector(`[data-panel="${CSS.escape(panel)}"]`)
  return drawn ? drawn.getBoundingClientRect() : null
}

const hidden = (panel: string, kind: string, width: number | null) => {
  const size = hiddenSizeOf({ panel, width }, shownBox(panel))
  return tried(() => takeHiddenPicture(panel, kind, size.width, size.height))
}

const atItsWidth = async (panel: string) => {
  if (!shownBox(panel)) return hidden(panel, SKETCH, null)
  const shown = await tried(() => takePicture(panel))
  return shown.path === null ? hidden(panel, SKETCH, null) : shown
}

export function useSketchPictures(connection: Connection) {
  const wanted = answer(useAtomValue(sketchPicturesWantedAtom)) ?? NOTHING
  const keys = useAtomValue(keysAtom)
  const kinds = useAtomValue(panelKindsAtom)
  const taking = useRef(new Set<string>())
  const known = useRef({ keys, kinds })

  useEffect(() => {
    known.current = { keys, kinds }
  }, [keys, kinds])

  const onWanted = useEffectEvent((wanted: readonly string[]) => {
    for (const path of taking.current) if (!wanted.includes(path)) taking.current.delete(path)
    for (const path of newlyWanted(taking.current, wanted)) {
      taking.current.add(path)
      const take = async () => {
        const panel = await found(() => panelsShowing(path, known.current.keys, known.current.kinds)[0])
        if (panel === undefined) {
          const none = { path: null, why: noPanelYet(path) }
          return sent(connection, path, none, none)
        }
        const canvas = await atItsWidth(panel)
        const narrow = await hidden(panel, SKETCH, NARROW_WIDTH)
        return sent(connection, path, canvas, narrow)
      }
      void take()
    }
  })

  useEffect(() => onWanted(wanted), [wanted])

  const wishes = answer(useAtomValue(sketchPanelsWantedAtom)) ?? NO_WISHES
  const takingPanels = useRef(new Set<string>())

  const onWishes = useEffectEvent((wishes: readonly PanelWish[]) => {
    const live = new Set(wishes.map(wishKey))
    for (const key of takingPanels.current) if (!live.has(key)) takingPanels.current.delete(key)
    for (const wish of newWishes(takingPanels.current, wishes)) {
      takingPanels.current.add(wishKey(wish))
      const take = async () => {
        const kind = await found(() => kindOfWanted(wish.panel, known.current.kinds))
        if (kind === undefined) return panelSent(connection, wish, { path: null, why: noPanelWith(wish.panel) })
        return panelSent(connection, wish, await hidden(wish.panel, kind, wish.width))
      }
      void take()
    }
  })

  useEffect(() => onWishes(wishes), [wishes])
}
