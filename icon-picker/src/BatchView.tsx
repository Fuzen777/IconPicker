import { useCallback, useState } from "react"
import { EyeOff, FolderX } from "lucide-react"
import {
  applyIcons,
  cancelSearch,
  dismissReport,
  filterRows,
  removeRowIcons,
  retryAsAdmin,
  selectRow,
  showHiddenRows,
  tickRow,
  toggleAllRows,
} from "./api"
import type { BatchView as Batch } from "./bindings/BatchView"
import type { FolderView } from "./bindings/FolderView"
import type { FilterCounts } from "./bindings/FilterCounts"
import type { RowFilters } from "./bindings/RowFilters"
import { Button, ToggleButton } from "./Button"
import { Checkbox } from "./Checkbox"
import { pickerPanel } from "./columnWidth"
import type { DialogContent } from "./Dialog"
import { EmptyState } from "./EmptyState"
import { Divider } from "./Divider"
import { PartDropTarget } from "./FileDragOverlay"
import { IconPickerPanel, Searching, type BuildStart } from "./IconPickerPanel"
import { describeReport } from "./report"
import { RowList } from "./RowList"
import { rowName } from "./rowText"
import { StatusMessage } from "./StatusMessage"
import { strings } from "./strings"
import { TruncatedText } from "./TruncatedText"
import { useColumnWidth } from "./useColumnWidth"

const text = strings.batch

/** The part of Batch files are dragged over. */
export type BatchDropTarget = { row: number } | "panel" | null

type BatchViewProps = {
  folder: FolderView
  batch: Batch
  dropTarget: BatchDropTarget
  panelWidth: number
  onPanelWidthChange: (width: number) => void
  ask: (content: DialogContent) => Promise<boolean>
  /** Takes the folder as each action leaves it. */
  onChange: (folder: Promise<FolderView | null>) => Promise<void>
  onBuild: (picker: number, start: BuildStart) => Promise<void>
}

/** A row for each folder with its predicted icon, and the selected one's icons beside them. */
export function BatchView({
  folder,
  batch,
  dropTarget,
  panelWidth,
  onPanelWidthChange,
  ask,
  onChange,
  onBuild,
}: BatchViewProps) {
  const { rows, selected } = batch
  const { isBusy } = folder
  const [action, setAction] = useState<"apply" | "remove" | "retry">("apply")
  const { view, divider } = useColumnWidth(pickerPanel, panelWidth, onPanelWidthChange)
  const onSelect = useCallback((row: number) => void onChange(selectRow(row)), [onChange])
  const onTick = useCallback((row: number, isTicked: boolean) => void onChange(tickRow(row, isTicked)), [onChange])

  const run = (name: typeof action, change: Promise<FolderView | null>) => {
    setAction(name)
    void onChange(change)
  }

  const remove = async () => {
    // Only these are removed, whatever a search still going on ticks while the question is open.
    const removed = rows.filter((row) => row.isTicked && row.icon !== null && row.icon.state.kind !== "none")
    const { title, body, confirm } = strings.removeDialog
    if (
      await ask({ title: title(removed.length), body, confirm, isDestructive: true })
    ) {
      run("remove", removeRowIcons(removed.map((row) => row.id)))
    }
  }

  const report = folder.report && describeReport(folder.report)
  const selectedRow = rows.find((row) => row.id === selected?.id)
  const hiddenCount = batch.count - rows.length
  const summary = text.summary(batch.count, batch.withIconCount) + (hiddenCount > 0 ? text.hidden(hiddenCount) : "")
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      {report && (
        <StatusMessage {...report} onDismiss={() => void onChange(dismissReport())}>
          {report.canRetryAsAdmin && (
            <Button variant="secondary" disabled={isBusy} onClick={() => run("retry", retryAsAdmin())}>
              {strings.report.retryAsAdmin}
            </Button>
          )}
        </StatusMessage>
      )}
      <div className="flex min-h-8 flex-wrap items-center gap-x-4 gap-y-2">
        <label
          className={`flex h-8 items-center gap-2 pl-3 ${batch.canTickAny ? "" : "text-fg-muted"}`}
          data-tooltip={text.selectAllHint}
        >
          <Checkbox
            checked={batch.tickedRows === "all"}
            isHalfTicked={batch.tickedRows === "some"}
            disabled={!batch.canTickAny}
            onChange={() => void onChange(toggleAllRows())}
          />
          {text.selectAll}
        </label>
        <Filters
          filters={batch.filters}
          counts={batch.filterCounts}
          onFilter={(filters) => void onChange(filterRows(filters))}
        />
        {(batch.isFindingRows || batch.isSearching) && (
          <div className="ml-auto flex items-center gap-3">
            {batch.isSearching && <Progress count={batch.count} searchedCount={batch.searchedCount} />}
            <Button variant="secondary" onClick={() => void onChange(cancelSearch())}>
              {strings.cancel}
            </Button>
          </div>
        )}
      </div>
      <div ref={view} className="flex min-h-0 flex-1">
        <div className="min-w-0 flex-1">
          {rows.length > 0 ? (
            <RowList
              id={batch.id}
              rows={rows}
              libraries={folder.folders}
              selected={selected?.id ?? null}
              dropRow={dropTarget !== null && dropTarget !== "panel" ? dropTarget.row : null}
              onSelect={onSelect}
              onTick={onTick}
            />
          ) : batch.isFindingRows ? (
            <Searching text={folder.isDeep ? text.findingRows : text.findingFolders} />
          ) : (
            !batch.isSearching && <NoRows batch={batch} isDeep={folder.isDeep} onShowHidden={() => void onChange(showHiddenRows())} />
          )}
        </div>
        <Divider label={text.resize} {...divider} />
        <aside
          data-picker-panel={selected?.id}
          className="relative flex shrink-0 flex-col gap-2 rounded-xl border border-line bg-card p-4"
          style={{ width: divider.width }}
        >
          {selected && selectedRow ? (
            <>
              <TruncatedText text={rowName(selectedRow)} className="shrink-0 text-lg font-semibold" />
              <IconPickerPanel key={selected.id} picker={selected} onChange={onChange} onBuild={onBuild} />
            </>
          ) : (
            <p className="m-auto max-w-90 text-center text-fg-secondary">{text.selectRow}</p>
          )}
          {dropTarget === "panel" && <PartDropTarget className="justify-center rounded-xl" />}
        </aside>
      </div>
      <footer className="flex items-center gap-2">
        <TruncatedText text={summary} className="flex-1 pl-3 text-fg-secondary tabular-nums" />
        <Button
          variant="secondary"
          disabled={batch.removeCount === 0 || isBusy}
          isLoading={isBusy && action === "remove"}
          onClick={() => void remove()}
        >
          {text.removeIcons(batch.removeCount)}
        </Button>
        <Button
          variant="primary"
          disabled={batch.applyCount === 0 || isBusy}
          isLoading={isBusy && action === "apply"}
          onClick={() => run("apply", applyIcons())}
        >
          {text.apply(batch.applyCount)}
        </Button>
      </footer>
    </div>
  )
}

