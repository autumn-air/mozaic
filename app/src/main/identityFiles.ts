import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { type Folders, parseChoice, resolveFolders } from "./identity.ts"

const CHOICE = ".config/mozaic/checkout-folders"

const readChoice = (home: string) => {
  try {
    return fs.readFileSync(path.join(home, CHOICE), "utf8")
  } catch {
    return null
  }
}

export const settleFolders = (env: NodeJS.ProcessEnv, packaged: boolean): Folders => {
  const home = env.HOME ?? os.homedir()
  const text = packaged ? null : readChoice(home)
  const choice = text === null ? null : parseChoice(text)
  const folders = resolveFolders({ env, home, packaged, choice })
  if (text !== null && choice === null)
    console.error(`~/${CHOICE} should say shared or separate, so Mozaic chose ${folders.kind}.`)
  return folders
}
