import { useEffect, useEffectEvent, useState } from "react"
import { failure } from "./requests.ts"
import { filledDescription, type Heading, type MenuAction, wantsTarget } from "./textMenu.ts"

const PENDING = "…"

type Said = { readonly key: string; readonly text: string }

export const useDescription = ({ description, target }: MenuAction) => {
  const key = description != null && wantsTarget(description) && target !== undefined ? target.key : null
  const [said, setSaid] = useState<Said>()
  const asked = useEffectEvent(() => target?.text() ?? Promise.resolve(""))

  useEffect(() => {
    if (key === null || description == null) return
    let current = true
    asked().then(
      (text) => {
        if (current) setSaid({ key, text: filledDescription(description, text) })
      },
      (error: unknown) => {
        if (current) setSaid({ key, text: failure(error) })
      },
    )
    return () => {
      current = false
    }
  }, [key, description])

  if (description == null) return null
  if (!wantsTarget(description)) return description
  return said !== undefined && said.key === key ? said.text : filledDescription(description, PENDING)
}

export const headedLabel = (label: string, heading: Heading | null | undefined) =>
  heading == null ? label : [label, heading.name, heading.detail].filter((part) => part !== null).join(", ")
