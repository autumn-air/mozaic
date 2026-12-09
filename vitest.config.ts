import { defineConfig } from "vitest/config"

export default defineConfig({
  test: {
    include: ["packages/*/test/**/*.test.ts", "app/test/**/*.test.{ts,tsx}"],
    setupFiles: ["app/test/unlimitedTokenizing.ts"],
    testTimeout: 30_000,
  },
})
