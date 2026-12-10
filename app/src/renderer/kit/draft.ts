import { useEffect, useRef, useState } from "react"

export function useDraft(saved: string) {
  const [text, setText] = useState(saved)
  const editing = useRef(false)

  useEffect(() => {
    if (!editing.current) setText(saved)
  }, [saved])

  const edit = (next: string) => {
    editing.current = true
    setText(next)
  }

  const settle = (next: string) => {
    editing.current = false
    setText(next)
  }

  return { text, edit, settle }
}
