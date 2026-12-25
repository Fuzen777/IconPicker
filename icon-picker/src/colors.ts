/** Windows' accent colors, then gray, black and white. */
export const presetColors = [
  "#0078D4",
  "#0099BC",
  "#00B294",
  "#107C10",
  "#FFB900",
  "#F7630C",
  "#E81123",
  "#E3008C",
  "#8764B8",
  "#767676",
  "#000000",
  "#FFFFFF",
]

/** A color typed as #RRGGBB or #RGB, with or without the #. Null for anything else. */
export function parseColor(text: string): string | null {
  const digits = text.trim().replace(/^#/, "").toUpperCase()
  if (/^[0-9A-F]{6}$/.test(digits)) return `#${digits}`
  if (/^[0-9A-F]{3}$/.test(digits)) return `#${[...digits].map((digit) => digit + digit).join("")}`
  return null
}
