import { useCallback, useEffect, useState } from "react"
import { loadLibraries } from "./api"
import type { LibraryView } from "./bindings/LibraryView"

/** The libraries, null until they are read, and a way to read them again. */
export function useLibraries() {
  const [libraries, setLibraries] = useState<LibraryView[] | null>(null)
  const reload = useCallback(async () => setLibraries(await loadLibraries()), [])
  useEffect(() => {
    let isShown = true
    void loadLibraries().then((loaded) => isShown && setLibraries(loaded))
    return () => {
      isShown = false
    }
  }, [])
  return { libraries, reload }
}
