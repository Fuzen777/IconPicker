import { useState } from "react"
import { restartExplorer } from "./api"
import type { DialogContent } from "./Dialog"
import { strings } from "./strings"

/** Restarts Explorer once the user agrees: its windows close. */
export function useRestartExplorer(ask: (content: DialogContent) => Promise<boolean>) {
  const [isRestarting, setIsRestarting] = useState(false)

  const restart = async () => {
    if (!(await ask({ ...strings.restartExplorerDialog, confirm: strings.settings.restart }))) return
    setIsRestarting(true)
    try {
      await restartExplorer()
    } finally {
      setIsRestarting(false)
    }
  }

  return { isRestarting, restart }
}
