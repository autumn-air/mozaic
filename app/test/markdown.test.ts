// @vitest-environment jsdom
import { beforeAll, describe, expect, it } from "vitest"
import type { CodeColors } from "../src/generated/mozaic_canvas.ts"
import { preload } from "../src/renderer/languages.ts"
import { markdown } from "../src/renderer/markdown.ts"

const html = (text: string, language: string | null = null, colors: CodeColors = "full") => {
  const holder = document.createElement("div")
  holder.append(markdown(text, language, colors))
  return holder.innerHTML
}

beforeAll(() => preload(["wit", "typescript", "rust", "json", "sh", "markdown"]))

describe("an agent's markdown", () => {
  it("renders as HTML with its code highlighted, WIT included", () => {
    const rendered = html("**Done.** See `a.rs`.\n\n```wit\nrecord turn { seq: u64 }\n```")
    expect(rendered).toContain("<strong>Done.</strong>")
    expect(rendered).toContain('<code class="path">a.rs</code>')
    expect(rendered).toContain('<span class="tok-keyword">record</span>')
    expect(rendered).toContain('<span class="tok-type">u64</span>')
  })

  it("colors inline code in the turn's language and leaves paths and plain words alone", () => {
    const rendered = html(
      "It ran `Math.max(removed.length, added.length)` in `app/src/renderer/diff.ts:62`.",
      "typescript",
    )
    expect(rendered).toContain('<span class="tok-function">max</span>')
    expect(rendered).toContain('<span class="tok-property">length</span>')
    expect(rendered).toContain('<code class="path">app/src/renderer/diff.ts:62</code>')
    expect(html("Call `pairs` on `a < b`.")).toContain("<code>pairs</code>")
    expect(html("See `https://example.com/a.rs`.")).toContain("<code>https://example.com/a.rs</code>")
  })

  it("when quiet, colors blocks whose language is named or evident, and plain colors nothing", () => {
    const text =
      "It prints `hello from <path>`.\n\n```ts\nconst port = 3000\n```\n\n```\nconst port = 3000\n```\n\nIn `a.ts`:\n\n```\nconst port = 3000\n```"
    const quiet = html(text, "typescript", "quiet")
    expect(quiet).toContain("<code>hello from &lt;path&gt;</code>")
    expect(quiet.match(/<span class="tok-keyword">const<\/span>/g)).toHaveLength(3)
    expect(html("```\nlet port = 3000\n```", null, "quiet")).toContain("<code>let port = 3000</code>")
    expect(html(text, "typescript", "plain")).not.toContain("tok-")
  })

  it("keeps no script, handler, or javascript link an agent writes", () => {
    const rendered = html(
      '<script>alert(1)</script><img src="x.png" onerror="alert(2)">\n\n[click](javascript:alert(3))',
    )
    expect(rendered).not.toContain("<script")
    expect(rendered).not.toContain("onerror")
    expect(rendered).toContain("<a>click</a>")
  })

  it("colors code inside a Markdown block in its own language", () => {
    const rendered = html("````markdown\n# Title\n\n```rust\nfn main() {}\n```\n````")
    expect(rendered).toContain('<span class="tok-heading')
    expect(rendered).toContain('<span class="tok-keyword">fn</span>')
  })
})
