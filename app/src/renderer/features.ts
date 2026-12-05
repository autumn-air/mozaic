import { Schema } from "effect"
import { Feature as Offered } from "../generated/mozaic_ui.ts"
import type { OfferedContribution, OfferedSection } from "../generated/mozaic_window.ts"

export type Feature = {
  readonly key: string
  readonly id: string
  readonly date: string
  readonly area: string
  readonly title: string
  readonly how: string
  readonly app?: string | null
  readonly settings?: string | null
  readonly welcome?: boolean | null
}

const MOZAIC = "Mozaic"

export const FEATURES: readonly Feature[] = [
  {
    key: "sketch-notes",
    id: "sketch-notes",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Notes on your picks, and Send my picks",
    how: "In a sketch your agent drew, pick a tab, dropdown, or checklist option and choose Add a note… under it to say why or what you'd change. Send my picks at the bottom sends every pick and note back to your agent.",
  },
  {
    key: "settings-nine-tabs",
    id: "settings-nine-tabs",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Settings in nine tabs",
    how: "Settings now has Appearance, Workspaces and layout, Terminal, Your agent, Notifications, Files and sketches, Web pages, Advanced, and Shortcuts. Each presets row comes first on its tab with the settings it sets under Customize, Theme is one row, and where each app opens sits beside its rail button in Workspaces and layout.",
    settings: "theme",
  },
  {
    key: "sidebar-width",
    id: "sidebar-width",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Make a sidebar wider",
    how: "Drag the inner edge of either sidebar to make it wider or narrower, or double-click the edge to put it back. Each side remembers its width. Pages in a narrow sidebar now put each label above its value instead of squeezing both onto one line.",
  },
  {
    key: "feedback-without-gh",
    id: "feedback-without-gh",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Send feedback works without gh",
    how: "If gh isn't installed or signed in, Send feedback now opens your issue in the browser already filled in, and says so: press Submit new issue there. mozaic doctor also checks that gh is signed in.",
  },
  {
    key: "feedback-says-whats-sent",
    id: "feedback-says-whats-sent",
    date: "2026-12-05",
    area: MOZAIC,
    title: "Send feedback says what it sends",
    how: "Under Send as an issue, a line says the issue is public on GitHub, and What's sent opens to the exact lines it adds: Mozaic's and macOS's versions and the names of your extensions.",
  },
  {
    key: "naming-the-agent",
    id: "naming-the-agent",
    date: "2026-12-05",
    area: MOZAIC,
    title: "Your agent, named where it works",
    how: "Where an agent is running, Mozaic names it, and where it explains or starts one it says your agent: Send feedback's second button is Change it with your agent, and a command's menu says Ask your agent: when no agent has said its name.",
  },
  {
    key: "agent-does-what-you-do",
    id: "agent-does-what-you-do",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Your agent can do what you can",
    how: "Ask your agent to dock a panel in the left or right sidebar and put it back, or to open Welcome. Its calls to Mozaic's own tools now read in plain words, such as Terminal command output, from the moment they start.",
  },
  {
    key: "first-run-welcome",
    id: "first-run-welcome",
    date: "2026-12-04",
    area: MOZAIC,
    title: "A first launch you can start from",
    how: "A new Mozaic shows your terminal and Welcome side by side, with the cursor ready in the terminal. Welcome now has Use it and Change it: see what an extension does, change one with your agent, and make your own, each with a Show me.",
    app: "welcome",
  },
  {
    key: "daemon-restarts-itself",
    id: "daemon-restarts-itself",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Daemon updates land by themselves",
    how: "When a merge changes the daemon, it restarts once no Claude is mid-work, or when you click Deploy now in the Update chip. Terminals keep running, every Claude carries on, and the window says mozaicd restarting, then reconnects by itself instead of asking you to click Reconnect.",
  },
  {
    key: "window-restarts-itself",
    id: "window-restarts-itself",
    date: "2026-12-04",
    area: MOZAIC,
    title: "The window restarts itself",
    how: "After a new build that changes the window's main process, Mozaic closes and reopens once you pause for ten seconds, or at once while another app is in front. It opens where you left it, at the same size, on every launch.",
  },
  {
    key: "window-reloads-itself",
    id: "window-reloads-itself",
    date: "2026-12-04",
    area: MOZAIC,
    title: "The window reloads itself",
    how: "After a new build of the window, Mozaic refreshes once you pause for ten seconds, or at once while another app is in front. Unsaved file edits, a Scratch note, and the field you were typing in come back as they were.",
  },
  {
    key: "kit-blocks",
    id: "kit-blocks",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Bars, headings with folds, and empty states",
    how: "Click your Claude usage on the top rail to see each limit as a bar. Open the Inbox with nothing waiting, or Files with no folders, for the new empty states, and open an extension's page, then See your changes, to fold its changes under a heading.",
  },
  {
    key: "button-rows-segments",
    id: "button-rows-segments",
    date: "2026-12-04",
    area: MOZAIC,
    title: "Choices as segments",
    how: "Open Settings and look at Appearance or any setting with a few options: they sit side by side as segments instead of a dropdown, and buttons on a page share one row.",
  },
  {
    key: "quiet-fills",
    id: "quiet-fills",
    date: "2026-12-04",
    area: MOZAIC,
    title: "A quieter look",
    how: "Groups are soft fills instead of outlined boxes, headings are in sentence case, buttons are filled, and dim text is readable in every theme. Open Settings, Extensions, or the Inbox to see it; Latte's grey text and blue are darker.",
  },
  {
    key: "new-panel-menu",
    id: "new-panel-menu",
    date: "2026-12-04",
    area: MOZAIC,
    title: "New panel in one place",
    how: "Right-click the canvas and pick New panel: the last three kinds you made come first, then every kind A to Z. The New panel button beside Canvas and List, and ⇧⌘N, open the same list, in the List view too.",
  },
  {
    key: "dock-panels",
    id: "dock-panels",
    date: "2026-11-24",
    area: MOZAIC,
    title: "Dock a panel in a sidebar",
    how: "Open a terminal as a tab and drag its tab onto the left or right rail, or pick Dock in the left sidebar from a panel's ⋮: it gets its own rail button and stays beside you in every workspace. Put back, or dragging its rail button onto the canvas, returns it to the workspace you're in.",
  },
  {
    key: "mouse-back",
    id: "mouse-back",
    date: "2026-11-24",
    area: MOZAIC,
    title: "The mouse's back button",
    how: "Open an extension's page in Extensions and press your mouse's back button: it goes back to the list. On a web page in a panel, back and forward go through its history.",
    app: "extensions",
  },
  {
    key: "welcome",
    id: "welcome",
    date: "2026-11-23",
    area: MOZAIC,
    title: "A Welcome guide",
    how: "A new Mozaic opens a Welcome panel beside its first terminal: things to try, each with a Show me button. ⌘P → Show Welcome opens it again.",
    app: "welcome",
  },
  {
    key: "one-alert",
    id: "one-alert",
    date: "2026-11-23",
    area: MOZAIC,
    title: "One way to ask before closing",
    how: "Close a panel while something runs in it, close a workspace, or reset a copy: Mozaic asks in one alert with buttons named for what they do, Cancel first for Return and Escape. Closing an edited file offers Save, Don't Save, or Cancel.",
  },
  {
    key: "your-shortcuts",
    id: "your-shortcuts",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Shortcuts you choose",
    how: "Settings → Shortcuts lists every menu command with its keys: click one and press new keys, with ⌘, ⌥, or ⌃ held, and the menu bar uses them at once. Reset goes back.",
  },
  {
    key: "settings-tabs",
    id: "settings-tabs",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Settings by what's in each tab",
    how: "Settings' tabs say what they hold, like Appearance and layout or Notifications, with the theme picked from a menu. Notifications also shows when Terminal and Claude announce what finished.",
  },
  {
    key: "panel-names",
    id: "panel-names",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Name a panel",
    how: "A panel's ⋮ menu → Rename… names it wherever it shows; Use its own name goes back.",
  },
  {
    key: "presets-in-use",
    id: "presets-in-use",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Presets say when they're in use",
    how: "In Settings, a preset whose values are all in effect reads in use, and the ▾ beside one of yours renames it or moves it to the Trash.",
  },
  {
    key: "mac-shortcuts",
    id: "mac-shortcuts",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Mac shortcuts for workspaces, tabs, and panels",
    how: "⌘N makes a workspace, ⌘T a terminal, and ⌘1 to ⌘9 open a workspace by its place in the list. ⌘⇧] and ⌘⇧[ go between tabs, ⌃Tab and ⌃⇧Tab between panels, ⌥⌘ and an arrow moves the panel you're in, and ⌥⌘⇧ and an arrow resizes it. The menu bar lists them all.",
  },
  {
    key: "keyboard-throughout",
    id: "keyboard-throughout",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Menus, trees, and dialogs from the keyboard",
    how: "Every menu takes the arrow keys, Return, and Escape; the Files tree moves with the arrows, opening and closing folders with → and ←; dialogs and the Inbox start with the keyboard inside them and hand it back when they close; Escape in a sidebar goes back to the panel you were in.",
  },
  {
    key: "scratch-button",
    id: "scratch-button",
    date: "2026-11-23",
    area: MOZAIC,
    title: "A button for scratches",
    how: "Click the pencil beside ⌘P in the top bar to start a scratch: a quick shell, note, question to Claude, or HTTP call. Escape there shows the whole palette.",
  },
  {
    key: "prompt-hint",
    id: "prompt-hint",
    date: "2026-11-23",
    area: MOZAIC,
    title: "An empty prompt says what @ and ? do",
    how: "Click into a terminal whose prompt is empty: faint text after the cursor says @ asks Claude and ? searches your commands and prompts, when the line has room.",
  },
  {
    key: "numbered-names",
    id: "numbered-names",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Panels with one name are numbered",
    how: "Open two terminals in one folder: they read home and home 2 in their headers, tabs, the list, and the palette, and the list tags each by its kind, like Terminal or File.",
  },
  {
    key: "close-in-front",
    id: "close-in-front",
    date: "2026-11-23",
    area: MOZAIC,
    title: "⌘W closes what's in front",
    how: "Press ⌘W: it closes the open dialog or scratch, else the tab you're on, else the panel you're in, asking first when something's running or unsaved, with Save for a file. ⇧⌘W closes the window.",
  },
  {
    key: "unsaved-edits",
    id: "unsaved-edits",
    date: "2026-11-23",
    area: MOZAIC,
    title: "Unsaved edits show",
    how: "Edit a file: a dot beside its name says it isn't saved, ⌘S says Saved, and closing it asks to save. A note scratch you dismiss keeps its text for the next one.",
  },
  {
    key: "find-bar",
    id: "find-bar",
    date: "2026-11-19",
    area: MOZAIC,
    title: "Find in a file or a terminal",
    how: "In a file panel, reading or editing, or in a terminal's stream, press ⌘F and type: every match is marked, Return or ⌘G goes to the next (⇧ for the previous), Aa matches case, and Escape closes it. Select a word first to find that.",
  },
  {
    key: "extension-features",
    id: "extension-features",
    date: "2026-11-16",
    area: MOZAIC,
    title: "What's new comes from each extension, with Show me",
    how: "Open What's new: each entry is tagged with the extension that added it, and Show me opens its app or its place in Settings. An extension lists its own as [[feature]] tables in its mozaic.toml; see extensions/git/mozaic.toml.",
  },
  {
    key: "ext-link",
    id: "ext-link",
    date: "2026-11-13",
    area: MOZAIC,
    title: "Your own extensions",
    how: "Run target/debug/mozaic ext link <extension folder> from the Mozaic checkout: it builds the folder and Mozaic loads it within a few seconds. One with a built-in's package replaces the built-in. mozaic ext unlink <name> takes it back out.",
  },
  {
    key: "mozaic-build",
    id: "mozaic-build",
    date: "2026-11-13",
    area: MOZAIC,
    title: "Build one extension",
    how: "In a terminal at the Mozaic checkout, run target/debug/mozaic build extensions/git --into target/extensions/git: just git rebuilds, in seconds, and the running app reloads it. Without --into it builds beside the extension's mozaic.toml.",
  },
  {
    key: "extension-tools",
    id: "extension-tools",
    date: "2026-11-13",
    area: MOZAIC,
    title: "Extensions give Claude tools",
    how: "Ask @ which branch is this? Claude can use the git extension's tools now, and any extension can offer its own. Turn on Settings → Agent → Quiet reads to let Claude use tools that only read without asking; tools that change something still ask.",
  },
  {
    key: "mozaic-tools",
    id: "mozaic-tools",
    date: "2026-11-13",
    area: MOZAIC,
    title: "Claude can see Mozaic",
    how: "Run a command that fails, then ask @ why did that fail? Claude reads the command's output itself; it can also list your panels, open a file beside you, and check git. Claude asks before each tool until you pick Always allow. Settings → Agent → Mozaic tools turns them off.",
  },
  {
    key: "settings-batch-2",
    id: "settings-batch-2",
    date: "2026-11-12",
    area: MOZAIC,
    title: "Even more settings",
    how: "In Settings (⌘,): Agent → Announce after tells you when a long Claude turn finishes; Attention picks which signals notify; Terminal has Option as Meta and commands that never announce; Canvas sets new panel size.",
  },
  {
    key: "palette-repeat",
    id: "palette-repeat",
    date: "2026-11-12",
    area: MOZAIC,
    title: "Repeat and Prompts in the palette",
    how: "Press ⌘P with a terminal in front: Repeat runs one of its recent commands again, and Prompts asks Claude one of your recent questions again.",
  },
  {
    key: "whats-new",
    id: "whats-new",
    date: "2026-11-12",
    area: MOZAIC,
    title: "What's new",
    how: "Click the sparkle on the right rail for this list; Mark all seen clears the dots.",
  },
  {
    key: "settings-batch-1",
    id: "settings-batch-1",
    date: "2026-11-12",
    area: MOZAIC,
    title: "More settings",
    how: "Open Settings (⌘,) and look under Terminal for font size and cursor, File for line wrapping, and Agent for tool calls.",
  },
  {
    key: "settings-screen",
    id: "settings-screen",
    date: "2026-11-12",
    area: MOZAIC,
    title: "One Settings screen",
    how: "Press ⌘, for every extension's settings, with a tab per extension, a description under each, and search.",
  },
  {
    key: "palette",
    id: "palette",
    date: "2026-11-12",
    area: MOZAIC,
    title: "Command palette",
    how: "Press ⌘P to jump to a workspace or panel, start a scratch, show a sidebar app, or run an action.",
  },
  {
    key: "survival",
    id: "survival",
    date: "2026-11-12",
    area: MOZAIC,
    title: "Shells survive restarts",
    how: "Shells keep running when Mozaic or its daemon restarts; a command cut off by a reboot offers Re-run.",
  },
]

