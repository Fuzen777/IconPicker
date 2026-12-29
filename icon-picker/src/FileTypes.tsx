import { useCallback, useEffect, useState } from "react"
import type { FileAssociationsStatus } from "@fuzen/ui/core"
import { FileAssociationsPicker } from "@fuzen/ui/react"
import { loadFileTypes, openDefaultApps, saveFileTypes } from "./api"

/** The file types Windows opens with the app, as they are now: they can change in Windows too. */
export function FileTypes({ appName }: { appName: string }) {
  const [status, setStatus] = useState<FileAssociationsStatus | null>(null)
  const refresh = useCallback(async () => setStatus(await loadFileTypes()), [])
  useEffect(() => {
    const onFocus = () => void refresh()
    onFocus()
    window.addEventListener("focus", onFocus)
    return () => window.removeEventListener("focus", onFocus)
  }, [refresh])

  const save = async (ticked: string[]) => {
    try {
      setStatus(await saveFileTypes(ticked))
    } catch (error) {
      await refresh()
      throw error
    }
  }

  if (!status) return null
  return (
    <FileAssociationsPicker
      appName={appName}
      selectedIds={status.effectiveIds}
      status={status}
      onChangeSelected={(ticked) => void save(ticked)}
      onRefreshStatus={() => void refresh()}
      onOpenDefaultApps={() => void openDefaultApps()}
    />
  )
}
