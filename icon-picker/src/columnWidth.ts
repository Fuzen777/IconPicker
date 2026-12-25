import { iconTile, savedIconTile } from "./tileGrid"

/** A column that a divider resizes by whole tiles, beside one that fills the rest of the view. */
export type ResizableColumn = {
  side: "left" | "right"
  /** A tile and the gap after it. */
  step: number
  /** What the column holds beside its tiles. */
  offset: number
  minimumTiles: number
  defaultTiles: number
  /** The room the other column keeps. */
  roomBeside: number
}

/** Single's column, by whole recent icons. The offset is its scrollbar and the room before the divider. */
export const singleColumn: ResizableColumn = {
  side: "left",
  step: 60,
  offset: 40,
  minimumTiles: 5,
  defaultTiles: 5,
  roomBeside: 300,
}

/** The card beside Batch's rows, by whole icons of its picker. The offset is its padding, border and scrollbar. */
export const pickerPanel: ResizableColumn = {
  side: "right",
  step: iconTile.width + iconTile.gap,
  offset: 32,
  minimumTiles: 1,
  defaultTiles: 3,
  roomBeside: 300,
}

/** The saved icons beside My Icons' builder. The offset is their scrollbar and the room for their rings. */
export const myIconsList: ResizableColumn = {
  side: "left",
  step: savedIconTile.width + savedIconTile.gap,
  offset: 12,
  minimumTiles: 1,
  defaultTiles: 3,
  roomBeside: 300,
}

export const DIVIDER_WIDTH = 16

const widthOf = ({ offset, step, minimumTiles }: ResizableColumn, tiles: number) =>
  offset + Math.max(minimumTiles, tiles) * step

const tilesIn = ({ offset, step }: ResizableColumn, width: number) => (width - offset) / step

export const defaultWidth = (column: ResizableColumn) => widthOf(column, column.defaultTiles)
export const narrowestWidth = (column: ResizableColumn) => widthOf(column, column.minimumTiles)

/** The nearest width that ends after a whole tile. */
export const nearestWidth = (column: ResizableColumn, width: number) =>
  widthOf(column, Math.round(tilesIn(column, width)))

/** The widest the column can be with the other one keeping its room, in a view this wide. */
export const widestIn = (column: ResizableColumn, viewWidth: number) =>
  widthOf(column, Math.floor(tilesIn(column, viewWidth - DIVIDER_WIDTH - column.roomBeside)))

/** The width after the divider moved this far to the right. */
export const widthAfterMove = (column: ResizableColumn, width: number, distance: number) =>
  nearestWidth(column, column.side === "left" ? width + distance : width - distance)

/** The width after an arrow key, which moves the divider its way, or null for any other key. */
export function widthAfterKey(column: ResizableColumn, width: number, key: string): number | null {
  if (key === "ArrowLeft") return widthAfterMove(column, width, -column.step)
  if (key === "ArrowRight") return widthAfterMove(column, width, column.step)
  return null
}
