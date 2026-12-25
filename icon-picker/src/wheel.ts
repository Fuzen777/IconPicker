import { useEffect, useEffectEvent, type RefObject } from "react"

/** What a notch of a mouse's wheel counts for, however far Windows makes it scroll. */
const NOTCH = 120

/** Turns wheel movements into whole notches, up being positive. A touchpad's small ones add up. */
export function createNotchCounter() {
  let turned = 0
  return (distance: number): number => {
    // Turning back starts over rather than undoing what was left.
    turned = Math.sign(distance) === Math.sign(turned) ? turned + distance : distance
    const notches = Math.trunc(turned / NOTCH)
    turned -= notches * NOTCH
    return notches === 0 ? 0 : notches
  }
}

/** Gives the wheel over an element to `onTurn`, rather than to what scrolls around it. */
export function useWheel(element: RefObject<HTMLElement | null>, onTurn: (notches: number, event: WheelEvent) => void) {
  const turn = useEffectEvent(onTurn)
  useEffect(() => {
    const target = element.current!
    const countNotches = createNotchCounter()
    const onWheel = (event: WheelEvent) => {
      if (event.ctrlKey) return
      event.preventDefault()
      // The old name for it still counts in notches, where deltaY counts in pixels.
      const { wheelDeltaY } = event as WheelEvent & { wheelDeltaY: number }
      const notches = countNotches(wheelDeltaY)
      if (notches !== 0) turn(notches, event)
    }
    // React's own handler couldn't keep the page from scrolling.
    target.addEventListener("wheel", onWheel, { passive: false })
    return () => target.removeEventListener("wheel", onWheel)
  }, [element])
}
