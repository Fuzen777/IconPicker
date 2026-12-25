import { useCallback, useRef, useState } from "react"
import { X } from "lucide-react"
import { applyIcon, dismissReport, pickRecentIcon, removeIcon, removeRecentIcon, retryAsAdmin } from "./api"
import type { FolderView } from "./bindings/FolderView"
import type { IconView } from "./bindings/IconView"
import type { SingleView as Single } from "./bindings/SingleView"
import { Button, UnavailableButton } from "./Button"
import { widestIn } from "./columnWidth"
import { ContextMenu, type OpenMenu } from "./ContextMenu"
import { Divider } from "./Divider"
import { IconPickerPanel } from "./IconPickerPanel"
import { IconPicture } from "./IconPicture"
import { describeNewIcon, describeState, tooltipOf } from "./iconText"
import { describeReport } from "./report"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { useElementSize } from "./useElementSize"

const text = strings.single

type SingleViewProps = {
  folder: string
  single: Single
  columnWidth: number
  onColumnWidthChange: (width: number) => void
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
}

/** One folder's icon: the current and new ones, and the icons it can take. */
export function SingleView({ folder, single, columnWidth, onColumnWidthChange, onChange }: SingleViewProps) {
  const { icon, newIcon, picker, recentIcons, isBusy } = single
  const [action, setAction] = useState<"apply" | "remove" | "retry">("apply")
  const [draggedWidth, setDraggedWidth] = useState<number | null>(null)
  const columns = useRef<HTMLDivElement>(null)
  const { width: viewWidth } = useElementSize(columns)
  // A narrow window makes the column narrower only for as long as it lasts.
  const width = Math.min(draggedWidth ?? columnWidth, widestIn(viewWidth))

  const run = (name: typeof action, change: Promise<FolderView | null>) => {
    setAction(name)
    void onChange(change)
  }

  const report = single.report && describeReport(single.report)
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      {report && (
        <StatusMessage {...report} onDismiss={() => void onChange(dismissReport(picker.id))}>
          {report.canRetryAsAdmin && (
            <Button variant="secondary" disabled={isBusy} onClick={() => run("retry", retryAsAdmin())}>
              {strings.report.retryAsAdmin}
            </Button>
          )}
        </StatusMessage>
      )}
      <div ref={columns} className="flex min-h-0 flex-1">
        <div className="flex shrink-0 flex-col gap-3 overflow-y-auto pr-2 pb-0.5 pl-0.5" style={{ width }}>
          <div className="grid grid-cols-2 gap-x-4">
            <Preview
              title={text.currentIcon}
              icon={icon?.id ?? null}
              description={icon ? describeState(icon.state, folder) : ""}
            />
            <Preview title={text.newIcon} icon={newIcon?.id ?? null} description={describeNewIcon(newIcon)} />
          </div>
          {newIcon?.breaksAtUpdate && <StatusMessage tone="warning" title={text.breaksTitle} lines={[text.breaks]} />}
          <div className="flex flex-wrap gap-2">
            <Button
              variant="primary"
              disabled={newIcon === null || isBusy}
              isLoading={isBusy && action === "apply"}
              onClick={() => run("apply", applyIcon())}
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
            {single.hasPatchableExe && <UnavailableButton label={text.patchExe} />}
          </div>
          {recentIcons.length > 0 && (
            <RecentIcons
              icons={recentIcons}
              onPick={(recent) => void onChange(pickRecentIcon(picker.id, recent))}
              onRemove={(recent) => void onChange(removeRecentIcon(recent))}
            />
          )}
        </div>
        <Divider
          width={width}
          viewWidth={viewWidth}
          onResize={setDraggedWidth}
          onResized={(width) => {
            setDraggedWidth(null)
            onColumnWidthChange(width)
          }}
        />
        <IconPickerPanel picker={picker} onChange={onChange} />
      </div>
    </div>
  )
}

function Preview({ title, icon, description }: { title: string; icon: number | null; description: string }) {
  return (
    <section className="flex min-w-0 flex-col gap-2">
      {/* As tall as the row of the picker's own heading, beside it. */}
      <h2 className="flex h-8 items-center font-semibold">{title}</h2>
      <div className="flex h-36 items-center justify-center rounded-xl border border-line bg-card">
        {icon !== null && <IconPicture key={icon} id={icon} size={112} />}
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
    // The menu key has no pointer, so its menu opens on the icon.
    const box = event.currentTarget.getBoundingClientRect()
    const isFromKeyboard = event.button !== 2
    setMenu({
      x: isFromKeyboard ? box.left + box.width / 2 : event.clientX,
      y: isFromKeyboard ? box.top + box.height / 2 : event.clientY,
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
