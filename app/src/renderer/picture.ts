import type { Image, ImageFormat } from "../generated/mozaic_ui.ts"
import { fileName, imageType } from "./files.ts"

const FORMAT_TYPES: Record<ImageFormat, string> = {
  png: "image/png",
  jpeg: "image/jpeg",
  gif: "image/gif",
  svg: "image/svg+xml",
}

export type Source =
  | { readonly kind: "content"; readonly hash: string; readonly type: string; readonly name: string }
  | { readonly kind: "file"; readonly path: string; readonly load: string }
  | { readonly kind: "none"; readonly problem: string }

export const sourceOf = (image: Pick<Image, "content" | "format" | "path" | "load">, pkg: string): Source => {
  if (image.content !== null) {
    const type = image.format === null ? imageType(image.path ?? "") : FORMAT_TYPES[image.format]
    return {
      kind: "content",
      hash: image.content,
      type: type ?? "",
      name: image.path ? fileName(image.path) : "The picture",
    }
  }
  if (image.path !== null && image.load !== null)
    return { kind: "file", path: image.path, load: `${pkg}/${image.load}` }
  return { kind: "none", problem: "This picture names no source" }
}

export const widthStyle = (image: Image) => (image.width === null ? undefined : { width: `${image.width}px` })
