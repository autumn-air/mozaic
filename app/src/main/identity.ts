import path from "node:path"

export type Kind = "shared" | "separate"

type Place = { readonly data: string; readonly config: string; readonly cache: string }

export type Folders = Place & {
  readonly kind: Kind
  readonly name: string
  readonly log: string
  readonly ignored: readonly string[]
  readonly record: Kind | null
}

export type Input = {
  readonly env: NodeJS.ProcessEnv
  readonly home: string
  readonly packaged: boolean
  readonly choice: Kind | null
}

const VARIABLES = { data: "MOZAIC_DATA_DIR", config: "MOZAIC_CONFIG_DIR", cache: "MOZAIC_CACHE_DIR" } as const

const FOLDERS = ["data", "config", "cache"] as const

const NAMES = { shared: "Mozaic", separate: "Mozaic Dev" } as const

const CONFIGS = { shared: ".config/mozaic", separate: ".config/mozaic-dev" } as const

const defaults = (kind: Kind, home: string): Place => ({
  data: path.join(home, "Library/Application Support", NAMES[kind]),
  config: path.join(home, CONFIGS[kind]),
  cache: path.join(home, "Library/Caches", NAMES[kind]),
})

const handedDown = ({ env, home }: Input) => {
  if (env.MOZAIC_BIN === undefined) return []
  const known = [defaults("shared", home), defaults("separate", home)]
  return FOLDERS.filter((folder) => known.some((place) => place[folder] === env[VARIABLES[folder]])).map(
    (folder) => VARIABLES[folder],
  )
}

const without = (env: NodeJS.ProcessEnv, ignored: readonly string[]): NodeJS.ProcessEnv =>
  Object.fromEntries(Object.entries(env).filter(([name]) => !ignored.includes(name)))

export const parseChoice = (text: string): Kind | null => {
  const word = text.trim()
  return word === "shared" || word === "separate" ? word : null
}

export const resolveFolders = (input: Input): Folders => {
  const { env, home, packaged, choice } = input
  const kind = packaged ? "shared" : (choice ?? "shared")
  const ignored = handedDown(input)
  const set = without(env, ignored)
  const standard = defaults(kind, home)
  const data = set[VARIABLES.data]
  return {
    kind,
    name: NAMES[kind],
    data: data ?? standard.data,
    config: set[VARIABLES.config] ?? standard.config,
    cache: set[VARIABLES.cache] ?? (data === undefined ? standard.cache : path.join(data, "cache")),
    log: path.join(home, "Library/Logs", NAMES[kind], "mozaicd.log"),
    ignored,
    record: null,
  }
}

export const socketIn = ({ data }: Pick<Folders, "data">) => path.join(data, "mozaicd.sock")

export const ownEnv = (env: NodeJS.ProcessEnv, { ignored }: Folders) => without(env, ignored)

export const childEnv = (env: NodeJS.ProcessEnv, folders: Folders): NodeJS.ProcessEnv => ({
  ...ownEnv(env, folders),
  ...(folders.kind === "separate" && Object.fromEntries(FOLDERS.map((folder) => [VARIABLES[folder], folders[folder]]))),
  MOZAIC_SOCKET: socketIn(folders),
})
