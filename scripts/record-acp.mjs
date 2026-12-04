import { spawn } from "node:child_process"
import { createWriteStream } from "node:fs"
import readline from "node:readline"

const args = process.argv.slice(2)
const out = args.shift()
const replaced = []
while (args[0] === "--replace") {
  args.shift()
  const pair = args.shift()
  const at = pair.lastIndexOf("=")
  replaced.push([pair.slice(0, at), pair.slice(at + 1)])
}
if (args[0] === "--") args.shift()
const [program, ...rest] = args

const file = createWriteStream(out)
const uuids = new Map()
const uuid = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g
const time = /\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z/g
const stable = (line) => {
  let text = line
  for (const [from, to] of replaced) text = text.split(from).join(to)
  text = text.replace(time, "2000-01-01T00:00:00.000Z")
  return text.replace(uuid, (found) => {
    if (!uuids.has(found)) uuids.set(found, `uuid-${uuids.size + 1}`)
    return uuids.get(found)
  })
}
const record = (side, line) => {
  try {
    file.write(`${JSON.stringify({ [side]: JSON.parse(stable(line)) })}\n`)
  } catch {}
}

const child = spawn(program, rest, { stdio: ["pipe", "pipe", "inherit"] })
readline
  .createInterface({ input: process.stdin })
  .on("line", (line) => {
    record("client", line)
    child.stdin.write(`${line}\n`)
  })
  .on("close", () => child.stdin.end())
readline.createInterface({ input: child.stdout }).on("line", (line) => {
  record("agent", line)
  process.stdout.write(`${line}\n`)
})
child.on("exit", (code) => file.end(() => process.exit(code ?? 1)))
