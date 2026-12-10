export const FILTER_PAST = 12

export const MENU_ITEMS = '[role="menuitem"], [role="menuitemradio"], [role="menuitemcheckbox"]'

export const matches = (filter: string, ...words: readonly (string | null | undefined)[]) => {
  const wanted = filter.trim().toLowerCase()
  return wanted === "" || words.some((said) => said?.toLowerCase().includes(wanted) === true)
}
