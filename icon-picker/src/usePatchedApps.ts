import { useCallback, useEffect, useRef, useState } from "react"
import { changePatchedApp, forgetPatchedApp, loadPatchedApps, onPatchedAppsChanged } from "./api"
import type { PatchedAppChange } from "./bindings/PatchedAppChange"
import type { PatchedAppView } from "./bindings/PatchedAppView"
import { describeExeReport, describeForgetFailure, type ReportText } from "./report"
import { strings } from "./strings"
import type { Dialogs } from "./useDialogs"

const text = strings.patchedApps

/** The change being made, one at a time. */
export type PatchedAppWork = { id: string; change: PatchedAppChange | "forget" }

export type PatchedApps = ReturnType<typeof usePatchedApps>

/** The exes whose icon was changed, and what became of the last change. It outlives the page, so a change that ends during a visit elsewhere is still told. */
export function usePatchedApps({ ask }: Pick<Dialogs, "ask">) {
  /** Null until they are read. */
  const [apps, setApps] = useState<PatchedAppView[] | null>(null)
  const [work, setWork] = useState<PatchedAppWork | null>(null)
  const [report, setReport] = useState<ReportText | null>(null)

  const dismissReport = useCallback(() => setReport(null), [])

  // Counts readings, since an older one can end last.
  const reading = useRef(0)
  const load = useCallback(async () => {
    reading.current += 1
    const current = reading.current
    const apps = await loadPatchedApps()
    if (reading.current === current) setApps(apps)
  }, [])
  useEffect(() => onPatchedAppsChanged(() => void load()), [load])

  const run = async (work: PatchedAppWork, action: () => Promise<void>) => {
    setWork(work)
    setReport(null)
    try {
      await action()
      await load()
    } finally {
      setWork(null)
    }
  }

  const change = ({ id }: PatchedAppView, change: PatchedAppChange) =>
    run({ id, change }, async () => {
      const report = await changePatchedApp(id, change)
      setReport(report && describeExeReport(report))
    })

  const forget = async ({ id, name }: PatchedAppView) => {
    const { title, body, confirm } = text.forgetDialog
    if (!(await ask({ title: title(name), body, confirm, isDestructive: true }))) return
    await run({ id, change: "forget" }, async () => {
      try {
        await forgetPatchedApp(id)
      } catch (error) {
        setReport(describeForgetFailure(name, String(error)))
      }
    })
  }

  return { apps, work, report, load, change, forget, dismissReport }
}
