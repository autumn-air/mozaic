import { expect, type Page } from "@playwright/test"
import { shotsTo } from "./layerOrder.ts"
import { openPalette } from "./mozaic.ts"

const openSettings = async (page: Page) => {
  const typing = await openPalette(page)
  await typing.fill("settings")
  await page
    .getByRole("option", { name: /^Settings…/ })
    .first()
    .click()
  const dialog = page.getByRole("dialog", { name: "Settings" })
  await expect(dialog).toBeVisible()
  return dialog
}

export const settingForms = async (page: Page, shots?: string) => {
  const shot = shotsTo(page, shots)
  await expect(page.locator(".canvas")).toBeVisible()
  const dialog = await openSettings(page)
  const search = dialog.getByRole("textbox", { name: "Search settings" })

  await search.fill("effort")
  const effort = dialog.getByRole("button", { name: /^Effort: High/ })
  await expect(effort).toBeVisible()
  await effort.click()
  await expect(page.getByRole("menuitemradio", { name: "Max" })).toBeVisible()
  await shot("effort")
  await page.getByRole("menuitemradio", { name: "Extra high" }).click()
  await expect(dialog.getByRole("button", { name: /^Effort: Extra high/ })).toBeVisible()

  await search.fill("review runs on")
  const model = dialog.getByRole("combobox", { name: "Model" })
  await expect(model).toHaveValue("opus")
  await model.fill("son")
  const sonnet = page.getByRole("option", { name: /^sonnet/ })
  await expect(sonnet).toBeVisible()
  await expect(page.getByRole("option", { name: "Use “son” as typed" })).toBeVisible()
  await shot("model")
  await sonnet.click()
  await expect(model).toHaveValue("sonnet")
  await expect(page.getByRole("listbox", { name: "Model" })).toHaveCount(0)

  await search.fill("idle")
  const idle = dialog.getByRole("spinbutton", { name: "Idle minutes" })
  await expect(idle).toHaveValue("10")
  await expect(dialog.getByText("min", { exact: true })).toBeVisible()
  await dialog.getByRole("button", { name: "More Idle minutes" }).click()
  await expect(idle).toHaveValue("11")
  await expect(dialog.getByRole("button", { name: "Reset Idle minutes to its default" })).toBeVisible()
  await idle.fill("0")
  await idle.press("Enter")
  await expect(idle).toHaveValue("1")
  await expect(dialog.getByRole("button", { name: "Less Idle minutes" })).toBeDisabled()

  await search.fill("terminal text")
  const size = dialog.getByRole("spinbutton", { name: "Font size" })
  await expect(size).toHaveValue("13")
  await size.press("ArrowUp")
  await expect(size).toHaveValue("14")
  await shot("steppers")

  await search.fill("never announce")
  await dialog.getByRole("button", { name: "Add to Quiet commands" }).click()
  const adding = dialog.getByRole("textbox", { name: "Add to Quiet commands" })
  await expect(adding).toBeFocused()
  await adding.fill("btop")
  await adding.press("Enter")
  await expect(dialog.getByRole("button", { name: "Remove btop from Quiet commands" })).toBeVisible()
  await expect(adding).toHaveValue("")
  await shot("tokens")
  await dialog.getByRole("button", { name: "Remove btop from Quiet commands" }).click()
  await expect(dialog.getByRole("button", { name: "Remove btop from Quiet commands" })).toHaveCount(0)

  await search.fill("note scratches")
  const notes = dialog.getByRole("combobox", { name: "Notes" })
  await expect(dialog.getByRole("button", { name: "Choose Notes" })).toBeVisible()
  await notes.fill("/tmp/mozaic-notes.md")
  await notes.press("Enter")
  await expect(dialog.getByRole("button", { name: "Reset Notes to its default" })).toBeVisible()
  await notes.fill("")
  await notes.press("ArrowDown")
  await expect(page.getByRole("option", { name: "/tmp/mozaic-notes.md" })).toBeVisible()
  await shot("paths")
  await notes.press("Escape")

  await search.fill("each kind of file")
  await expect(dialog.getByRole("combobox", { name: "Name, row 1 of Servers" })).toHaveValue("typescript")
  await expect(dialog.getByRole("textbox", { name: "Value, row 1 of Servers" })).toHaveValue(
    /^typescript-language-server --stdio/,
  )
  await expect(dialog.getByRole("button", { name: "Add a row to Servers" })).toBeVisible()
  await shot("servers")

  await search.fill("terminal text")
  const font = dialog.getByRole("button", { name: /^Font: Default/ })
  await font.click()
  const fonts = page.getByRole("menu", { name: "Font" })
  await expect(fonts.getByRole("menuitem", { name: "Menlo", exact: true })).toBeVisible()
  await expect(fonts.getByText("Monospace", { exact: true })).toBeVisible()
  await shot("fonts")
  await fonts.getByRole("menuitem", { name: "Menlo", exact: true }).click()
  await expect(dialog.getByRole("button", { name: /^Font: Menlo/ })).toBeVisible()
}

export default (page: Page) => settingForms(page, process.env.SETTING_FORMS_SHOTS)
