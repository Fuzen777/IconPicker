import { useEffect } from "react"
import { AppWindow, FolderOpen, Trash2 } from "lucide-react"
import { openPatchedAppFolder } from "./api"
import type { PatchedAppView } from "./bindings/PatchedAppView"
import { Button, IconButton } from "./Button"
import type { DialogContent } from "./Dialog"
import { EmptyState } from "./EmptyState"
import { IconPicture } from "./IconPicture"
import { describePatchedApp } from "./patchedAppText"
import { describeExeReport } from "./report"
import { ReportMessage } from "./ReportMessage"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { TruncatedText } from "./TruncatedText"
import type { PatchedApps } from "./usePatchedApps"

const text = strings.patchedApps

type PatchedAppsPageProps = {
  patchedApps: PatchedApps
  ask: (content: DialogContent) => Promise<boolean>
}

/** Every exe whose own icon the app replaced, with what restoring it gives back. */
export function PatchedAppsPage({ patchedApps, ask }: PatchedAppsPageProps) {
  const { apps, report, load, dismissReport } = patchedApps

  // An exe can be updated or deleted at any time, so each visit looks again.
  useEffect(() => void load(), [load])
  // Once seen, what became of a change is old news on the next visit.
  useEffect(() => dismissReport, [dismissReport])

  return (
    <div className="flex h-full flex-col gap-3 px-6 pt-4">
      <h1 className="flex min-h-8 items-center text-lg font-semibold">{text.title}</h1>
      {report && <ReportMessage report={describeExeReport(report)} ask={ask} onDismiss={dismissReport} />}
      {apps?.length === 0 ? (
        <EmptyState icon={AppWindow} title={text.noneTitle} text={text.none} />
      ) : (
        <ul className="-mx-1 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto px-1 pb-6">
          {apps?.map((app) => (
            <PatchedAppCard key={app.id} app={app} patchedApps={patchedApps} />
          ))}
        </ul>
      )}
    </div>
  )
}

function PatchedAppCard({ app, patchedApps }: { app: PatchedAppView; patchedApps: PatchedApps }) {
  const { work, change, forget } = patchedApps
  const isBusy = work !== null
  const isDoing = (name: NonNullable<typeof work>["change"]) => work?.id === app.id && work.change === name
  return (
    <li className="flex shrink-0 flex-col gap-3 rounded-xl border border-line bg-card px-4 py-3">
      <div className="flex items-center gap-4">
        <IconPicture key={app.picture} id={app.picture} size={48} />
        <div className="flex min-w-0 flex-1 flex-col">
          <h2 className="flex min-w-0 font-medium">
            <TruncatedText text={app.name} />
          </h2>
          <TruncatedText text={app.path} className="text-xs text-fg-secondary select-text" />
          <span className="text-xs text-fg-secondary">{describePatchedApp(app)}</span>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {app.state === "changed" && (
            <Button
              variant="secondary"
              disabled={isBusy}
              isLoading={isDoing("reapply")}
              onClick={() => void change(app, "reapply")}
            >
              {text.reapply}
            </Button>
          )}
          <Button
            variant="secondary"
            disabled={isBusy || app.state !== "patched"}
            isLoading={isDoing("restore")}
            onClick={() => void change(app, "restore")}
          >
            {text.restore}
          </Button>
          <div className="flex items-center">
            <IconButton
              icon={FolderOpen}
              label={text.openFolder}
              disabled={app.state === "missing"}
              onClick={() => void openPatchedAppFolder(app.id)}
            />
            <IconButton icon={Trash2} label={text.forget} disabled={isBusy} onClick={() => void forget(app)} />
          </div>
        </div>
      </div>
      {app.state !== "patched" && (
        <StatusMessage tone={app.state === "changed" ? "warning" : "error"} lines={[text.states[app.state]]} />
      )}
    </li>
  )
}
