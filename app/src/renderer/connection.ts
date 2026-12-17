import { toJson } from "@mozaic/wit-json"
import { Data, Effect, Queue, Schema, Stream } from "effect"
import { type ActivityItem, ToDaemon, ToWindow, type WatchActivity } from "../generated/mozaic_window.ts"
import { splitAttached } from "./frame.ts"
import { NOTE_SETTING } from "./hosts.ts"
import { TUNE } from "./kinds.ts"
import { settingNoted } from "./settingNotes.ts"

export type Watched = Extract<ToWindow, { _tag: "answer" | "unanswered" }>

const decode = Schema.decodeUnknownSync(Schema.fromJsonString(ToWindow))
const encode = Schema.encodeSync(ToDaemon)

export class DaemonError extends Data.TaggedError("DaemonError")<{ readonly reason: string }> {
  override get message() {
    return this.reason
  }
}

export class Connection {
  private next = 1
  private readonly listeners = new Set<(message: ToWindow) => void>()
  private readonly attached = new Map<number, (frame: Uint8Array) => void>()

  constructor(private readonly port: MessagePort) {
    port.onmessage = ({ data }: MessageEvent<string | Uint8Array>) => {
      if (typeof data !== "string") {
        const { attach, frame } = splitAttached(data)
        this.attached.get(attach)?.(frame)
        return
      }
      const message = decode(data)
      for (const listener of this.listeners) listener(message)
    }
  }

  id() {
    return this.next++
  }

  send(message: ToDaemon) {
    this.port.postMessage(toJson(encode(message)))
  }

  listen(listener: (message: ToWindow) => void) {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }

  request<A>(message: (id: number) => ToDaemon, answer: (message: ToWindow, id: number) => A | undefined) {
    return Effect.callback<A, DaemonError>((resume) => {
      const id = this.id()
      const stop = this.listen((received) => {
        if (received._tag === "error" && received.id === id) {
          stop()
          resume(Effect.fail(new DaemonError({ reason: received.reason })))
          return
        }
        const found = answer(received, id)
        if (found === undefined) return
        stop()
        resume(Effect.succeed(found))
      })
      this.send(message(id))
      return Effect.sync(stop)
    })
  }

  ask(stream: string, type: string, payload: string) {
    return this.request(
      (id) => ({ _tag: "request", id, strm: stream, typ: type, payload }),
      (received, id) => (received._tag === "replied" && received.id === id ? received.reply : undefined),
    )
  }

  put(kind: string, text: string) {
    return this.request(
      (id) => ({ _tag: "putContent", id, kind, text }),
      (received, id) =>
        received._tag === "stored" && received.id === id ? { hash: received.hash, bytes: received.bytes } : undefined,
    )
  }

  read(hash: string) {
    return this.request(
      (id) => ({ _tag: "readContent", id, hash }),
      (received, id) => (received._tag === "content" && received.id === id ? received.text : undefined),
    )
  }

  saveSetting(pkg: string, key: readonly string[], value: unknown, label?: string) {
    return this.request(
      (id) => ({ _tag: "saveSetting", id, pkg, key, value: JSON.stringify(value) }),
      (received, id) => (received._tag === "saved" && received.value === id ? true : undefined),
    ).pipe(Effect.tap(() => Effect.sync(() => this.noteSetting(pkg, key, value, label))))
  }

  private noteSetting(pkg: string, key: readonly string[], value: unknown, label?: string) {
    const payload = settingNoted(pkg, key, value, label)
    if (payload !== null) Effect.runPromise(this.ask(TUNE, NOTE_SETTING, payload)).catch(() => undefined)
  }

  applyPreset(pkg: string, preset: string) {
    return this.request(
      (id) => ({ _tag: "applyPreset", id, pkg, preset }),
      (received, id) => (received._tag === "saved" && received.value === id ? true : undefined),
    )
  }

  savePreset(pkg: string, name: string) {
    return this.request(
      (id) => ({ _tag: "savePreset", id, pkg, name }),
      (received, id) => (received._tag === "saved" && received.value === id ? true : undefined),
    )
  }

  renamePreset(pkg: string, preset: string, name: string) {
    return this.request(
      (id) => ({ _tag: "renamePreset", id, pkg, preset, name }),
      (received, id) => (received._tag === "saved" && received.value === id ? true : undefined),
    )
  }

  removePreset(pkg: string, preset: string) {
    return this.request(
      (id) => ({ _tag: "removePreset", id, pkg, preset }),
      (received, id) => (received._tag === "saved" && received.value === id ? true : undefined),
    )
  }

  listSections() {
    return this.request(
      (id) => ({ _tag: "listSections", value: id }),
      (received, id) => (received._tag === "sections" && received.id === id ? received.sections : undefined),
    )
  }

  listContributions(kind: string) {
    return this.request(
      (id) => ({ _tag: "listContributions", id, kind }),
      (received, id) => (received._tag === "contributions" && received.id === id ? received.offered : undefined),
    )
  }

  listSettings() {
    return this.request(
      (id) => ({ _tag: "listSettings", value: id }),
      (received, id) =>
        received._tag === "settings" && received.id === id
          ? { settings: received.settings, file: received.file }
          : undefined,
    )
  }

  readBytes(hash: string) {
    return this.request(
      (id) => ({ _tag: "readBytes", id, hash }),
      (received, id) => (received._tag === "bytes" && received.id === id ? received.data : undefined),
    )
  }

  watch(stream: string, query: string, args: string) {
    return this.watching((id) => ({ _tag: "watch", id, strm: stream, query, args }))
  }

  watchSettings(pkg: string) {
    return this.watching((id) => ({ _tag: "watchSettings", id, pkg }))
  }

  private watching(start: (id: number) => ToDaemon) {
    return Stream.callback<Watched>((queue) =>
      Effect.acquireRelease(
        Effect.sync(() => {
          const id = this.id()
          const stop = this.listen((received) => {
            if ((received._tag === "answer" || received._tag === "unanswered") && received.id === id) {
              Queue.offerUnsafe(queue, received)
            }
          })
          this.send(start(id))
          return { id, stop }
        }),
        ({ id, stop }) =>
          Effect.sync(() => {
            stop()
            this.send({ _tag: "unwatch", value: id })
          }),
      ),
    )
  }

  followActivity(
    follow: Omit<WatchActivity, "id">,
    onItems: (items: readonly ActivityItem[]) => void,
    onProblem: (reason: string) => void,
  ) {
    const id = this.id()
    const stop = this.listen((received) => {
      if (received._tag === "activity" && received.id === id) onItems(received.items)
      if (received._tag === "error" && received.id === id) onProblem(received.reason)
    })
    this.send({ _tag: "watchActivity", id, ...follow })
    return () => {
      stop()
      this.send({ _tag: "unwatch", value: id })
    }
  }

  attach(stream: string, frames: (frame: Uint8Array) => void) {
    const id = this.id()
    this.attached.set(id, frames)
    this.send({ _tag: "attach", id, strm: stream })
    return () => {
      this.attached.delete(id)
      this.send({ _tag: "detach", value: id })
    }
  }
}
