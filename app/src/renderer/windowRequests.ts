import {
  CATALOG,
  CATALOG_SHOW,
  PREVIEW_EXTENSION_UPDATE,
  SHOW_APP,
  SHOW_EXTENSION,
  SHOW_PANEL,
  SHOW_THREAD,
  WINDOW_PREFIX,
} from "./hosts.ts"
import { subjectOfStream } from "./threads.ts"

export type WindowRequest =
  | { readonly kind: "panel"; readonly panel: string }
  | { readonly kind: "app"; readonly app: string }
  | { readonly kind: "extension"; readonly pkg: string }
  | { readonly kind: "thread"; readonly thread: string; readonly subject: string }

const fieldOf = (payload: string, field: string): string | null => {
  try {
    const value: unknown = JSON.parse(payload)
    const found = typeof value === "object" && value !== null ? Reflect.get(value, field) : undefined
    return typeof found === "string" ? found : null
  } catch {
    return null
  }
}

export const isWindowRequest = (request: string) => request.startsWith(WINDOW_PREFIX)

const SHOWN_IN_EXTENSIONS: readonly string[] = [CATALOG_SHOW, PREVIEW_EXTENSION_UPDATE]

export const bringsExtensionsForward = (pkg: string, request: string) =>
  pkg !== CATALOG && SHOWN_IN_EXTENSIONS.includes(request)

export const windowRequestOf = (request: string, payload: string): WindowRequest | null => {
  if (request === SHOW_PANEL) {
    const panel = fieldOf(payload, "panel")
    return panel === null ? null : { kind: "panel", panel }
  }
  if (request === SHOW_APP) {
    const app = fieldOf(payload, "app")
    return app === null ? null : { kind: "app", app }
  }
  if (request === SHOW_EXTENSION) {
    const pkg = fieldOf(payload, "pkg")
    return pkg === null ? null : { kind: "extension", pkg }
  }
  if (request === SHOW_THREAD) {
    const thread = fieldOf(payload, "thread")
    const stream = fieldOf(payload, "strm")
    const subject = stream === null ? null : subjectOfStream(stream)
    return thread === null || subject === null ? null : { kind: "thread", thread, subject }
  }
  return null
}
