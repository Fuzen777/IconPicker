import type { AppTheme } from "./bindings/AppTheme"
import type { FolderIconKind } from "./bindings/FolderIconKind"
import type { IconTarget } from "./bindings/IconTarget"

/** Every piece of UI text. Labels are Title Case; sentences are sentence case (workspace DESIGN.md → Copy). */
export const strings = {
  appName: "Icon Picker",
  cancel: "Cancel",
  ok: "OK",

  navigation: {
    label: "Pages",
    back: "Back",
    home: "Home",
    myIcons: "My Icons",
    patchedApps: "Patched Apps",
    settings: "Settings",
  },

  home: {
    title: "Pick Folder Icons",
    description:
      "Give a folder the icon of the game or app inside it, or any picture you like. Drop a folder anywhere in this window, or choose one.",
    dropHere: "Drop a Folder Here",
    chooseFolder: "Choose Folder",
    libraries: "Libraries",
    librariesNotBuilt: "Libraries aren't in this version yet.",
  },

  folder: {
    candidates: "Icons",
    candidateCount: (count: number) => `${count.toLocaleString("en")} ${count === 1 ? "Icon" : "Icons"}`,
    iconKind: {
      none: "No Icon",
      copied: "Copied Icon",
      linked: "Linked Icon",
      external: "Icon From Elsewhere",
    } satisfies Record<FolderIconKind, string>,
    noCandidatesTitle: "No Icons Found",
    noCandidates: "Drop a picture, .ico or .exe here to use it as the folder's icon.",
    setIcon: "Set Icon",
    removeIcon: "Remove Icon",
    changed: "The folder's icon was changed.",
    refused: "Windows refused access to this folder.",
    failed: "The folder's icon wasn't changed.",
    retryElevated: "Retry as Admin",
  },

  files: {
    useAsIcon: "Use as Icon",
    openFolder: "Open in Icon Picker",
    nowhere: "Open a folder to use this file as an icon",
    none: "Nothing there is a folder or an icon file",
    noIcon: "No icon was found in that file",
    opening: "Opening…",
  },

  notBuilt: {
    myIcons: "Your saved icons, and the builder that makes them, aren't in this version yet.",
    patchedApps: "The list of patched apps isn't in this version yet.",
  },

  settings: {
    notBuilt: "Not Available Yet",
    theme: "Theme",
    themeDescription: "Light, dark, or the same as Windows.",
    themes: { System: "Use Windows Setting", Light: "Light", Dark: "Dark" } satisfies Record<AppTheme, string>,
    iconTarget: "Icon Target",
    iconTargetDescription:
      "When the icon comes from an .exe or .ico inside the folder. A copy survives updates that rename or move the file; a link adds no file. Pictures and files from elsewhere are always copied.",
    iconTargets: { copy: "Copy into the Folder", link: "Link to the File" } satisfies Record<IconTarget, string>,
    rightClickEntry: "Right-Click Entry",
    rightClickEntryDescription:
      "Adds \"Pick Folder Icon…\" when right-clicking a folder, the empty space inside one, or a drive. On Windows 11 it sits under \"Show more options\".",
    portable: "Keep Data with the App (Portable)",
    portableOff: (folder: string) =>
      `Settings and saved icons are in ${folder}. Turn on to keep them in a Data folder next to the app instead, to carry the app with its data.`,
    portableOn: (folder: string) =>
      `Settings and saved icons are in ${folder}, next to the app. Turn off to move them to your user folder (AppData).`,
    portableUnavailable: (folder: string) =>
      `Settings and saved icons are in ${folder}. The app's own folder can't be written to (as in Program Files), so it can't keep them next to itself.`,
    libraries: "Libraries",
    librariesDescription: "Folders you rescan often, such as a Steam library. Rescan them from Home.",
    restartExplorer: "Restart Explorer",
    restartExplorerDescription:
      "Makes Explorer redraw folder icons it has cached. Open Explorer windows close.",
    restart: "Restart",
    version: (version: string) => `Version ${version}`,
  },

  moveDialog: {
    title: "Move the Data and Restart?",
    body: (folder: string) =>
      `Icon Picker closes, moves its settings and saved icons to ${folder}, and opens again.`,
    confirm: "Move and Restart",
  },
  notMovedDialog: {
    title: "Data Not Moved",
    body: (reason: string, folder: string) =>
      `Icon Picker couldn't move its data: ${reason}\n\nIt is still in ${folder}.`,
    timedOut: "its previous window didn't close.",
  },
  restartExplorerDialog: {
    title: "Restart Explorer?",
    body: "Open Explorer windows close, and the taskbar disappears for a moment.",
  },
  folderNotFoundDialog: {
    title: "Folder Not Found",
    body: (folder: string) => `${folder} doesn't exist or can't be opened.`,
  },
  errorDialog: {
    title: "Something Went Wrong",
    body: (error: string, log: string) => `${error}\n\nDetails were saved to ${log}.`,
    reload: "Reload",
  },
}
