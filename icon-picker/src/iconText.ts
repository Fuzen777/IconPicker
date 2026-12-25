import type { FolderIconState } from "./bindings/FolderIconState"
import type { IconView } from "./bindings/IconView"
import type { NewIcon } from "./bindings/NewIcon"
import { strings } from "./strings"

const text = strings.picker

/** The line under an icon's name: its size, and which of a file's icons it is. */
export function detailOf({ detail }: IconView): string {
  if (detail.type === "scalable") return text.scalable
  if (detail.type === "picture") return text.pictureSize(detail.width, detail.height)
  const size = text.iconSize(detail.size)
  return detail.number === null ? size : `${size} · ${text.iconNumber(detail.number)}`
}

export function originOf({ name, origin }: IconView): string {
  if (origin.type === "built") return origin.isSaved ? text.fromMyIcons(name) : text.builtHere(name)
  if (origin.type === "shortcut") return text.fromShortcut(origin.path, origin.iconFile)
  return origin.type === "recent" ? text.usedRecently(origin.path) : origin.path
}

export const tooltipOf = (icon: IconView) => `${originOf(icon)}\n${detailOf(icon)}`

/** A path from the folder for a file inside it, and as it is for any other. */
export function pathFrom(folder: string, path: string): string {
  const start = folder.endsWith("\\") ? folder : `${folder}\\`
  return path.toLowerCase().startsWith(start.toLowerCase()) ? path.slice(start.length) : path
}

/** What icon a folder has. */
export function describeState(state: FolderIconState, folder: string): string {
  const texts = strings.single.state
  if (state.isBroken) return texts.broken
  if (state.isMissingFromShortcut) return texts.missingFromShortcut
  const path = state.iconPath ?? state.iconSetting ?? ""
  if (state.kind === "linked") return texts.linked(pathFrom(folder, path))
  if (state.kind === "external") return texts.external(path)
  return texts[state.kind]
}

/** What applying the icon picked does. */
export function describeNewIcon(icon: NewIcon | null): string {
  const texts = strings.single
  if (icon === null) return texts.noNewIcon
  if (icon.link !== null) return texts.willLink(icon.link)
  return icon.isConverted ? texts.willConvert : texts.willCopy
}
