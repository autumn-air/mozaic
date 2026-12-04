import { folder } from "./canvas.ts"

export const home = new URLSearchParams(location.search).get("home") ?? ""

export const nameOf = (cwd: string | null | undefined) => (cwd ? folder(cwd, home) : "terminal")
