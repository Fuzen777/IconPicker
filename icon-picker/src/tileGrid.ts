/** A tile's size and the gap after it. */
export type TileSize = { width: number; height: number; gap: number }

/** An icon a folder can take: its picture, its name and its size. */
export const iconTile: TileSize = { width: 128, height: 132, gap: 8 }
/** One of My Icons: its picture and its name. */
export const savedIconTile: TileSize = { width: 108, height: 108, gap: 8 }
/** A built-in icon: its picture alone, since there are thousands. */
export const builtInIconTile: TileSize = { width: 56, height: 56, gap: 4 }

/** Room around the tiles for their rings. */
const PADDING = 4
/** Rows drawn above and below the view, so a scroll finds them ready. */
const EXTRA_ROWS = 3

const columnStep = ({ width, gap }: TileSize) => width + gap
const rowStep = ({ height, gap }: TileSize) => height + gap

export const columnsIn = (tile: TileSize, width: number) =>
  Math.max(1, Math.floor((width - 2 * PADDING + tile.gap) / columnStep(tile)))

export const rowAt = (tile: TileSize, scrollTop: number) =>
  Math.max(0, Math.floor((scrollTop - PADDING) / rowStep(tile)))

export const heightOf = (tile: TileSize, count: number, columns: number) =>
  Math.max(0, Math.ceil(count / columns) * rowStep(tile) - tile.gap) + 2 * PADDING

export const placeOf = (tile: TileSize, index: number, columns: number) => ({
  left: PADDING + (index % columns) * columnStep(tile),
  top: PADDING + Math.floor(index / columns) * rowStep(tile),
})

type View = { count: number; columns: number; firstRow: number; height: number }

/** The tiles to draw: those in view and a few rows around, and the one that takes the keyboard, wherever it is. */
export function drawnTiles(
  tile: TileSize,
  { count, columns, firstRow, height }: View,
  keyboardTile: number,
): number[] {
  const start = Math.max(0, firstRow - EXTRA_ROWS) * columns
  const end = Math.min(count, (firstRow + Math.ceil(height / rowStep(tile)) + 1 + EXTRA_ROWS) * columns)
  const tiles = Array.from({ length: Math.max(0, end - start) }, (_, offset) => start + offset)
  if (keyboardTile >= 0 && keyboardTile < count && (keyboardTile < start || keyboardTile >= end)) {
    tiles.push(keyboardTile)
  }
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
