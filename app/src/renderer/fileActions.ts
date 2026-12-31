import { type Folding, inside } from "./fileTree.ts"
import type { MenuAction } from "./textMenu.ts"

export type Naming =
  | {
      readonly kind: "rename"
      readonly root: string
      readonly path: string
      readonly name: string
      readonly folder: boolean
    }
  | { readonly kind: "file" | "folder"; readonly root: string; readonly folder: string }

type FileActions = {
  readonly copy: () => void
  readonly reveal: () => void
  readonly newFile: () => void
  readonly newFolder: () => void
  readonly rename?: () => void
  readonly trash?: () => void
}

export const fileChoices = ({ copy, reveal, newFile, newFolder, rename, trash }: FileActions): MenuAction[] => [
  { label: "Copy path", run: copy },
  { label: "Reveal in Finder", run: reveal },
  { label: "New file…", run: newFile },
  { label: "New folder…", run: newFolder },
  ...(rename ? [{ label: "Rename…", run: rename }] : []),
  ...(trash ? [{ label: "Move to Trash", run: trash }] : []),
]

export const parentOf = (path: string) => path.slice(0, path.lastIndexOf("/")) || "/"

export const stemLength = (name: string, folder: boolean) => {
  const dot = name.lastIndexOf(".")
  return folder || dot <= 0 ? name.length : dot
}

export const panelsInside = (keys: ReadonlyMap<string, string>, path: string) =>
  [...keys].flatMap(([panel, key]) => (inside(key, path) ? [panel] : []))

export const movedPaths = (folding: Folding, from: string, to: string): Folding => {
  const moved = (path: string) => (inside(path, from) ? `${to}${path.slice(from.length)}` : path)
  return { opened: folding.opened.map(moved), closed: folding.closed.map(moved) }
}
