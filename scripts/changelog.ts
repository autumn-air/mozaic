import { readFileSync, writeFileSync } from "node:fs"
import path from "node:path"
import { fileURLToPath } from "node:url"
import { FEATURES, type Feature } from "../app/src/renderer/features.ts"

const HEADER = [
  "# Changelog",
  "",
  "What changed in Mozaic and how to try it, newest first. This file is generated from What's new (`app/src/renderer/features.ts`) by `bun scripts/changelog.ts`; edit that list, not this file.",
]

const byDate = (features: readonly Feature[]): ReadonlyMap<string, readonly Feature[]> => {
  const days = new Map<string, Feature[]>()
  for (const feature of features) days.set(feature.date, [...(days.get(feature.date) ?? []), feature])
  return new Map([...days].sort(([one], [other]) => other.localeCompare(one)))
}

const line = ({ title, how }: Feature) => `- **${title}**: ${how}`

export const changelogText = (features: readonly Feature[]): string =>
  [...HEADER, ...[...byDate(features)].flatMap(([date, day]) => ["", `## ${date}`, "", ...day.map(line)]), ""].join(
    "\n",
  )

const root = fileURLToPath(new URL("..", import.meta.url))
const file = path.join(root, "CHANGELOG.md")

if (import.meta.main) {
  const text = changelogText(FEATURES)
  if (process.argv.includes("--check")) {
    if (readFileSync(file, "utf8") !== text) {
      console.error("CHANGELOG.md is out of date. Run `bun scripts/changelog.ts` to regenerate it.")
      process.exit(1)
    }
  } else {
    writeFileSync(file, text)
  }
}
