import { useEffect, useState } from "react"
import { loadBackdrops } from "./api"
import { OWN_BACKDROPS } from "./backdrops"
import type { Backdrops } from "./bindings/Backdrops"

/** What to show an icon on in a box of its own. The theme's own card until it is known. */
export function useBackdrops(icon: number | null): Backdrops {
  const [found, setFound] = useState<{ icon: number; backdrops: Backdrops } | null>(null)
  useEffect(() => {
    if (icon === null) return
    let isCurrent = true
    void loadBackdrops(icon).then((backdrops) => isCurrent && setFound({ icon, backdrops }))
    return () => {
      isCurrent = false
    }
  }, [icon])
  return found !== null && found.icon === icon ? found.backdrops : OWN_BACKDROPS
}
