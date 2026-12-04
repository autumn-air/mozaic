const IMAGE_TYPES: ReadonlyMap<string, string> = new Map([
  ["png", "image/png"],
  ["jpg", "image/jpeg"],
  ["jpeg", "image/jpeg"],
  ["gif", "image/gif"],
  ["webp", "image/webp"],
  ["svg", "image/svg+xml"],
  ["avif", "image/avif"],
  ["bmp", "image/bmp"],
  ["ico", "image/x-icon"],
])

export const imageType = (path: string) => IMAGE_TYPES.get(path.split(".").at(-1)?.toLowerCase() ?? "")

export const fileName = (path: string) => path.split("/").filter(Boolean).at(-1) ?? path

export const fileType = (path: string) => (fileName(path).split(".").slice(1).at(-1) ?? "").toLowerCase()

export type Spot = { readonly path: string; readonly line: number | null }

export const folderOf = (path: string) => path.slice(0, path.lastIndexOf("/") + 1)

const resolved = (path: string, folder: string) =>
  decodeURIComponent(new URL(path, `file://${folder.endsWith("/") ? folder : `${folder}/`}`).pathname)

export const linkedPath = (href: string, folder: string) => {
  if (href.startsWith("#") || /^[a-z][a-z0-9+.-]*:/i.test(href.replace(/^file:/i, ""))) return null
  return resolved(href.replace(/^file:\/\//i, ""), folder)
}

const SPOT = /^(.+?)(?::(\d+))?(?::\d+)?$/

const fileExtensions = /\.(txt|md|ts|tsx|js|jsx|mjs|json|rs|toml|ya?ml|py|go|sh|zsh|css|html|lock|wit|sql|log)(:\d+)*$/i

export const looksLikePath = (text: string) => !/\s/.test(text) && (/[/~]/.test(text) || fileExtensions.test(text))

export const isUrl = (text: string) => /^[a-z][a-z0-9+.-]*:\/\//i.test(text)

export const codePath = (text: string, folder: string, home: string): Spot | null => {
  const [, path = "", line] = SPOT.exec(text) ?? []
  if (path === "" || isUrl(path)) return null
  const full = path.startsWith("~/") && home !== "" ? `${home}${path.slice(1)}` : path
  return { path: resolved(full, folder), line: line === undefined ? null : Number(line) }
}
