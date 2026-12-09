import { toJson } from "@mozaic/wit-json"
import { Schema } from "effect"
import { Definition, ReferencesFound } from "../generated/mozaic_ui.ts"
import type { MarkerHelp, MarkerReferences } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { answered } from "./requests.ts"

export type Spot = { readonly line: number; readonly column: number }

export type ReferencesAnswer = { readonly references: ReferencesFound; readonly kind: string }

export type LanguageHelp = {
  readonly hover: (spot: Spot) => Promise<string | null>
  readonly definition: (spot: Spot) => Promise<Definition | null>
  readonly references: ((spot: Spot) => Promise<ReferencesAnswer | null>) | null
}

const decodeHover = Schema.decodeUnknownSync(Schema.NullOr(Schema.String))
const decodeDefinition = Schema.decodeUnknownSync(Schema.NullOr(Definition))
const decodeReferences = Schema.decodeUnknownSync(Schema.NullOr(ReferencesFound))

const firstAnswer = async <H, T>(offered: readonly H[], ask: (help: H) => Promise<T | null>): Promise<T | null> => {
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

const placesFound = (references: ReferencesFound | null) =>
  references !== null && references.places.length > 0 ? references : null

export const languageHelp = (
  connection: Connection,
  path: string,
  hovers: readonly MarkerHelp[],
  definitions: readonly MarkerHelp[],
  finders: readonly MarkerReferences[],
): LanguageHelp | null => {
  if (hovers.length === 0 && definitions.length === 0 && finders.length === 0) return null
  const ask = asking(connection, path)
  const find = (spot: Spot) =>
    firstAnswer(finders, (help) =>
      ask(help, spot).then((reply) => {
        const references = placesFound(decodeReferences(reply))
        return references && { references, kind: `${help.pkg}/${help.panel}` }
      }),
    )
  return {
    hover: (spot) => firstAnswer(hovers, (help) => ask(help, spot).then(decodeHover)),
    definition: (spot) => firstAnswer(definitions, (help) => ask(help, spot).then(decodeDefinition)),
    references: finders.length === 0 ? null : find,
  }
}

export const spotAt = (doc: { lineAt: (at: number) => { number: number; from: number } }, at: number): Spot => {
  const line = doc.lineAt(at)
  return { line: line.number, column: at - line.from + 1 }
}
