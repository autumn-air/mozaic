import { opensOutside } from "../main/links.ts"
import { confirmed } from "./alerts.ts"
import { SKETCH_LINK } from "./hosts.ts"
import { type Answering, answered, failure } from "./requests.ts"

type Ask = (type: string, payload: string) => Promise<unknown>

type Confirm = (title: string, detail: string, action: string) => Promise<boolean>

export const linkAllowed = async (url: string, ask: Ask, confirm: Confirm): Promise<boolean> => {
  if (!opensOutside(url)) return true
  const why = await ask(SKETCH_LINK, JSON.stringify({ url }))
  if (typeof why !== "string") return true
  return confirm("Open this web page?", `${why} It opens ${url}`, "Open")
}

export const mayOpen = (answering: Answering, url: string): Promise<boolean> =>
  linkAllowed(url, (type, payload) => answered(answering, type, payload), confirmed).catch((error: unknown) =>
    confirmed("Open this web page?", `Mozaic couldn't check this link: ${failure(error)}. It opens ${url}`, "Open"),
  )
