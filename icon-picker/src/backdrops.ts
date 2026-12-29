import type { Backdrop } from "./bindings/Backdrop"
import type { Backdrops } from "./bindings/Backdrops"

/** In the order the app numbers them. */
const kinds: readonly Backdrop[] = ["own", "opposite", "gray"]

export const OWN_BACKDROPS: Backdrops = { inLight: "own", inDark: "own" }

/** What to show an icon on, from the two bytes after its previews' pixels. */
export function readBackdrops(pixels: ArrayBuffer): Backdrops {
  const [inLight, inDark] = new Uint8Array(pixels, pixels.byteLength - 2)
  return { inLight: kinds[inLight] ?? "own", inDark: kinds[inDark] ?? "own" }
}

/** For an element of the class `icon-box`, which takes the color for the theme shown. */
export const backdropAttributes = ({ inLight, inDark }: Backdrops) => ({
  "data-in-light": inLight,
  "data-in-dark": inDark,
})
