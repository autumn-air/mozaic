import path from "node:path"

export const FLOW_LOCK = "/tmp/mozaic-ui-flows.lock"

export type Flow = {
  readonly file: string
  readonly grep: string | null
  readonly shots: string | null
}

export const parseFlowArgs = (args: readonly string[]): Flow | string => {
  let file: string | null = null
  let grep: string | null = null
  let shots: string | null = null
  for (let index = 0; index < args.length; index++) {
    const arg = args[index] ?? ""
    if (arg === "-g" || arg === "--shots") {
      const value = args[++index]
      if (value === undefined || value === "") return `${arg} needs a value`
      if (arg === "-g") grep = value
      else shots = value
    } else if (arg.startsWith("-")) return `unknown option ${arg}`
    else if (file !== null) return `one flow file at a time, got ${file} and ${arg}`
    else file = arg
  }
  if (file === null) return "usage: scripts/flow <e2e file> [-g <name>] [--shots <dir>]"
  if (!file.endsWith(".e2e.ts")) return `${file} isn't a flow file, those end in .e2e.ts`
  return { file, grep, shots }
}

export const fileInApp = (root: string, cwd: string, file: string, exists: (path: string) => boolean) => {
  const fromCwd = path.resolve(cwd, file)
  const chosen = exists(fromCwd) ? fromCwd : path.resolve(root, file)
  return path.relative(path.join(root, "app"), chosen)
}

export const shotsVariables = (texts: readonly string[]) => [
  ...new Set(
    texts.flatMap((text) => [...text.matchAll(/process\.env\.([A-Z0-9_]*SHOTS)\b/g)].map((match) => match[1] ?? "")),
  ),
]

export const shotsEnv = (flow: Flow, variables: readonly string[]): Record<string, string> =>
  flow.shots === null ? {} : Object.fromEntries(variables.map((name) => [name, path.resolve(flow.shots ?? "")]))

export const needsBuild = (newestSource: number, builtAt: number | null) => builtAt === null || newestSource > builtAt

export const flowCommand = (root: string, flow: Flow, relativeFile: string) => ({
  argv: [
    "lockf",
    FLOW_LOCK,
    path.join(root, "scripts/clamp"),
    "bun",
    "x",
    "playwright",
    "test",
    relativeFile,
    ...(flow.grep === null ? [] : ["-g", flow.grep]),
  ],
  cwd: path.join(root, "app"),
})

export const buildCommand = (root: string) => ({
  argv: [path.join(root, "scripts/heavy"), "bun", path.join(root, "app/scripts/build.ts")],
  cwd: root,
})

export const electronMissing = (electron: string) =>
  `flow: Electron's binary is missing (${electron}). Run node node_modules/electron/install.js, or copy node_modules/electron/dist and path.txt from the main checkout with cp -c.`

export const binaryMissing = (binary: string) =>
  `flow: ${binary} is missing. Build it with scripts/heavy cargo build -p mozaicd --bins, with the worktree's CARGO_TARGET_DIR.`

export const opened = (output: string) => !/firstWindow|waiting for event "window"/.test(output)

export const NEVER_OPENED =
  "flow: the window never opened. Check that app/dist is built (scripts/flow builds it when its sources are newer), that Electron is in node_modules/electron/dist, that ELECTRON_RUN_AS_NODE isn't set, and that the Mac has a display session."
