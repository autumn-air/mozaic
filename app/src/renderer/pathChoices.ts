import type { ComboChoice } from "./kit/combo.ts"

const KEPT = 10

export const RECENT = "Recent"

export const WORKSPACE_FOLDERS = "Workspace folders"

const choiceOf =
  (group: string) =>
  (path: string): ComboChoice => ({ value: path, name: path, description: null, group })

export const pathChoices = (
  recent: readonly string[],
  folders: readonly string[],
  unit: string,
): readonly ComboChoice[] => {
  const offered = unit === "folder-path" ? folders.filter((folder) => !recent.includes(folder)) : []
  return [...recent.map(choiceOf(RECENT)), ...[...new Set(offered)].map(choiceOf(WORKSPACE_FOLDERS))]
}

export const remembered = (recent: readonly string[], path: string): readonly string[] =>
  path.trim() === "" ? recent : [path, ...recent.filter((each) => each !== path)].slice(0, KEPT)
