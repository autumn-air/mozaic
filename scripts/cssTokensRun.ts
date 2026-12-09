import { readdirSync, readFileSync, writeFileSync } from "node:fs"
import path from "node:path"
import { type Baseline, type Finding, judge, rawValues } from "./cssTokens.ts"

const STYLES = path.join(import.meta.dir, "..", "app", "src", "renderer", "styles")
const BASELINE = path.join(import.meta.dir, "cssTokens.baseline.json")
const COUNTED = ["base.css"]

const read = (file: string) => readFileSync(path.join(STYLES, file), "utf8")

const kitFindings = () =>
  new Map<string, readonly Finding[]>(
    readdirSync(path.join(STYLES, "kit"))
      .filter((name) => name.endsWith(".css"))
      .sort()
      .map((name) => [`kit/${name}`, rawValues(read(`kit/${name}`))]),
  )

const counts = () => new Map(COUNTED.map((file) => [file, rawValues(read(file)).length]))

const saved = (): Baseline => JSON.parse(readFileSync(BASELINE, "utf8")) as Baseline

if (process.argv.includes("--write")) {
  writeFileSync(BASELINE, `${JSON.stringify(Object.fromEntries(counts()), null, 2)}\n`)
  process.stdout.write("Wrote the baseline.\n")
  process.exit(0)
}

const { refused, lowered } = judge(kitFindings(), counts(), saved())
if (refused.length > 0) {
  process.stderr.write(`${refused.join("\n")}\nUse the tokens in styles/kit/tokens.css; base.css may not grow.\n`)
  process.exit(1)
}
if (lowered.length > 0) {
  process.stdout.write(
    `Fewer raw values than the baseline (${lowered.join(", ")}). Run scripts/css-tokens --write to keep the gain.\n`,
  )
}
