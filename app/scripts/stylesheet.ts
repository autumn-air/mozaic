import { readdirSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

const folder = fileURLToPath(new URL("../src/renderer/styles/", import.meta.url))
const FIRST = "base.css"

export const stylesheetFiles = (): readonly string[] => {
  const found = readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter((name) => name.endsWith(".css"))
    .map((name) => name.split("\\").join("/"))
    .sort()
  return [FIRST, ...found.filter((name) => name !== FIRST)]
}

export const stylesheet = (): string =>
  stylesheetFiles()
    .map((name) => readFileSync(new URL(name, `file://${folder}`), "utf8"))
    .join("\n")
