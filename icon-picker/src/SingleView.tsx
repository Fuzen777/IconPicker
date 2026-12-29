import { useCallback, useRef, useState } from "react"
import { X } from "lucide-react"
import {
  applyIcons,
  dismissReport,
  loadPatchChoices,
  patchExe,
  pickRecentIcon,
  removeIcon,
  removeRecentIcon,
  retryAsAdmin,
} from "./api"
import type { FolderView } from "./bindings/FolderView"
import type { IconView } from "./bindings/IconView"
import type { SingleView as Single } from "./bindings/SingleView"
import { backdropAttributes } from "./backdrops"
import { Button } from "./Button"
import { singleColumn } from "./columnWidth"
import { ContextMenu, type OpenMenu } from "./ContextMenu"
import type { DialogContent } from "./Dialog"
import { Divider } from "./Divider"
import { IconPickerPanel, type BuildStart } from "./IconPickerPanel"
import { IconPicture } from "./IconPicture"
import { describeNewIcon, describeState, tooltipOf } from "./iconText"
import { PatchExeDialog, type PatchAnswer } from "./PatchExeDialog"
import { menuPlace } from "./placement"
import { describeReport } from "./report"
import { ReportMessage } from "./ReportMessage"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { useBackdrops } from "./useBackdrops"
import { useColumnWidth } from "./useColumnWidth"
import type { ShowDialog } from "./useDialogs"

const text = strings.single

type SingleViewProps = {
  folder: FolderView
  single: Single
  columnWidth: number
  onColumnWidthChange: (width: number) => void
  ask: (content: DialogContent) => Promise<boolean>
  show: ShowDialog
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
  onBuild: (picker: number, start: BuildStart) => Promise<void>
}

/** One folder's icon: the current and new ones, and the icons it can take. */
export function SingleView(props: SingleViewProps) {
  const { folder, single, columnWidth, onColumnWidthChange, ask, show, onChange, onBuild } = props
  const { icon, newIcon, picker, recentIcons } = single
  const { isBusy } = folder
  const [action, setAction] = useState<"apply" | "remove" | "retry" | "patch">("apply")
  // Not shown on the button: disabling it would lose the focus the dialog gives back.
  const isPreparingPatch = useRef(false)
  const { view, divider } = useColumnWidth(singleColumn, columnWidth, onColumnWidthChange)

  const run = (name: typeof action, change: Promise<FolderView | null>) => {
    setAction(name)
    void onChange(change)
  }

  const patch = async (icon: number) => {
    if (isPreparingPatch.current) return
    isPreparingPatch.current = true
    const choices = await loadPatchChoices(picker.id, icon).finally(() => (isPreparingPatch.current = false))
    if (!choices?.exes.length) return
    const answer = await show<PatchAnswer | null>((close) => <PatchExeDialog choices={choices} onClose={close} />)
    if (answer) run("patch", patchExe(picker.id, icon, answer.exe, answer.keepsFullCopy))
  }

  const report = folder.report && describeReport(folder.report)
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      {report && (
        <ReportMessage report={report} ask={ask} onDismiss={() => void onChange(dismissReport())}>
          {report.canRetryAsAdmin && (
            <Button variant="secondary" disabled={isBusy} onClick={() => run("retry", retryAsAdmin())}>
              {strings.report.retryAsAdmin}
            </Button>
          )}
        </ReportMessage>
      )}
      <div ref={view} className="flex min-h-0 flex-1">
        <div
          className="flex shrink-0 flex-col gap-3 overflow-y-auto pr-2 pb-0.5 pl-0.5"
          style={{ width: divider.width }}
        >
          <div className="grid grid-cols-2 gap-x-4">
            <Preview
              title={text.currentIcon}
              icon={icon?.id ?? null}
              description={icon ? describeState(icon.state, folder.folders[0]) : ""}
            />
            <Preview title={text.newIcon} icon={newIcon?.id ?? null} description={describeNewIcon(newIcon)} />
          </div>
          {newIcon?.breaksAtUpdate && <StatusMessage tone="warning" title={text.breaksTitle} lines={[text.breaks]} />}
          <div className="flex flex-wrap gap-2">
            <Button
              variant="primary"
              disabled={newIcon === null || isBusy}
              isLoading={isBusy && action === "apply"}
              onClick={() => run("apply", applyIcons())}
            >
              {text.apply}
            </Button>
            <Button
              variant="secondary"
              disabled={icon === null || icon.state.kind === "none" || isBusy}
              isLoading={isBusy && action === "remove"}
              onClick={() => run("remove", removeIcon())}
            >
              {text.removeIcon}
            </Button>
            {single.hasPatchableExe && (
              <Button
                variant="secondary"
                disabled={newIcon === null || isBusy}
                isLoading={isBusy && action === "patch"}
                onClick={() => void patch(newIcon!.id)}
              >
                {text.patchExe}
              </Button>
            )}
          </div>
          {recentIcons.length > 0 && (
            <RecentIcons
              icons={recentIcons}
              onPick={(recent) => void onChange(pickRecentIcon(picker.id, recent))}
              onRemove={(recent) => void onChange(removeRecentIcon(recent))}
            />
          )}
        </div>
        <Divider label={text.resize} {...divider} />
        <IconPickerPanel picker={picker} onChange={onChange} onBuild={onBuild} />
      </div>
    </div>
  )
}

function Preview({ title, icon, description }: { title: string; icon: number | null; description: string }) {
  const backdrops = useBackdrops(icon)
  return (
    <section className="flex min-w-0 flex-col gap-2">
      {/* As tall as the row of the picker's own heading, beside it. */}
      <h2 className="flex h-8 items-center font-semibold">{title}</h2>
      <div
        className="icon-box flex h-36 items-center justify-center rounded-xl border border-line"
        {...backdropAttributes(backdrops)}
      >
        {icon !== null && <IconPicture key={icon} id={icon} size={112} isInOwnBox />}
      </div>
      <p className="text-xs wrap-anywhere text-fg-secondary select-text">{description}</p>
    </section>
  )
}

type RecentIconsProps = { icons: IconView[]; onPick: (icon: number) => void; onRemove: (icon: number) => void }

/** The last icons applied. A right-click takes one off. */
function RecentIcons({ icons, onPick, onRemove }: RecentIconsProps) {
  const [menu, setMenu] = useState<OpenMenu | null>(null)
  const closeMenu = useCallback(() => setMenu(null), [])

  const openMenu = (event: React.MouseEvent, icon: number) => {
    setMenu({
      ...menuPlace(event),
      items: [{ icon: X, label: text.removeRecent, onPick: () => onRemove(icon) }],
    })
  }

  return (
    <section className="flex flex-col gap-2">
      <h2 className="font-semibold">{text.recentIcons}</h2>
      <div className="flex flex-wrap gap-1">
        {icons.map((icon) => (
          <button
            key={icon.id}
            type="button"
            aria-label={icon.name}
            data-tooltip={tooltipOf(icon)}
            onClick={() => onPick(icon.id)}
            onContextMenu={(event) => openMenu(event, icon.id)}
            className="flex size-14 items-center justify-center rounded-lg border border-line bg-card ring-accent outline-offset-1 hover:ring-2 focus-visible:outline-2 focus-visible:outline-signature-text"
          >
            <IconPicture id={icon.id} size={40} />
          </button>
        ))}
      </div>
      {menu && <ContextMenu menu={menu} onClose={closeMenu} />}
    </section>
  )
}
