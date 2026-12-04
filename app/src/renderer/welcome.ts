export type Showing = "terminal" | "claude" | "palette" | "scratch" | "settings"

export type Step = { readonly title: string; readonly how: string; readonly show: Showing }

export const STEPS: readonly Step[] = [
  {
    title: "Run a command",
    how: "Type it in a terminal and press Return. It becomes a block with its output, how long it took, and whether it worked, and its ⋮ menu can ask Claude about it.",
    show: "terminal",
  },
  {
    title: "Type @ to ask Claude",
    how: "Start a terminal's line with @ and say what you'd like. Claude works in that terminal's folder; ⌫ on an empty line goes back to the shell.",
    show: "claude",
  },
  {
    title: "⌘P finds anything",
    how: "Commands, workspaces, panels, settings, and themes, by a few letters of their name.",
    show: "palette",
  },
  {
    title: "A scratch for a quick shell or note",
    how: "A throwaway shell, note, or question that floats over the canvas. Keep it in your workspace or let it go.",
    show: "scratch",
  },
  {
    title: "Make it yours in Settings",
    how: "Themes, layout, shortcuts, what notifies you, and each extension's own settings.",
    show: "settings",
  },
]

export const EVERYTHING = {
  title: "Everything here is an extension",
  how: "Terminals, Claude, git, and the apps on these rails are all extensions. Open one to see what it adds, Customize… it, or make your own from a template.",
}

export const welcomeDue = (since: string, welcomed: boolean) => since !== "" && !welcomed
