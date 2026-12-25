import { useEffect, useLayoutEffect, useRef, useState } from "react"
import type { LucideIcon } from "lucide-react"

const EDGE = 8

export type MenuItem = { icon: LucideIcon; label: string; onPick: () => void }
export type OpenMenu = { x: number; y: number; items: MenuItem[] }

/** A menu at the pointer, kept inside the window. It closes on Escape, on a pick, and on anything done elsewhere. */
export function ContextMenu({ menu, onClose }: { menu: OpenMenu; onClose: () => void }) {
  const element = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState({ left: menu.x, top: menu.y })

  useLayoutEffect(() => {
    const { offsetWidth, offsetHeight } = element.current!
    setPlace({
      left: Math.max(EDGE, Math.min(menu.x, window.innerWidth - offsetWidth - EDGE)),
      top: Math.max(EDGE, Math.min(menu.y, window.innerHeight - offsetHeight - EDGE)),
    })
  }, [menu])

  useEffect(() => {
    const focusedBefore = document.activeElement
    element.current!.querySelector("button")!.focus()
    const onPointerDown = (event: PointerEvent) => {
      if (!element.current!.contains(event.target as Node)) onClose()
    }
    window.addEventListener("pointerdown", onPointerDown, true)
    window.addEventListener("wheel", onClose)
    window.addEventListener("resize", onClose)
    window.addEventListener("blur", onClose)
    return () => {
      window.removeEventListener("pointerdown", onPointerDown, true)
      window.removeEventListener("wheel", onClose)
      window.removeEventListener("resize", onClose)
      window.removeEventListener("blur", onClose)
      if (focusedBefore instanceof HTMLElement) focusedBefore.focus()
    }
  }, [menu, onClose])

  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault()
      onClose()
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      const items = [...element.current!.querySelectorAll("button")]
      const step = event.key === "ArrowDown" ? 1 : -1
      const next = items.indexOf(document.activeElement as HTMLButtonElement) + step
      items.at(next % items.length)!.focus()
    }
  }

  return (
    <div
      ref={element}
      role="menu"
      onKeyDown={onKeyDown}
      className="fixed z-30 flex min-w-48 flex-col rounded-md border border-line-strong bg-page p-1 shadow-float"
      style={place}
    >
      {menu.items.map(({ icon: Icon, label, onPick }) => (
        <button
          key={label}
          type="button"
          role="menuitem"
          onClick={() => {
            onClose()
            onPick()
          }}
          className="flex h-8 items-center gap-2.5 rounded px-2.5 text-left outline-none hover:bg-control focus-visible:bg-control"
        >
          <Icon size={16} aria-hidden className="text-fg-secondary" />
          {label}
        </button>
      ))}
    </div>
  )
}
