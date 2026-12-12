import { toJson } from "@mozaic/wit-json"
import { Effect, Schema } from "effect"
import { ContentRef } from "../generated/mozaic_common.ts"
import type { Connection } from "./connection.ts"
import { fileName, imageType } from "./files.ts"
import { isRetina } from "./pictureSize.ts"
import { answered } from "./requests.ts"

const decodeShown = Schema.decodeUnknownSync(ContentRef)
const shown = new Map<string, Promise<string>>()
const retinas = new Map<string, boolean>()

export const isRetinaUrl = (url: string) => retinas.get(url) === true

export class Cleared extends Error {}

export const contentUrl = (connection: Connection, hash: string, type: string, name: string) => {
  const known = shown.get(hash)
  if (known) return known
  const url = Effect.runPromise(connection.readBytes(hash)).then((data) => {
    if (data === null) throw new Cleared(`${name} is gone from Mozaic's store`)
    const bytes = new Uint8Array(data)
    const made = URL.createObjectURL(new Blob([bytes], { type }))
    retinas.set(made, isRetina(bytes, name))
    return made
  })
  shown.set(hash, url)
  url.catch(() => shown.delete(hash))
  return url
}

export const imageUrl = async (connection: Connection, stream: string, request: string, path: string) => {
  const reply = await answered({ connection, stream }, request, toJson({ path }))
  const { hash } = decodeShown(reply)
  return contentUrl(connection, hash, imageType(path) ?? "", fileName(path))
}