const decodeFeature = Schema.decodeUnknownSync(Offered)

const area = (pkg: string) => pkg.replace(/^mozaic:/, "")

export const offeredFeatures = (
  offered: readonly OfferedContribution[],
  sections: readonly OfferedSection[],
): readonly Feature[] =>
  offered.flatMap(({ pkg, table }) => {
    try {
      const feature = decodeFeature(JSON.parse(table))
      const own = sections.some((section) => section.pkg === pkg && section.section === feature.app)
      return [
        {
          ...feature,
          key: `${pkg}/${feature.id}`,
          area: area(pkg),
          app: own ? `${pkg}/${feature.app}` : feature.app,
        },
      ]
    } catch {
      return []
    }
  })

export const welcomeApp = (features: readonly Feature[]) =>
  features.find((feature) => feature.welcome === true && feature.app)?.app ?? null

export const isSeen = (feature: Feature, seen: ReadonlySet<string>, since = "") =>
  feature.date <= since || seen.has(feature.key) || seen.has(feature.id)

export const unseen = (features: readonly Feature[], seen: ReadonlySet<string>, since = "") =>
  features.filter((feature) => !isSeen(feature, seen, since))

export const unnoticed = (
  features: readonly Feature[],
  seen: ReadonlySet<string>,
  since: string,
  noticed: ReadonlySet<string>,
) => unseen(features, seen, since).filter(({ key }) => !noticed.has(key))

export const byDate = (features: readonly Feature[]) => {
  const days: { date: string; features: Feature[] }[] = []
  for (const feature of features) {
    const day = days.find(({ date }) => date === feature.date)
    if (day) day.features.push(feature)
    else days.push({ date: feature.date, features: [feature] })
  }
  return days.sort((one, other) => other.date.localeCompare(one.date))
}
