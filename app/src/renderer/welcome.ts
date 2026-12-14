import { nextPlace, type Rect } from "./canvas.ts"
import type { DropdownChoice } from "./Dropdown.tsx"
import { PROVIDER_WANTED } from "./hosts.ts"
import { AGENT, CANVAS, TERMINAL } from "./kinds.ts"

export type Showing = "terminal" | "claude" | "palette" | "extension" | "customize" | "new"

export type Group = "Set it up" | "Use it" | "Change it"

export type Question = "setup" | "tuneUps" | "folder" | "theme" | "font" | "size" | "agent" | "build"

export type Step = {
  readonly title: string
  readonly how: string
  readonly show: Showing | null
  readonly group: Group
  readonly asks?: readonly Question[]
}

export const READY_PROMPT =
  "Make me an extension that lists the Azure DevOps pull requests waiting on my review, in the right sidebar, with a button to open each one."

export const TUNE_NOTICE = {
  title: "Tune-ups reviews how you work",
  said: "Welcome · Set it up",
  how: "Once a day, after you've been away 30 minutes, it asks Claude to look at where your sessions got stuck and suggests fixes you can accept or undo. Once a week it also checks which model each thing runs on and offers ideas. It runs on Opus at high effort, on your Claude plan.",
  keep: "Keep it on",
  turnOff: "Turn it off",
} as const

export const STEPS: readonly Step[] = [
  {
    title: "Check your setup",
    how: "Your agent needs its program installed and signed in, and node. Each thing missing has a button that types its fix into a new terminal; press Return to run it.",
    show: null,
    group: "Set it up",
    asks: ["setup", "tuneUps"],
  },
  {
    title: "Add your first project",
    how: "A workspace holds the folders you work in. Add the folder of what you're working on and Files shows it.",
    show: null,
    group: "Set it up",
    asks: ["folder"],
  },
  {
    title: "Pick your look",
    how: "Follow macOS, or pick a theme. ⌘P → Themes changes it any time.",
    show: null,
    group: "Set it up",
    asks: ["theme"],
  },
  {
    title: "Run a command",
    how: "Type it in a terminal and press Return. It becomes a block with its output, how long it took, and whether it worked, and its ⋮ menu can ask your agent about it.",
    show: "terminal",
    group: "Use it",
    asks: ["font", "size"],
  },
  {
    title: "Type @ to ask your agent",
    how: "Start a terminal's line with @ and say what you'd like. Your agent works in that terminal's folder; ⌫ on an empty line goes back to the shell.",
    show: "claude",
    group: "Use it",
    asks: ["agent"],
  },
  {
    title: "⌘P finds anything",
    how: "Commands, workspaces, panels, settings, and themes, by a few letters of their name.",
    show: "palette",
    group: "Use it",
  },
  {
    title: "See what an extension does",
    how: "The terminal, your agent, git, and the buttons on these rails are all extensions. Open git to see what it adds.",
    show: "extension",
    group: "Change it",
  },
  {
    title: "Change one with your agent",
    how: "Change it with your agent… makes your own copy, and your agent changes it while it rebuilds in front of you. Once you've kept a change you can make a PR.",
    show: "customize",
    group: "Change it",
  },
  {
    title: "Make your own",
    how: "New extension starts one from a template, and your agent can build it with you.",
    show: "new",
    group: "Change it",
    asks: ["build"],
  },
]

export const GROUPS: readonly Group[] = ["Set it up", "Use it", "Change it"]

export const stepsIn = (group: Group) => STEPS.filter((step) => step.group === group)

export const EXTENSIONS_PAGES: { readonly [show in "extension" | "customize" | "new"]: string } = {
  extension: "mozaic:git",
  customize: "mozaic:git",
  new: ":new",
}

export const FIRST_SIZES = { terminal: { w: 470, h: 600 }, welcome: { w: 410, h: 600 } }

export type FirstPlaces = { readonly terminal: Rect; readonly welcome: Rect }

export const firstPlaces = (): FirstPlaces => {
  const terminal = { x: 0, y: 0, ...FIRST_SIZES.terminal }
  return { terminal, welcome: nextPlace([terminal], FIRST_SIZES.welcome) }
}

export const FIRST_SETTINGS: {
  readonly [question in Exclude<Question, "setup" | "tuneUps" | "folder" | "build">]: { pkg: string; key: string }
} = {
  theme: { pkg: CANVAS, key: "theme" },
  font: { pkg: TERMINAL, key: "font" },
  size: { pkg: TERMINAL, key: "fontSize" },
  agent: { pkg: AGENT, key: "provider" },
}

export const welcomeDue = (since: string, welcomed: boolean) => since !== "" && !welcomed

export const UNCHECKED = "Checked the first time you type @ in a terminal"

export type InstalledExtension = { readonly pkg: string; readonly hears: readonly string[] }

const providerName = (pkg: string) => {
  const name = pkg.slice(pkg.indexOf(":") + 1)
  return `${name.charAt(0).toUpperCase()}${name.slice(1)}`
}

export const firstProviders = (installed: readonly InstalledExtension[]): readonly DropdownChoice[] => [
  { value: "", name: "Automatic", description: UNCHECKED, group: null },
  ...installed
    .filter(({ pkg, hears }) => pkg !== AGENT && hears.includes(PROVIDER_WANTED))
    .map(
      ({ pkg }): DropdownChoice => ({
        value: pkg.slice(pkg.indexOf(":") + 1),
        name: providerName(pkg),
        description: UNCHECKED,
        group: null,
      }),
    ),
]
