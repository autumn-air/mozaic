import { spawnSync } from "node:child_process"

export const ORIGIN_EVERY_MS = 10 * 60_000
const FETCH_TIMEOUT_MS = 60_000
const SHOWN = 2
const SUBJECT_CHARS = 60

export type Commit = {
  readonly sha: string
  readonly subject: string
}

export type OriginWatch = {
  readonly reported: string | null
  readonly failing: boolean
}

export type OriginSay = {
  readonly behind: (title: string) => void
  readonly caughtUp: () => void
  readonly log: (line: string) => void
}

export const START: OriginWatch = { reported: null, failing: false }

const brief = (subject: string) =>
  subject.length > SUBJECT_CHARS ? `${subject.slice(0, SUBJECT_CHARS - 1).trimEnd()}…` : subject

export const describeAhead = (ahead: readonly Commit[], branch: string) => {
  const count = ahead.length === 1 ? "1 commit" : `${ahead.length} commits`
  const shown = ahead.slice(0, SHOWN).map((commit) => brief(commit.subject))
  const more = ahead.length > SHOWN ? ` and ${ahead.length - SHOWN} more` : ""
  return `GitHub has ${count} ${branch} doesn't: ${shown.join("; ")}${more}`
}

const withoutGitVariables = () =>
  Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_")))

const git = (root: string, args: readonly string[]) =>
  spawnSync("git", args, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    timeout: FETCH_TIMEOUT_MS,
    env: { ...withoutGitVariables(), GIT_TERMINAL_PROMPT: "0" },
  })

export const readAhead = (root: string, branch: string): readonly Commit[] | null => {
  if (git(root, ["fetch", "origin", branch, "--quiet"]).status !== 0) return null
  const listed = git(root, ["log", "--format=%H%x09%s", `${branch}..origin/${branch}`])
  if (listed.status !== 0) return null
  return listed.stdout
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => {
      const [sha = "", ...subject] = line.split("\t")
      return { sha, subject: subject.join("\t") }
    })
}

export const watchOrigin = (
  watch: OriginWatch,
  ahead: readonly Commit[] | null,
  branch: string,
  say: OriginSay,
): OriginWatch => {
  if (ahead === null) {
    if (!watch.failing) say.log("couldn't fetch origin; trying again later")
    return { ...watch, failing: true }
  }
  const tip = ahead[0]?.sha ?? null
  if (tip === null && watch.reported !== null) say.caughtUp()
  if (tip !== null && tip !== watch.reported) say.behind(describeAhead(ahead, branch))
  return { reported: tip, failing: false }
}
