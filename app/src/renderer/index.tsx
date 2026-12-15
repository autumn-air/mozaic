import { createRoot } from "react-dom/client"
import { App } from "./App.tsx"
import { keepFocusAcrossReload } from "./focus.ts"
import { HiddenPanel, hiddenPanel } from "./HiddenPanel.tsx"
import { installKeyNav } from "./keyNav.ts"
import { warmUp } from "./textmate.ts"

const root = document.getElementById("root")
if (!root) throw new Error("index.html has no #root")
installKeyNav()
const hidden = hiddenPanel()
if (hidden) {
  createRoot(root).render(<HiddenPanel {...hidden} />)
} else {
  keepFocusAcrossReload()
  createRoot(root).render(<App />)
  warmUp()
}
