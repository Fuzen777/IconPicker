import { useSyncExternalStore } from "react"
import { pictureAddress } from "./api"
import { shownTheme, watchTheme } from "./themeColor"

type IconPictureProps = {
  id: number
  size: number
  /** Its box shows it by itself, so it never needs a plate. */
  isInOwnBox?: boolean
}

/**
 * The picture of an icon, or of a folder's own, drawn at the screen's own pixels. One whose edge would vanish in the theme
 * comes on a small plate.
 */
export function IconPicture({ id, size, isInOwnBox = false }: IconPictureProps) {
  const theme = useSyncExternalStore(watchTheme, shownTheme)
  return (
    <img
      src={pictureAddress(id, Math.round(size * window.devicePixelRatio), isInOwnBox ? undefined : theme)}
      alt=""
      draggable={false}
      decoding="async"
      className="shrink-0 object-contain"
      style={{ width: size, height: size }}
    />
  )
}
