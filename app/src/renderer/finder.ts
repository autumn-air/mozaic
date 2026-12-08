export type Found = { readonly folder: string; readonly file: string }

export const SHOWN = 50

export const pathOf = ({ folder, file }: Found) => `${folder.replace(/\/+$/, "")}/${file}`

export const nameOf = (file: string) => file.slice(file.lastIndexOf("/") + 1)

export const folderOf = (file: string) => file.slice(0, Math.max(0, file.lastIndexOf("/")))

const inOrder = (text: string, wanted: string) => {
  let at = 0
  for (const letter of text) if (letter === wanted[at]) at += 1
  return at === wanted.length
}

const rank = (file: string, wanted: string) => {
  const path = file.toLowerCase()
  const name = nameOf(path)
  if (name.startsWith(wanted)) return 0
  if (name.includes(wanted)) return 1
  if (path.includes(wanted)) return 2
  return inOrder(path, wanted) ? 3 : null
}

export const finding = (files: readonly Found[], query: string): readonly Found[] => {
  const wanted = query.replace(/\s+/g, "").toLowerCase()
  if (wanted === "") return files.slice(0, SHOWN)
  return files
    .flatMap((found) => {
      const ranked = rank(found.file, wanted)
      return ranked === null ? [] : [{ found, ranked }]
    })
    .sort((a, b) => a.ranked - b.ranked || a.found.file.length - b.found.file.length)
    .slice(0, SHOWN)
    .map(({ found }) => found)
}
