/** The theme's text color, as six hexadecimal digits: the app draws the built-in icons in it. */
export function textColor(): string {
  const digits = getComputedStyle(document.body).color.match(/\d+/g) ?? ["0", "0", "0"]
  return digits.slice(0, 3).map((value) => Number(value).toString(16).padStart(2, "0")).join("")
}

/** Follows the theme picked in the app, and Windows' own. */
export function watchTheme(changed: () => void): () => void {
  const windowsTheme = window.matchMedia("(prefers-color-scheme: dark)")
  const observer = new MutationObserver(changed)
  observer.observe(document.documentElement, { attributeFilter: ["data-theme"] })
  windowsTheme.addEventListener("change", changed)
  return () => {
    observer.disconnect()
    windowsTheme.removeEventListener("change", changed)
  }
}
