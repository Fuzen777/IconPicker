/** A recent icon's tile and the gap after it: the column beside the picker grows by whole tiles. */
const STEP = 60
/** What the column holds beside the tiles: its scrollbar and the room before the divider. */
const OFFSET = 40
export const DEFAULT_COLUMN_WIDTH = OFFSET + 5 * STEP
const PICKER_MINIMUM = 300
export const DIVIDER_WIDTH = 16

const snapped = (width: number, round: (tiles: number) => number) =>
  Math.max(DEFAULT_COLUMN_WIDTH, OFFSET + round((width - OFFSET) / STEP) * STEP)

/** The nearest width that ends after a whole tile. */
export const nearestWidth = (width: number) => snapped(width, Math.round)

/** The widest column that leaves the picker its room, in a view this wide. */
export const widestIn = (viewWidth: number) => snapped(viewWidth - DIVIDER_WIDTH - PICKER_MINIMUM, Math.floor)

/** The width after an arrow key, or null for any other key. */
export function widthAfterKey(width: number, key: string): number | null {
  if (key === "ArrowLeft") return nearestWidth(width - STEP)
  if (key === "ArrowRight") return nearestWidth(width + STEP)
  return null
}