const filterNames = Object.keys(text.filters) as (keyof RowFilters)[]

type FiltersProps = {
  filters: RowFilters
  counts: FilterCounts
  onFilter: (filters: RowFilters) => void
}

/** Which kinds of folders are listed, and how many there are of each. */
function Filters({ filters, counts, onFilter }: FiltersProps) {
  return (
    <div role="group" aria-label={text.show} className="flex items-center gap-2">
      <span className="text-fg-secondary">{text.show}</span>
      {filterNames.map((name) => (
        <ToggleButton
          key={name}
          shape="pill"
          isOn={filters[name]}
          data-tooltip={text.filters[name].hint}
          onClick={() => onFilter({ ...filters, [name]: !filters[name] })}
        >
          {text.filters[name].label}
          <span className="text-xs text-fg-secondary tabular-nums">{counts[name]}</span>
        </ToggleButton>
      ))}
    </div>
  )
}

function Progress({ count, searchedCount }: { count: number; searchedCount: number }) {
  const label = text.progress(searchedCount, count)
  return (
    <>
      <span className="text-xs text-fg-secondary tabular-nums">{label}</span>
      <div
        role="progressbar"
        aria-label={label}
        aria-valuemax={count}
        aria-valuenow={searchedCount}
        className="h-1 w-40 overflow-hidden rounded-full bg-line"
      >
        <div
          className="h-full rounded-full bg-accent"
          style={{
            width: `${(100 * searchedCount) / Math.max(1, count)}%`,
          }}
        />
      </div>
    </>
  )
}

function NoRows({ batch, isDeep, onShowHidden }: { batch: Batch; isDeep: boolean; onShowHidden: () => void }) {
  if (batch.count > 0) {
    return (
      <EmptyState icon={EyeOff} title={text.allHiddenTitle} text={text.allHidden}>
        <Button variant="secondary" onClick={onShowHidden}>
          {text.showHidden}
        </Button>
      </EmptyState>
    )
  }
  if (batch.isCancelled) return <EmptyState icon={FolderX} title={text.cancelledTitle} text={text.cancelled} />
  return <EmptyState icon={FolderX} title={text.noRowsTitle} text={isDeep ? text.noRowsDeep : text.noRows} />
}
