import { Effect, Result, Schema, SchemaTransformation } from "effect"
import { Base64 } from "effect/encoding"

const wellFormed = (s: string) => s.isWellFormed()
const shortestF32 = (n: number) => {
  for (let precision = 1; precision <= 9; precision++) {
    const candidate = Number(n.toPrecision(precision))
    if (Object.is(Math.fround(candidate), n)) return candidate
  }
  return n
}
const canonicalBase64 = (s: string) =>
  Result.match(Base64.decode(s), { onFailure: () => false, onSuccess: (bytes) => Base64.encode(bytes) === s })
const int = (minimum: number, maximum: number) => Schema.Int.check(Schema.isBetween({ minimum, maximum }))
const canonicalInteger = (s: string) => /^(0|-?[1-9][0-9]*)$/.test(s)
const bigint = (minimum: bigint, maximum: bigint) =>
  Schema.String.check(Schema.makeFilter(canonicalInteger, { expected: "a canonical decimal integer" })).pipe(
    Schema.decodeTo(Schema.BigIntFromString.check(Schema.isBetweenBigInt({ minimum, maximum }))),
  )

export const OptionalField = <S extends Schema.Constraint>(schema: S) =>
  Schema.NullOr(schema).pipe(Schema.withDecodingDefaultKey(Effect.succeed(null)))
export const WitBool = Schema.Boolean
export const U8 = int(0, 255)
export const U16 = int(0, 65535)
export const U32 = int(0, 4294967295)
export const S8 = int(-128, 127)
export const S16 = int(-32768, 32767)
export const S32 = int(-2147483648, 2147483647)
export const U64 = bigint(0n, 18446744073709551615n)
export const S64 = bigint(-9223372036854775808n, 9223372036854775807n)
export const F64 = Schema.Finite
const F32_MAX = 3.4028234663852886e38
const F32_ROUNDING_LIMIT = 3.4028235677973366e38
export const F32 = Schema.Finite.check(
  Schema.isBetween({
    minimum: -F32_ROUNDING_LIMIT,
    maximum: F32_ROUNDING_LIMIT,
    exclusiveMinimum: true,
    exclusiveMaximum: true,
  }),
).pipe(
  Schema.decodeTo(
    Schema.Finite.check(Schema.isBetween({ minimum: -F32_MAX, maximum: F32_MAX })),
    SchemaTransformation.transform({ decode: Math.fround, encode: (n: number) => shortestF32(Math.fround(n)) }),
  ),
)
export const WitString = Schema.String.check(Schema.makeFilter(wellFormed, { expected: "well-formed UTF-16" }))
export const Char = Schema.String.check(
  Schema.makeFilter((s: string) => wellFormed(s) && [...s].length === 1, { expected: "a single Unicode scalar value" }),
)
export const Bytes = Schema.String.check(Schema.makeFilter(canonicalBase64, { expected: "canonical base64" })).pipe(
  Schema.decodeTo(Schema.Uint8Array, SchemaTransformation.uint8ArrayFromBase64String),
)

export const fieldKey = (name: string) =>
  name
    .split("-")
    .filter((word) => word !== "")
    .map((word, index) => (index === 0 ? word : word.charAt(0).toUpperCase() + word.slice(1)))
    .join("")

export const toJson = (value: unknown): string =>
  JSON.stringify(value, (_, v) => (typeof v === "bigint" ? v.toString() : v))
