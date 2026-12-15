const RETINA_DPI = 144
const DPI_SLACK = 2
const PER_INCH_METER = 39.3701
const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]
const METERS = 1
const DOTS_PER_INCH = 1

const startsWith = (bytes: Uint8Array, prefix: readonly number[], at = 0) =>
  prefix.every((byte, index) => bytes[at + index] === byte)

const word = (bytes: Uint8Array, at: number) => ((bytes[at] ?? 0) << 8) | (bytes[at + 1] ?? 0)

const long = (bytes: Uint8Array, at: number) => word(bytes, at) * 65536 + word(bytes, at + 2)

const isRetinaDpi = (dpi: number) => dpi >= RETINA_DPI - DPI_SLACK

const pngDensity = (bytes: Uint8Array): number | undefined => {
  let at = PNG_SIGNATURE.length
  while (at + 8 <= bytes.length) {
    const size = long(bytes, at)
    const type = String.fromCharCode(...bytes.slice(at + 4, at + 8))
    if (type === "pHYs") return bytes[at + 16] === METERS ? long(bytes, at + 8) / PER_INCH_METER : undefined
    if (type === "IDAT" || type === "IEND") return undefined
    at += 12 + size
  }
  return undefined
}

const jpegDensity = (bytes: Uint8Array): number | undefined => {
  const jfif = [0x4a, 0x46, 0x49, 0x46, 0x00]
  if (!startsWith(bytes, [0xff, 0xd8, 0xff, 0xe0]) || !startsWith(bytes, jfif, 6)) return undefined
  return bytes[13] === DOTS_PER_INCH ? word(bytes, 14) : undefined
}

export const densityOf = (bytes: Uint8Array): number | undefined =>
  startsWith(bytes, PNG_SIGNATURE) ? pngDensity(bytes) : jpegDensity(bytes)

export const isRetina = (bytes: Uint8Array, name: string) => {
  if (/@2x\.[a-z]+$/i.test(name)) return true
  const dpi = densityOf(bytes)
  return dpi !== undefined && isRetinaDpi(dpi)
}

export type Drawn = { readonly width: number; readonly height: number }

export const drawnSize = (
  natural: Drawn,
  retina: boolean,
  room: { readonly width: number; readonly height: number },
): Drawn => {
  const scale = retina ? 2 : 1
  const wanted = { width: natural.width / scale, height: natural.height / scale }
  const shrink = Math.min(1, room.width / wanted.width, room.height / wanted.height)
  return { width: Math.round(wanted.width * shrink), height: Math.round(wanted.height * shrink) }
}

const LABELED_CORNER_WIDTH = 160

export const cornerIsIcon = (width: number | undefined) => width !== undefined && width < LABELED_CORNER_WIDTH
