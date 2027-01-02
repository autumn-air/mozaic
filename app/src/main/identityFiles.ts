import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { defaults, type Folders, type Found, parseChoice, resolveFolders } from "./identity.ts"

const CHOICE = ".config/mozaic/checkout-folders"

const SAVED = {
  shared: `This checkout keeps using your Mozaic folders. To give it its own, write separate in ~/${CHOICE}.`,
  separate: `This checkout keeps its own folders, as Mozaic Dev. To use the installed app's, write shared in ~/${CHOICE}.`,
} as const

const codeOf = (error: unknown) => (error as NodeJS.ErrnoException).code

const readChoice = (home: string) => {
  try {
    return fs.readFileSync(path.join(home, CHOICE), "utf8")
  } catch (error) {
    return codeOf(error) === "ENOENT" ? null : ""
  }
}

const markIn = (data: string) => path.join(data, "made-by-installed-app")

const lookAround = (home: string): Found => {
  const { data, config } = defaults("shared", home)
  return {
    marked: fs.existsSync(markIn(data)),
    log: fs.existsSync(path.join(data, "log.sqlite")),
    config: ["settings.toml", "extensions"].some((name) => fs.existsSync(path.join(config, name))),
  }
}

const create = (home: string, file: string, line: string, mode?: number): "made" | "there" | "failed" => {
  try {
    fs.mkdirSync(path.dirname(file), { recursive: true, mode })
    fs.writeFileSync(file, `${line}\n`, { flag: "wx" })
    return "made"
  } catch (error) {
    if (codeOf(error) === "EEXIST") return "there"
    console.error(`Mozaic couldn't write ~/${path.relative(home, file)}: ${(error as Error).message}`)
    return "failed"
  }
}

const settleInstalled = (folders: Folders, home: string, { log }: Found) => {
  const { data } = defaults("shared", home)
  if (folders.data === data && !log) create(home, markIn(data), "installed", 0o700)
  return folders
}

const settleCheckout = (decide: (choice: string | null) => Folders, home: string) => {
  const choice = readChoice(home)
  const folders = decide(choice)
  if (choice !== null && parseChoice(choice) === null)
    console.error(`~/${CHOICE} should say shared or separate, so Mozaic chose ${folders.kind}.`)
  if (folders.record === null) return folders
  const saved = create(home, path.join(home, CHOICE), folders.record)
  if (saved === "there") return decide(readChoice(home))
  if (saved === "made") console.error(SAVED[folders.record])
  return folders
}

export const settleFolders = (env: NodeJS.ProcessEnv, packaged: boolean): Folders => {
  const home = env.HOME ?? os.homedir()
  const found = lookAround(home)
  const decide = (choice: string | null) => resolveFolders({ env, home, packaged, choice, found })
  return packaged ? settleInstalled(decide(null), home, found) : settleCheckout(decide, home)
}
