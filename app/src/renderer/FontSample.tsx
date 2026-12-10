import { FONT_SAMPLE } from "./fonts.ts"

export function FontSample({ face }: { face: string }) {
  return (
    <span className="font-sample" style={{ fontFamily: face }} aria-hidden="true">
      {FONT_SAMPLE}
    </span>
  )
}
