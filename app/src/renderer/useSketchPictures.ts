import { useAtomValue } from "@effect/atom-react"
import { useEffect, useEffectEvent, useRef } from "react"
import { answer, keysAtom, panelKindsAtom, sketchPicturesWantedAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { SKETCH_PICTURED } from "./hosts.ts"
import { SKETCH } from "./kinds.ts"
import { takeNarrowPicture, takePicture } from "./panelPicture.ts"
import { answered } from "./requests.ts"
import { NARROW_WIDTH, newlyWanted, panelsShowing } from "./sketchPictures.ts"

const NOTHING: readonly string[] = []

const taken = (take: () => Promise<string>) =>
  take().then(
    (path) => path,
    () => null,
  )

const sent = (connection: Connection, path: string, canvas: string | null, narrow: string | null) =>
  answered({ connection, stream: SKETCH }, SKETCH_PICTURED, JSON.stringify({ path, canvas, narrow })).catch(() => {})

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
}
