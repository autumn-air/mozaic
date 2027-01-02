import { chmodSync, mkdtempSync, utimesSync, writeFileSync } from "node:fs"
import os from "node:os"
import path from "node:path"

export const scratch = () => {
  const dir = mkdtempSync(path.join(os.tmpdir(), "mozaic-app-"))
  return { dir, socket: path.join(dir, "mozaicd.sock"), log: path.join(dir, "logs/mozaicd.log") }
}

export const script = (dir: string, body: string) => {
  const binary = path.join(dir, "mozaicd")
  writeFileSync(binary, `#!/bin/sh\n${body}\n`)
  chmodSync(binary, 0o755)
  return binary
}

export const builtAt = (binary: string, seconds: number) => {
  const at = Date.now() / 1000 + seconds
  utimesSync(binary, at, at)
}

export const serving = (socket: string) =>
  `exec "${process.execPath}" -e 'require("net").createServer((client) => client.destroy()).listen(${JSON.stringify(socket)}); setTimeout(() => process.exit(), 10000)'`
