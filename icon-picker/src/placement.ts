/** The room kept between a floating panel and the window's edges. */
const EDGE = 8

/**
 * Where a floating panel goes so it stays inside the window: its corner at `wanted`, or moved in. Without room under it, one that
 * belongs to an element goes above that, ending at `bottomAbove`.
 */
export function placeInWindow(
  { offsetWidth, offsetHeight }: { offsetWidth: number; offsetHeight: number },
  wanted: { x: number; y: number },
  bottomAbove?: number,
) {
  const within = (start: number, size: number, room: number) => Math.max(EDGE, Math.min(start, room - size - EDGE))
  const isTooLow = wanted.y + offsetHeight + EDGE > window.innerHeight
  const fitsAbove = bottomAbove !== undefined && bottomAbove - offsetHeight >= EDGE
  return {
    left: within(wanted.x, offsetWidth, window.innerWidth),
    top: isTooLow && fitsAbove ? bottomAbove - offsetHeight : within(wanted.y, offsetHeight, window.innerHeight),
  }
}

/** Where a menu opens: at the pointer, or on the element itself for the menu key, which has none. */
export function menuPlace(event: React.MouseEvent) {
  if (event.button === 2) return { x: event.clientX, y: event.clientY }
  const box = event.currentTarget.getBoundingClientRect()
  return { x: box.left + box.width / 2, y: box.top + box.height / 2 }
}
