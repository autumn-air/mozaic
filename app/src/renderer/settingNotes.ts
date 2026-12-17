export const MOST_SETTING_TEXT = 20

const SECRET_WORDS = ["token", "secret", "password", "credential", "apikey", "api-key"]

const secretKey = (key: readonly string[]): boolean =>
  key.some((part) => SECRET_WORDS.some((word) => part.toLowerCase().includes(word)))

const plain = (value: unknown): boolean =>
  typeof value === "boolean" ||
  typeof value === "number" ||
  (typeof value === "string" && value.length <= MOST_SETTING_TEXT)

export const MOST_LABEL = 60

export const settingNoted = (pkg: string, key: readonly string[], value: unknown, label = ""): string | null =>
  secretKey(key) || !plain(value)
    ? null
    : JSON.stringify({ pkg, key, value: JSON.stringify(value), label: label.slice(0, MOST_LABEL) })
