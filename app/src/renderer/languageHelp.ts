import { toJson } from "@mozaic/wit-json"
import { Schema } from "effect"
import { Definition } from "../generated/mozaic_ui.ts"
import type { MarkerHelp } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { answered } from "./requests.ts"

export type Spot = { readonly line: number; readonly column: number }

export type LanguageHelp = {
  readonly hover: (spot: Spot) => Promise<string | null>
  readonly definition: (spot: Spot) => Promise<Definition | null>
}

const decodeHover = Schema.decodeUnknownSync(Schema.NullOr(Schema.String))
const decodeDefinition = Schema.decodeUnknownSync(Schema.NullOr(Definition))

const firstAnswer = async <T>(
  offered: readonly MarkerHelp[],
  ask: (help: MarkerHelp) => Promise<T | null>,
): Promise<T | null> => {
  for (const help of offered) {
    const found = await ask(help)
    if (found !== null) return found
  }
  return null
}

const asking =
  (connection: Connection, path: string) =>
  ({ pkg, request }: MarkerHelp, { line, column }: Spot) =>
    answered({ connection, stream: pkg }, `${pkg}/${request}`, toJson({ path, line, column }))

export const languageHelp = (
  connection: Connection,
  path: string,
  hovers: readonly MarkerHelp[],
  definitions: readonly MarkerHelp[],
): LanguageHelp | null => {
  if (hovers.length === 0 && definitions.length === 0) return null
  const ask = asking(connection, path)
  return {
    hover: (spot) => firstAnswer(hovers, (help) => ask(help, spot).then(decodeHover)),
    definition: (spot) => firstAnswer(definitions, (help) => ask(help, spot).then(decodeDefinition)),
  }
}

export const spotAt = (doc: { lineAt: (at: number) => { number: number; from: number } }, at: number): Spot => {
  const line = doc.lineAt(at)
  return { line: line.number, column: at - line.from + 1 }
}
