import { useAtomValue } from "@effect/atom-react"
import { Option } from "effect"
import {
  type ClipboardEvent,
  type CompositionEvent,
  type FormEvent,
  useContext,
  useEffect,
  useEffectEvent,
  useRef,
} from "react"
import type { ToDaemon } from "../generated/mozaic_window.ts"
import { inputModesAtom, paletteAtom, sizeAtom } from "./atoms.ts"
import type { Connection } from "./connection.ts"
import { Grid } from "./grid.ts"
import { entersField, entersSearch, keepsFocus, pressed } from "./keys.ts"
import type { Metrics } from "./painter.ts"
import { Focused, Zoom } from "./panel.ts"
import { pointer } from "./pointer.ts"
import { firstFitting } from "./screen.ts"
import { TerminalTuned } from "./terminalTuning.ts"

const HINT_GAP = 2

type Props = {
  connection: Connection
  stream: string
  metrics: Metrics
  onSent: () => void
  onField: (prefix: string) => void
  onSearch: () => void
}

export function Live({ connection, stream, metrics, onSent, onField, onSearch }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const input = useRef<HTMLTextAreaElement>(null)
  const area = useRef<HTMLLabelElement>(null)
  const hint = useRef<HTMLSpanElement>(null)
  const grid = useRef<Grid>(null)
  const size = useAtomValue(sizeAtom(stream))
  const focused = useContext(Focused)
  const zoom = useContext(Zoom)
  const palette = useAtomValue(paletteAtom)
  const { cursor, optionAsMeta } = useContext(TerminalTuned)
  const modes = useAtomValue(inputModesAtom)
  const prefixes = modes.map(({ value }) => value.prefix)
  const hints = useEffectEvent(() => [
    `Type ${[...modes.map(({ value }) => `${value.prefix} for ${value.title}`), "? to search"].join(", ")}`,
    [...modes.map(({ value }) => `${value.prefix} ${value.title}`), "? search"].join(" · "),
  ])

  useEffect(() => {
    const view = canvas.current
    if (!view) return
    const placeInput = () => {
      const { screen } = live
      const top = `${(screen.cursor.line - screen.liveTop) * metrics.height}px`
      input.current?.style.setProperty("left", `${screen.cursor.column * metrics.width}px`)
      input.current?.style.setProperty("top", top)
      const shown = hint.current
      if (!shown) return
      const fitting = firstFitting(screen.roomAfterCursor() - HINT_GAP * 2, hints())
      shown.hidden = !screen.emptyInput || screen.altScreen || fitting === undefined
      if (fitting !== undefined) shown.textContent = fitting
      shown.style.setProperty("left", `${(screen.cursor.column + HINT_GAP) * metrics.width}px`)
      shown.style.setProperty("top", top)
    }
    const live = new Grid(view, metrics, palette, cursor, (screen) => {
      area.current?.toggleAttribute("data-fullscreen", screen.altScreen)
      placeInput()
    })
    grid.current = live
    const detach = connection.attach(stream, (bytes) => live.receive(bytes))
    const stopPointer = area.current
      ? pointer(view, area.current, live, metrics.height, (action, { line, column }, mods) =>
          connection.send({ _tag: "mouse", strm: stream, action, column, line, mods }),
        )
      : () => {}
    return () => {
      detach()
      live.dispose()
      stopPointer()
    }
  }, [connection, stream, metrics, palette, cursor])

  useEffect(() => {
    if (focused) input.current?.focus({ preventScroll: true })
  }, [focused])

  useEffect(() => grid.current?.zoom(Math.max(1, zoom)), [zoom])

  const onCopy = useEffectEvent((event: globalThis.ClipboardEvent) => {
    const text = focused && grid.current?.copied()
    if (!text || !document.getSelection()?.isCollapsed) return
    event.clipboardData?.setData("text/plain", text)
    event.preventDefault()
  })

  useEffect(() => {
    document.addEventListener("copy", onCopy)
    return () => document.removeEventListener("copy", onCopy)
  }, [])

  useEffect(() => {
    if (Option.isSome(size)) connection.send({ _tag: "resize", strm: stream, ...size.value })
  }, [connection, stream, size])

  const typed = (message: ToDaemon) => {
    grid.current?.clear()
    grid.current?.screen.typed()
    if (hint.current) hint.current.hidden = true
    connection.send(message)
  }

  const text = (value: string, paste: boolean) => {
    if (value) typed({ _tag: "text", strm: stream, text: value, paste })
  }

  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    const typing = input.current
    if (!focused || !typing || !(event.target instanceof Element)) return
    if (event.target !== typing && event.target.closest("a, button, input, select, textarea")) return
    if (entersSearch(event) && grid.current?.screen.emptyInput) {
      event.preventDefault()
      onSearch()
      return
    }
    const field = entersField(event, prefixes)
    if (field !== null && grid.current?.screen.emptyInput) {
      event.preventDefault()
      onField(field)
      return
    }
    const key = pressed(event, optionAsMeta)
    if (!key) {
      if (event.target !== typing && !keepsFocus(event)) typing.focus({ preventScroll: true })
      return
    }
    event.preventDefault()
    if ("text" in key) {
      typed({ _tag: "text", strm: stream, text: key.text, paste: false })
      return
    }
    typed({ _tag: "key", strm: stream, ...key })
    if (key.key._tag === "named" && key.key.value === "enter") onSent()
  })

  useEffect(() => {
    addEventListener("keydown", onKeyDown)
    return () => removeEventListener("keydown", onKeyDown)
  }, [])

  const onInput = (event: FormEvent<HTMLTextAreaElement>) => {
    if ((event.nativeEvent as InputEvent).isComposing) return
    text(event.currentTarget.value, false)
    event.currentTarget.value = ""
  }

  const onCompositionEnd = (event: CompositionEvent<HTMLTextAreaElement>) => {
    text(event.data, false)
    event.currentTarget.value = ""
  }

  const onPaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    event.preventDefault()
    text(event.clipboardData.getData("text/plain"), true)
  }

  return (
    <label ref={area} className="live">
      <canvas ref={canvas} />
      <span
        ref={hint}
        className="prompt-hint"
        style={{ font: `${metrics.size}px ${metrics.font}`, lineHeight: `${metrics.height}px` }}
        hidden
      />
      <textarea
        ref={input}
        className="keys"
        aria-label="Terminal input"
        autoCapitalize="off"
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        onInput={onInput}
        onCompositionEnd={onCompositionEnd}
        onPaste={onPaste}
      />
    </label>
  )
}
