import type { FolderIconKind } from "./bindings/FolderIconKind"

/** Every piece of UI text. Labels are Title Case; sentences are sentence case (workspace DESIGN.md → Copy). */
export const strings = {
  appName: "Icon Picker Prototype",
  emptyTitle: "No Folder Open",
  emptyBody: "Drop a folder here, or copy one in Explorer and press Ctrl+V.",
  dropHere: "Drop to Open",
  opening: "Opening…",
  setIcon: "Set Icon",
  removeIcon: "Remove Icon",
  retryElevated: "Retry as Administrator",
  candidateCount: (count: number) => `${count.toLocaleString("en")} ${count === 1 ? "Icon" : "Icons"}`,
  candidates: "Icons",
  iconKind: {
    none: "No Icon",
    copied: "Copied Icon",
    linked: "Linked Icon",
    external: "Icon From Elsewhere",
  } satisfies Record<FolderIconKind, string>,
  applied: "The folder's icon was changed.",
  refused: "Windows refused access to this folder.",
  nothingToOpen: "Nothing there is a folder or an icon file.",
}
