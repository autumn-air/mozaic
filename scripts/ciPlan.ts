export type Checks = { readonly rust: boolean; readonly window: boolean }

const BOTH: Checks = { rust: true, window: true }
const RUST: Checks = { rust: true, window: false }
const WINDOW: Checks = { rust: false, window: true }
const NEITHER: Checks = { rust: false, window: false }

const KNOWN: readonly (readonly [RegExp, Checks])[] = [
  [/^app\/(src\/generated|test\/fixtures)\//, BOTH],
  [/^packages\/wit-json\/test\/generated\//, BOTH],
  [/^crates\/mozaic-log\/src\/lib\.rs$/, BOTH],
  [/^(app|packages)\//, WINDOW],
  [/^scripts\/[^/]+\.ts$/, WINDOW],
  [/^\.claude\/.*\.json$/, WINDOW],
  [/^(package|biome|tsconfig)\.json$/, WINDOW],
  [/^(bun\.lock|bunfig\.toml|vitest\.config\.ts|lefthook\.yml|CHANGELOG\.md|README\.md)$/, WINDOW],
  [/^(crates|engines|extensions|fixtures|templates)\/.*(\.rs|\/Cargo\.(toml|lock))$/, RUST],
  [/^(Cargo\.(toml|lock)|(rust-toolchain|clippy|\.config\/nextest)\.toml)$/, RUST],
  [/^docs\/extensions\//, RUST],
  [/^(docs|\.claude|\.github)\/.*\.(md|png|gif)$/, NEITHER],
  [/^([^/]+\.md|LICENSE)$/, NEITHER],
]

const checksForFile = (file: string): Checks => KNOWN.find(([pattern]) => pattern.test(file))?.[1] ?? BOTH

export const checksFor = (files: readonly string[] | null): Checks => {
  if (!files?.length) return BOTH
  const needed = files.map(checksForFile)
  return { rust: needed.some(({ rust }) => rust), window: needed.some(({ window }) => window) }
}
