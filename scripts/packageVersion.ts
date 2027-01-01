import { spawnSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { parseVersion } from "../app/src/main/version.ts"

type Asked = { readonly asked: string | undefined; readonly app: string; readonly commit: string | null }

export const packageVersion = ({ asked, app, commit }: Asked) => {
  const version = asked || app
  const parsed = parseVersion(version)
  if (!parsed) throw new Error(`scripts/package: "${version}" isn't a version like 0.2.0 or 0.2.0-rc.1`)
  return parsed.build || !commit ? version : `${version}+${commit}`
}

const headCommit = (repository: string) => {
  const { status, stdout } = spawnSync("git", ["-C", repository, "rev-parse", "--short=12", "HEAD"], {
    encoding: "utf8",
  })
  return status === 0 ? stdout.trim().slice(0, 12) : null
}

if (import.meta.main) {
  const repository = join(import.meta.dirname, "..")
  const app: { version: string } = JSON.parse(readFileSync(join(repository, "app/package.json"), "utf8"))
  try {
    console.log(packageVersion({ asked: process.env.MOZAIC_VERSION, app: app.version, commit: headCommit(repository) }))
  } catch (error) {
    console.error(error instanceof Error ? error.message : error)
    process.exitCode = 1
  }
}
