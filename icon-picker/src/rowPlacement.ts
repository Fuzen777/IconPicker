import type { RowView } from "./bindings/RowView"

export const ROW_HEIGHT = 56
/** A library's name over its rows. */
export const HEADING_HEIGHT = 44
/** Rows drawn above and below the view, so a scroll finds them ready. */
const EXTRA_HEIGHT = 6 * ROW_HEIGHT

export type ListItem = { top: number } & ({ heading: number } | { row: number })

export type ListLayout = {
  /** The rows by their place in the list, and each library's heading by its own. */
  items: readonly ListItem[]
  /** Each row's place among the items. */
  places: readonly number[]
  height: number
}

/** Places the rows, under a heading for each library that has some when there are several. */
export function layOut(rows: readonly Pick<RowView, "library">[], hasHeadings: boolean): ListLayout {
  const items: ListItem[] = []
  const places: number[] = []
  let height = 0
  rows.forEach(({ library }, row) => {
    if (hasHeadings && library !== rows[row - 1]?.library) {
      items.push({ top: height, heading: library })
      height += HEADING_HEIGHT
    }
    places.push(items.length)
    items.push({ top: height, row })
    height += ROW_HEIGHT
  })
  return { items, places, height }
}

/** The first item that ends below a height. */
function firstBelow(items: readonly ListItem[], height: number): number {
  let [start, end] = [0, items.length]
  while (start < end) {
    const middle = (start + end) >> 1
    if ((items[middle + 1]?.top ?? Infinity) > height) end = middle
    else start = middle + 1
  }
  return start
}

/** The items to draw: those in view and a few around, and the row that takes the keyboard, wherever it is. */
export function drawnItems({ items, places }: ListLayout, top: number, viewHeight: number, keyboardRow: number) {
  const start = firstBelow(items, top - EXTRA_HEIGHT)
  const drawn: ListItem[] = []
  for (let index = start; index < items.length && items[index].top < top + viewHeight + EXTRA_HEIGHT; index++) {
    drawn.push(items[index])
  }
  const place = places[keyboardRow]
  if (place !== undefined && !drawn.includes(items[place])) drawn.push(items[place])
  return drawn
}

/** The row a key leads to from another, or null when the key doesn't move. */
export function rowAfterKey(row: number, key: string, viewHeight: number, count: number): number | null {
  const page = Math.max(1, Math.floor(viewHeight / ROW_HEIGHT) - 1)
  const steps: Record<string, number> = { ArrowUp: -1, ArrowDown: 1, PageUp: -page, PageDown: page }
  if (key === "Home") return 0
  if (key === "End") return count - 1
  const step = steps[key]
  return step === undefined ? null : Math.max(0, Math.min(count - 1, row + step))
}
