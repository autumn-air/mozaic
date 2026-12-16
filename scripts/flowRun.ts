import { spawn, spawnSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import path from "node:path"
import {
  binaryMissing,
  buildCommand,
  electronMissing,
  type Flow,
  fileInApp,
  flowCommand,
  NEVER_OPENED,
  needsBuild,
  opened,
  parseFlowArgs,
  shotsEnv,
  shotsVariables,
} from "./flowPlan.ts"

const root = path.resolve(import.meta.dirname, "..")
const app = path.join(root, "app")
const ELECTRON = path.join(root, "node_modules/electron/dist/Electron.app/Contents/MacOS/Electron")
const SOURCES = ["src", "scripts", "third-party", "package.json"]

const newest = (target: string): number => {
  const stat = statSync(target)
  if (!stat.isDirectory()) return stat.mtimeMs
  return readdirSync(target).reduce((latest, name) => Math.max(latest, newest(path.join(target, name))), 0)
}

const builtAt = () => {
  const main = path.join(app, "dist/main.cjs")
  return existsSync(main) ? statSync(main).mtimeMs : null
}

const flowTexts = (file: string) => {
  const text = readFileSync(file, "utf8")
  const siblings = [...text.matchAll(/from "(\.\/[^"]+\.ts)"/g)]
    .map((match) => path.join(path.dirname(file), match[1] ?? ""))
    .filter((sibling) => existsSync(sibling))
  return [text, ...siblings.map((sibling) => readFileSync(sibling, "utf8"))]
}

function stop(message: string): never {
  console.error(message)
  process.exit(1)
}

const parsed = parseFlowArgs(process.argv.slice(2))
if (typeof parsed === "string") stop(parsed)
const flow = parsed as Flow

const relative = fileInApp(root, process.cwd(), flow.file, existsSync)
const flowFile = path.join(app, relative)
if (!existsSync(flowFile)) stop(`flow: ${flowFile} doesn't exist`)
if (!existsSync(ELECTRON)) stop(electronMissing(ELECTRON))
for (const binary of ["mozaic", "mozaicd"]) {
  const found = path.join(root, "target/debug", binary)
  if (!existsSync(found)) stop(binaryMissing(found))
}

if (needsBuild(Math.max(...SOURCES.map((name) => newest(path.join(app, name)))), builtAt())) {
  console.log("flow: building the window")
  const build = buildCommand(root)
  const built = spawnSync(build.argv[0] ?? "", build.argv.slice(1), {
    cwd: build.cwd,
    stdio: ["ignore", "ignore", "inherit"],
  })
  if (built.status !== 0) stop("flow: the window build failed")
}

const command = flowCommand(root, flow, relative)
const child = spawn(command.argv[0] ?? "", command.argv.slice(1), {
  cwd: command.cwd,
  env: { ...process.env, ...shotsEnv(flow, shotsVariables(flowTexts(flowFile))) },
  stdio: ["ignore", "pipe", "pipe"],
})
let output = ""
const forward = (stream: NodeJS.WriteStream) => (chunk: Buffer) => {
  output += chunk.toString()
  stream.write(chunk)
}
child.stdout.on("data", forward(process.stdout))
child.stderr.on("data", forward(process.stderr))
child.on("close", (code) => {
  if (code !== 0 && !opened(output)) console.error(NEVER_OPENED)
  process.exit(code ?? 1)
})
