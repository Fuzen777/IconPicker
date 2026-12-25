import type { SavedIconView } from "./bindings/SavedIconView"
import { IconPicture } from "./IconPicture"
import { strings } from "./strings"
import { savedIconTile } from "./tileGrid"
import { TileList } from "./TileList"

type SavedIconListProps = {
  icons: readonly SavedIconView[]
  selected?: string | null
  /** The arrows pick each icon they reach. */
  picksOnMove?: boolean
  onPick: (id: string) => void
  onOpen?: (id: string) => void
  onMenu?: (id: string, event: React.MouseEvent) => void
}

/** The icons saved to My Icons. */
export function SavedIconList({ icons, selected, picksOnMove, onPick, onOpen, onMenu }: SavedIconListProps) {
  return (
    <TileList
      label={strings.myIcons.title}
      items={icons}
      size={savedIconTile}
      keyOf={(icon) => icon.id}
      tooltipOf={(icon) => icon.name}
      chosen={icons.findIndex((icon) => icon.id === selected)}
      picksOnMove={picksOnMove}
      onPick={(icon) => onPick(icon.id)}
      onDoubleClick={(icon) => onOpen?.(icon.id)}
      onMenu={(icon, event) => onMenu?.(icon.id, event)}
    >
      {(icon) => (
        <span className="flex size-full flex-col items-center justify-center gap-2 px-2">
          <IconPicture key={icon.picture} id={icon.picture} size={64} />
          <span className="w-full truncate text-center text-xs font-medium">{icon.name}</span>
        </span>
      )}
    </TileList>
  )
}
