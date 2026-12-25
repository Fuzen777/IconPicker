import { pictureAddress } from "./api"

/** The picture of an icon, or of a folder's own, drawn at the screen's own pixels. */
export function IconPicture({ id, size }: { id: number; size: number }) {
  return (
    <img
      src={pictureAddress(id, Math.round(size * window.devicePixelRatio))}
      alt=""
      draggable={false}
      decoding="async"
      className="shrink-0 object-contain"
      style={{ width: size, height: size }}
    />
  )
}
