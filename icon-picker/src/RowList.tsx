import { memo, useLayoutEffect, useMemo, useRef, useState } from "react"
import { flushSync } from "react-dom"
import { ArrowRight, LoaderCircle, TriangleAlert } from "lucide-react"
import type { RowView } from "./bindings/RowView"
import { Checkbox } from "./Checkbox"
import { PartDropTarget } from "./FileDragOverlay"
import { folderName } from "./files"
import { IconPicture } from "./IconPicture"
import { describeState } from "./iconText"
import { drawnItems, HEADING_HEIGHT, layOut, ROW_HEIGHT, rowAfterKey } from "./rowPlacement"
import { describeRow, rowName } from "./rowText"
import { strings } from "./strings"
import { toneLooks } from "./tones"
import { TruncatedText } from "./TruncatedText"
import { useElementSize } from "./useElementSize"

const text = strings.batch.row

/** How far each list was scrolled, for the one shown last: another page forgets it. */
let lastScroll = { list: 0, top: 0 }

type RowListProps = {
  /** Tells one list from another. */
  id: number
  rows: readonly RowView[]
  /** The libraries the rows are grouped by, when there are several. */
  libraries: readonly string[]
  selected: number | null
  /** The row files are dragged over. */
  dropRow: number | null
  onSelect: (row: number) => void
  onTick: (row: number, isTicked: boolean) => void
}

/** Batch's rows. Only those near the view exist, so hundreds scroll like a few. */
export function RowList({ id, rows, libraries, selected, dropRow, onSelect, onTick }: RowListProps) {
  const scroller = useRef<HTMLDivElement>(null)
  const { height } = useElementSize(scroller)
  // Counted in rows, so a scroll draws again only when another one comes in.
  const [firstRow, setFirstRow] = useState(0)
  const [focused, setFocused] = useState<number | null>(null)
  const layout = useMemo(() => layOut(rows, libraries.length > 1), [rows, libraries.length])

  const selectedRow = rows.findIndex((row) => row.id === selected)
  // Tab enters the list at one row, and the arrows go on from there.
  const keyboardRow = Math.min(focused ?? Math.max(0, selectedRow), rows.length - 1)

  useLayoutEffect(() => {
    if (lastScroll.list === id) scroller.current!.scrollTop = lastScroll.top
  }, [id])

  const onKeyDown = (event: React.KeyboardEvent) => {
    const row = rows[keyboardRow]
    if (event.key === " " && row && !(event.target instanceof HTMLInputElement)) {
      event.preventDefault()
      if (row.canTick) onTick(row.id, !row.isTicked)
      return
    }
    const next = rowAfterKey(keyboardRow, event.key, height, rows.length)
    if (next === null || !row) return
    event.preventDefault()
    flushSync(() => setFocused(next))
    scroller.current!.querySelector<HTMLElement>(`[data-place="${next}"]`)!.focus()
    if (next !== selectedRow) onSelect(rows[next].id)
  }

  return (
    <div
      ref={scroller}
      role="grid"
      aria-label={strings.batch.rows}
      aria-rowcount={rows.length}
      className="h-full overflow-y-auto"
      onKeyDown={onKeyDown}
      onBlur={() => setFocused(null)}
      onScroll={({ currentTarget: { scrollTop } }) => {
        lastScroll = { list: id, top: scrollTop }
        setFirstRow(Math.floor(scrollTop / ROW_HEIGHT))
      }}
    >
      <div role="presentation" className="relative" style={{ height: layout.height }}>
        {drawnItems(layout, firstRow * ROW_HEIGHT, height, keyboardRow).map((item) => {
          if ("heading" in item)
            return <Heading key={`library-${item.heading}`} top={item.top} library={libraries[item.heading]} />
          const row = rows[item.row]
          return (
            <Row
              key={row.id}
              row={row}
              place={item.row}
              top={item.top}
              isSelected={row.id === selected}
              takesKeyboard={item.row === keyboardRow}
              isDropTarget={row.id === dropRow}
              onFocus={setFocused}
              onSelect={onSelect}
              onTick={onTick}
            />
          )
        })}
      </div>
    </div>
  )
}

