import { CodeOpening } from "../generated/mozaic_file.ts"
import type { Excerpting } from "./atoms.ts"
import { named } from "./settingRows.ts"

const CODE_FROM_CLAUDE = "code-from-claude"

export const opensWhole = (values: unknown) =>
  named(CodeOpening, values, CODE_FROM_CLAUDE, "theWholeFile") === "theWholeFile"

export const excerptOpening = (values: unknown, path: string, line: number): Excerpting => ({
  path,
  line,
  whole: opensWhole(values),
})
