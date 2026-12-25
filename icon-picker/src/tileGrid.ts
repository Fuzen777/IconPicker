export const TILE_WIDTH = 128
export const TILE_HEIGHT = 132
export const TILE_GAP = 8
/** Room around the tiles for their rings. */
const PADDING = 4
/** Rows drawn above and below the view, so a scroll finds them ready. */
const EXTRA_ROWS = 3

const COLUMN = TILE_WIDTH + TILE_GAP
const ROW = TILE_HEIGHT + TILE_GAP

export const columnsIn = (width: number) => Math.max(1, Math.floor((width - 2 * PADDING + TILE_GAP) / COLUMN))

export const rowAt = (scrollTop: number) => Math.max(0, Math.floor((scrollTop - PADDING) / ROW))

export const heightOf = (count: number, columns: number) =>
  Math.max(0, Math.ceil(count / columns) * ROW - TILE_GAP) + 2 * PADDING

export const placeOf = (index: number, columns: number) => ({
  left: PADDING + (index % columns) * COLUMN,
  top: PADDING + Math.floor(index / columns) * ROW,
})

type View = { count: number; columns: number; firstRow: number; height: number }

/** The tiles to draw: those in view and a few rows around, and the one that takes the keyboard, wherever it is. */
export function drawnTiles({ count, columns, firstRow, height }: View, keyboardTile: number): number[] {
  const start = Math.max(0, firstRow - EXTRA_ROWS) * columns
  const end = Math.min(count, (firstRow + Math.ceil(height / ROW) + 1 + EXTRA_ROWS) * columns)
  const tiles = Array.from({ length: Math.max(0, end - start) }, (_, offset) => start + offset)
  if (keyboardTile < count && (keyboardTile < start || keyboardTile >= end)) tiles.push(keyboardTile)
  return tiles
}

/** The tile a key leads to from another, or null when the key doesn't move. */
export function tileAfterKey(tile: number, key: string, columns: number, count: number): number | null {
  const steps: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -columns, ArrowDown: columns }
  if (key === "Home") return 0
  if (key === "End") return count - 1
  const step = steps[key]
  if (step === undefined) return null
  const next = tile + step
  return next < 0 || next >= count ? tile : next
}
