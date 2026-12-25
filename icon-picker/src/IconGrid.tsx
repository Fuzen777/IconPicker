import type { IconView } from "./bindings/IconView"
import { IconPicture } from "./IconPicture"
import { detailOf, tooltipOf } from "./iconText"
import { strings } from "./strings"
import { iconTile } from "./tileGrid"
import { TileList } from "./TileList"

type IconGridProps = {
  label: string
  icons: readonly IconView[]
  choice: number | null
  onPick: (icon: number) => void
}

/** The icons a folder or a file holds, to pick one from. */
export function IconGrid({ label, icons, choice, onPick }: IconGridProps) {
  return (
    <div data-scroller className="h-full overflow-y-auto">
      <TileList
        label={label}
        items={icons}
        size={iconTile}
        keyOf={(icon) => icon.id}
        tooltipOf={tooltipOf}
        chosen={icons.findIndex((icon) => icon.id === choice)}
        onPick={(icon) => onPick(icon.id)}
      >
        {(icon) => (
          <span className="flex size-full flex-col items-center px-2 pt-4">
            <IconPicture id={icon.id} size={64} />
            <span className="mt-2 w-full truncate text-center text-xs font-medium">{icon.name}</span>
            <span className="w-full truncate text-center text-xs text-fg-secondary">{detailOf(icon)}</span>
            <span className="absolute top-1 right-1 rounded bg-scrim px-1 text-[10px] leading-4 font-medium text-on-tooltip">
              {strings.picker.badges[icon.badge]}
            </span>
          </span>
        )}
      </TileList>
    </div>
  )
}
