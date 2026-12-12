import { useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useRef } from "react"
import { answer, keysAtom, panelKindsAtom, sketchPanelsWantedAtom, sketchPicturesWantedAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { SKETCH_PANEL_PICTURED, SKETCH_PICTURED } from "./hosts.ts"
import { SKETCH } from "./kinds.ts"
import { takeHiddenPicture, takeNarrowPicture, takePicture } from "./panelPicture.ts"
import { answered } from "./requests.ts"
import {
  hiddenSizeOf,
  kindOfWanted,
  NARROW_WIDTH,
  newlyWanted,
  newWishes,
  type PanelWish,
  panelsShowing,
  wishKey,
} from "./sketchPictures.ts"

const NOTHING: readonly string[] = []

const NO_WISHES: readonly PanelWish[] = []

const taken = (take: () => Promise<string>) =>
  take().then(
    (path) => path,
    () => null,
  )

const sent = (connection: Connection, path: string, canvas: string | null, narrow: string | null) =>
  answered({ connection, stream: SKETCH }, SKETCH_PICTURED, JSON.stringify({ path, canvas, narrow })).catch(() => {})

const panelSent = (connection: Connection, { panel, width }: PanelWish, picture: string | null) =>
  answered({ connection, stream: SKETCH }, SKETCH_PANEL_PICTURED, JSON.stringify({ panel, width, picture })).catch(
    () => {},
  )

const shownBox = (panel: string) => {
  const found = document.querySelector(`[data-panel="${CSS.escape(panel)}"]`)
  return found ? found.getBoundingClientRect() : null
}

export function useSketchPictures(connection: Connection) {
  const wanted = answer(useAtomValue(sketchPicturesWantedAtom)) ?? NOTHING
  const keys = useAtomValue(keysAtom)
  const kinds = useAtomValue(panelKindsAtom)
  const taking = useRef(new Set<string>())

  const onWanted = useEffectEvent((wanted: readonly string[]) => {
    for (const path of taking.current) if (!wanted.includes(path)) taking.current.delete(path)
    for (const path of newlyWanted(taking.current, wanted)) {
      taking.current.add(path)
      const [panel] = panelsShowing(path, keys, kinds)
      const take = async () => {
        if (panel === undefined) return sent(connection, path, null, null)
        const canvas = await taken(() => takePicture(panel))
        const narrow = await taken(() => takeNarrowPicture(panel, SKETCH, NARROW_WIDTH))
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
      const kind = kindOfWanted(wish.panel, kinds)
      const take = async () => {
        if (kind === undefined) return panelSent(connection, wish, null)
        const { width, height } = hiddenSizeOf(wish, shownBox(wish.panel))
        const picture = await taken(() => takeHiddenPicture(wish.panel, kind, width, height))
        return panelSent(connection, wish, picture)
      }
      void take()
    }
  })

  useEffect(() => onWishes(wishes), [wishes])
}