function Heading({ top, library }: { top: number; library: string }) {
  return (
    <div
      role="presentation"
      className="absolute inset-x-0 flex items-end gap-2 px-3 pb-2"
      style={{ top, height: HEADING_HEIGHT }}
    >
      <h2 className="shrink-0 font-semibold">{folderName(library)}</h2>
      {/* Two libraries can have the same name, as Steam's do on several drives. */}
      <TruncatedText text={library} className="text-xs leading-5 text-fg-secondary" />
    </div>
  )
}

type RowProps = {
  row: RowView
  place: number
  top: number
  isSelected: boolean
  takesKeyboard: boolean
  isDropTarget: boolean
  onFocus: (place: number) => void
  onSelect: (row: number) => void
  onTick: (row: number, isTicked: boolean) => void
}

function DrawnRow({ row, place, top, isSelected, takesKeyboard, isDropTarget, onFocus, onSelect, onTick }: RowProps) {
  const { icon, newIcon } = row
  const name = rowName(row)
  const detail = describeRow(row)
  const { icon: ToneIcon, color } = detail.tone ? toneLooks[detail.tone] : { icon: null, color: "text-fg-secondary" }
  return (
    <div
      role="row"
      aria-rowindex={place + 1}
      aria-selected={isSelected}
      data-row={row.id}
      data-place={place}
      tabIndex={takesKeyboard ? 0 : -1}
      onFocus={() => onFocus(place)}
      onClick={() => onSelect(row.id)}
      className="absolute inset-x-0 flex items-center gap-3 rounded-lg pr-3 -outline-offset-2 hover:bg-control focus-visible:outline-2 focus-visible:outline-signature-text aria-selected:bg-active"
      style={{ top, height: ROW_HEIGHT }}
    >
      {/* The room around the box ticks it too, rather than selecting the row. */}
      <label
        role="gridcell"
        className="flex h-full items-center pr-1 pl-3"
        onClick={(event) => event.stopPropagation()}
      >
        <Checkbox
          tabIndex={-1}
          aria-label={name}
          checked={row.isTicked}
          disabled={!row.canTick}
          onChange={(event) => onTick(row.id, event.target.checked)}
        />
      </label>
      <div role="gridcell" className="flex shrink-0 items-center gap-3">
        <div className="size-8" data-tooltip={icon ? describeState(icon.state, row.folder) : undefined}>
          {icon && <IconPicture key={icon.id} id={icon.id} size={32} />}
        </div>
        <ArrowRight size={12} aria-hidden className="text-fg-secondary" />
        <div className="flex size-8 items-center justify-center">
          {newIcon ? (
            // Faded while the folder keeps its own.
            <div className={row.hasWorkingIcon && !row.isTicked ? "opacity-40" : ""}>
              <IconPicture key={newIcon.id} id={newIcon.id} size={32} />
            </div>
          ) : (
            row.search === "searching" && (
              <LoaderCircle size={20} aria-hidden className="text-fg-muted motion-safe:animate-spin" />
            )
          )}
        </div>
      </div>
      <div role="gridcell" className="flex min-w-0 flex-1 flex-col">
        <TruncatedText text={name} hint={row.isShortcut ? text.shortcutHint(row.folder) : undefined} />
        <span className={`flex min-w-0 items-center gap-1 text-xs ${color}`}>
          {ToneIcon && <ToneIcon size={12} aria-hidden className="shrink-0" />}
          <TruncatedText text={detail.text} />
        </span>
      </div>
      {row.breaksAtUpdate && (
        <div role="gridcell" aria-label={text.breaks} data-tooltip={text.breaks} className="shrink-0 text-warning">
          <TriangleAlert size={16} aria-hidden />
        </div>
      )}
      {isDropTarget && <PartDropTarget className="justify-end rounded-lg pr-2" />}
    </div>
  )
}

/** Drawn again only for its own changes, not for each row found. */
const Row = memo(DrawnRow, (before, after) =>
  Object.keys(after).every((key) => {
    const name = key as keyof RowProps
    // Rows come as new objects each time, with the same content when nothing happened to them.
    return name === "row" ? JSON.stringify(before.row) === JSON.stringify(after.row) : before[name] === after[name]
  }),
)
