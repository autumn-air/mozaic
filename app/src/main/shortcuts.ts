export type MenuCommand = { readonly command: string; readonly label: string; readonly keys: string }

export type Shortcuts = Readonly<Record<string, string>>

const ARROWS = [
  ["Left", "left"],
  ["Right", "right"],
  ["Up", "up"],
  ["Down", "down"],
] as const

const RESIZES = { left: "Narrower", right: "Wider", up: "Shorter", down: "Taller" } as const

export const APP: readonly MenuCommand[] = [{ command: "open-settings", label: "Settings…", keys: "CmdOrCtrl+," }]

export const NEW: readonly MenuCommand[] = [
  { command: "new-workspace", label: "New Workspace…", keys: "CmdOrCtrl+N" },
  { command: "new-from-template", label: "New Workspace from a Template…", keys: "" },
  { command: "new-terminal", label: "New Terminal", keys: "CmdOrCtrl+T" },
  { command: "new-panel", label: "New Panel…", keys: "Shift+CmdOrCtrl+N" },
]

export const OPENING: readonly MenuCommand[] = [{ command: "open-file", label: "Open File…", keys: "CmdOrCtrl+O" }]

export const SKETCHES: readonly MenuCommand[] = [{ command: "recent-sketches", label: "Recent Sketches…", keys: "" }]

export const CLOSING: readonly MenuCommand[] = [
  { command: "close", label: "Close", keys: "CmdOrCtrl+W" },
  { command: "reopen-closed", label: "Reopen Closed Panel", keys: "Shift+CmdOrCtrl+T" },
  { command: "close-workspace", label: "Close Workspace", keys: "" },
]

export const FINDING: readonly MenuCommand[] = [
  { command: "find-anything", label: "Find Anything…", keys: "CmdOrCtrl+P" },
  { command: "search-in-files", label: "Search in Files…", keys: "Shift+CmdOrCtrl+F" },
]

export const STEPS: readonly MenuCommand[] = [
  { command: "next-tab", label: "Next Tab", keys: "Shift+CmdOrCtrl+]" },
  { command: "previous-tab", label: "Previous Tab", keys: "Shift+CmdOrCtrl+[" },
  { command: "next-panel", label: "Next Panel", keys: "Ctrl+Tab" },
  { command: "previous-panel", label: "Previous Panel", keys: "Ctrl+Shift+Tab" },
]

export const WORKSPACES: readonly MenuCommand[] = Array.from({ length: 9 }, (_, at) => ({
  command: `workspace-${at + 1}`,
  label: `Workspace ${at + 1}`,
  keys: `CmdOrCtrl+${at + 1}`,
}))

export const PANES: readonly MenuCommand[] = [
  { command: "toggle-left-sidebar", label: "Hide or Show Left Sidebar", keys: "CmdOrCtrl+B" },
  { command: "toggle-right-sidebar", label: "Hide or Show Right Sidebar", keys: "Alt+CmdOrCtrl+B" },
]

export const RAILS: readonly MenuCommand[] = Array.from({ length: 9 }, (_, at) => ({
  command: `show-rail-${at + 1}`,
  label: `Rail Button ${at + 1}`,
  keys: `Alt+CmdOrCtrl+${at + 1}`,
}))

export const MOVES: readonly MenuCommand[] = ARROWS.map(([key, way]) => ({
  command: `move-${way}`,
  label: `Move Panel ${key}`,
  keys: `Alt+CmdOrCtrl+${key}`,
}))

export const RESIZING: readonly MenuCommand[] = ARROWS.map(([key, way]) => ({
  command: `resize-${way}`,
  label: `Make Panel ${RESIZES[way]}`,
  keys: `Shift+Alt+CmdOrCtrl+${key}`,
}))

export const SNAPS: readonly MenuCommand[] = ARROWS.map(([key, way]) => ({
  command: `snap-${way}`,
  label: `Snap Panel ${key}`,
  keys: `Ctrl+CmdOrCtrl+${key}`,
}))

export const VIEW: readonly MenuCommand[] = [
  { command: "zoom-reset", label: "Actual Size", keys: "CmdOrCtrl+0" },
  { command: "zoom-in", label: "Zoom In", keys: "CmdOrCtrl+Plus" },
  { command: "zoom-out", label: "Zoom Out", keys: "CmdOrCtrl+-" },
]

export const ASKING: readonly MenuCommand[] = [
  { command: "ask-agent", label: "Ask Your Agent…", keys: "" },
  { command: "new-agent-terminal", label: "New Terminal with Your Agent", keys: "" },
]

export const THIS_TERMINAL: readonly MenuCommand[] = [
  { command: "send-to-agent", label: "Send to Agent…", keys: "" },
  { command: "ask-again", label: "Ask Claude Again", keys: "" },
  { command: "stop", label: "Stop", keys: "CmdOrCtrl+." },
]

export const TOGETHER: readonly MenuCommand[] = [
  { command: "start-thread", label: "Start a Thread…", keys: "Alt+CmdOrCtrl+M" },
  { command: "change-it", label: "Change It with Your Agent…", keys: "" },
]

export const SETUP: readonly MenuCommand[] = [{ command: "agent-settings", label: "Agent Settings…", keys: "" }]

export const AGENT: readonly MenuCommand[] = [...ASKING, ...THIS_TERMINAL, ...TOGETHER, ...SETUP]

export const GETTING_STARTED: readonly MenuCommand[] = [
  { command: "show-welcome", label: "Welcome", keys: "" },
  { command: "show-whats-new", label: "What's New", keys: "" },
  { command: "show-shortcuts", label: "Keyboard Shortcuts", keys: "" },
]

export const ASKING_ABOUT: readonly MenuCommand[] = [
  { command: "ask-about-mozaic", label: "Ask Your Agent About Mozaic…", keys: "" },
]

export type Guide = { readonly label: string; readonly url: string }

export const GUIDES: readonly Guide[] = [
  { label: "Mozaic Guide", url: "https://github.com/autumn-air/mozaic#readme" },
  { label: "Extension Guide", url: "https://github.com/autumn-air/mozaic/blob/main/docs/extensions/README.md" },
]

export const REPORT_ISSUE: Guide = {
  label: "Report an Issue…",
  url: "https://github.com/autumn-air/mozaic/issues/new",
}

export const MENU_COMMANDS: readonly { readonly menu: string; readonly commands: readonly MenuCommand[] }[] = [
  { menu: "Mozaic", commands: APP },
  { menu: "File", commands: [...NEW, ...OPENING, ...SKETCHES, ...CLOSING] },
  { menu: "View", commands: [...PANES, ...RAILS, ...VIEW] },
  { menu: "Go", commands: [...FINDING, ...STEPS, ...WORKSPACES] },
  { menu: "Agent", commands: AGENT },
  { menu: "Window", commands: [...MOVES, ...RESIZING, ...SNAPS] },
  { menu: "Help", commands: [...GETTING_STARTED, ...ASKING_ABOUT] },
]

export const keysFor = ({ command, keys }: MenuCommand, chosen: Shortcuts) => chosen[command] ?? keys

export const isShortcuts = (value: unknown): value is Shortcuts =>
  typeof value === "object" &&
  value !== null &&
  !Array.isArray(value) &&
  Object.values(value).every((keys) => typeof keys === "string")
