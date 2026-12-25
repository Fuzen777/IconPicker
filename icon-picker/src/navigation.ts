export type Page = "home" | "myIcons" | "patchedApps" | "folder" | "settings"

/** The page shown, and those Back returns to, the last one first to come. */
export type Navigation = { page: Page; previous: readonly Page[] }

export const startAt = (page: Page): Navigation => ({ page, previous: [] })

export function goTo({ page, previous }: Navigation, next: Page): Navigation {
  return next === page ? { page, previous } : { page: next, previous: [...previous, page] }
}

export function goBack({ page, previous }: Navigation): Navigation {
  return previous.length === 0 ? { page, previous } : { page: previous.at(-1)!, previous: previous.slice(0, -1) }
}

/** Shows a folder just opened. It replaces the folder opened before, which Back can no longer return to. */
export function goToNewFolder({ page, previous }: Navigation): Navigation {
  const kept = [...previous, page].filter((visited) => visited !== "folder")
  // Without the folder between them, two visits of the same page would make a Back that does nothing.
  return { page: "folder", previous: kept.filter((visited, index) => visited !== kept[index - 1]) }
}
