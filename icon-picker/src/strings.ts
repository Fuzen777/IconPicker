import type { AppTheme } from "./bindings/AppTheme"
import type { IconBadge } from "./bindings/IconBadge"
import type { IconSourceProblem } from "./bindings/IconSourceProblem"
import type { IconTarget } from "./bindings/IconTarget"

/** Every piece of UI text. Labels are Title Case; sentences are sentence case (workspace DESIGN.md → Copy). */
export const strings = {
  appName: "Icon Picker",
  cancel: "Cancel",
  ok: "OK",
  dismiss: "Dismiss",
  notAvailable: "Not Available Yet",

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
    openedThrough: (shortcut: string) => `Opened through the shortcut ${shortcut}, which shows the icon too`,
    library: "Library",
    changeFolder: "Change Folder",
    mode: "Mode",
    single: "Single",
    batch: "Batch",
    detecting: "Looking at the folder…",
    batchNotBuilt: "Giving every subfolder an icon isn't in this version yet. Single gives this folder one.",
    batchNotBuiltDrive: "Giving every subfolder an icon isn't in this version yet, and a drive can't take an icon itself.",
    useSingle: "Use Single",
  },

  single: {
    currentIcon: "Current Icon",
    newIcon: "New Icon",
    noNewIcon: "Pick an icon on the right.",
    willCopy: "Will be copied into the folder as folder-icon.ico.",
    willConvert: "Will be converted to an icon and copied into the folder as folder-icon.ico.",
    willLink: (path: string) => `Will be linked to ${path}.`,
    breaksTitle: "This Link Will Break at the Next Update",
    breaks:
      "The file sits in a version folder (such as app-1.2.3), which the app replaces when it updates. Set Icon Target to Copy in Settings to avoid this.",
    apply: "Apply",
    removeIcon: "Remove Icon",
    patchExe: "Patch Exe Icon…",
    recentIcons: "Recent Icons",
    removeRecent: "Remove from Recent Icons",
    resize: "Resize the Columns",
    resizeHint: "Drag to Resize\nDouble-click to reset",
    state: {
      none: "Standard folder icon.",
      copied: "Copied into the folder (folder-icon.ico).",
      linked: (path: string) => `Linked to ${path}.`,
      external: (path: string) => `From ${path}.`,
      broken: "Explorer can't show this folder's icon (its file is missing), so it shows the standard one.",
      missingFromShortcut:
        "The folder has an icon, but the shortcut may still show the standard one: applying makes it show the folder's icon.",
    },
  },

  picker: {
    found: "Icons Found",
    foundCount: (count: number) => `Icons Found (${count.toLocaleString("en")})`,
    inModule: (file: string, count: number) => `Icons in ${file} (${count.toLocaleString("en")})`,
    includeShortcuts: "Include Shortcuts",
    includeShortcutsHint:
      "Lists the icons shown by shortcuts (.lnk, .url) in the folder, and lets them be predicted. Applies to every folder.",
    back: "Back to the Folder's Icons",
    browse: "Browse",
    fileKind: "Icons and Pictures",
    icons: "Icons",
    customize: "Customize",
    searching: "Searching…",
    stopped: "The search of this folder stopped when you picked an icon yourself.",
    noIcon: (files: string) => `No icon could be read from ${files}.`,
    noneTitle: "No Icons Found",
    none: "Nothing in this folder can give it an icon. Use Browse to pick any icon or picture.",
    showAll: (count: number) => `Show All (${count.toLocaleString("en")})`,
    pictureSize: (width: number, height: number) => `${width} × ${height} px`,
    iconSize: (size: number) => `${size} px`,
    iconNumber: (number: number) => `icon ${number}`,
    scalable: "Scalable",
    fromShortcut: (shortcut: string, file: string) => `${shortcut} → ${file}`,
    usedRecently: (source: string) => `${source}, used recently`,
    badges: {
      exe: "EXE",
      dll: "DLL",
      ico: "ICO",
      image: "IMG",
      svg: "SVG",
      lnk: "LNK",
      url: "URL",
      mine: "MINE",
    } satisfies Record<IconBadge, string>,
  },

  report: {
    iconsSet: (count: number) => (count === 1 ? "Icon set" : `${count} icons set`),
    iconsRemoved: (count: number) => (count === 1 ? "Icon removed" : `${count} icons removed`),
    failed: (count: number) => (count === 1 ? "1 folder failed" : `${count} folders failed`),
    refused: (count: number) => (count === 1 ? "Windows refused 1 folder" : `Windows refused ${count} folders`),
    nothing: "Nothing to change",
    failure: (name: string, reason: string) => `${name}: ${reason}`,
    needAdmin: "These folders need admin rights:",
    refusedAdmin: "Windows refused these folders even with admin rights:",
    explorerHint: "If Explorer still shows the old icon, press F5 there, or use Restart Explorer in Settings.",
    retryAsAdmin: "Retry as Admin",
    declinedTitle: "Admin Rights Weren't Granted",
    declined: "Those folders were left as they are.",
    problems: {
      noIcon: "the file has no readable icon",
      invalidIconFile: "the .ico file is damaged",
      unreadableImage: "the picture can't be converted to an icon",
      unreadableVector: "the SVG can't be read, or draws nothing",
    } satisfies Record<IconSourceProblem, string>,
  },

  files: {
    useAsIcon: "Use as Icon",
    openFolder: "Open in Icon Picker",
    nowhere: "Open a folder to use this file as an icon",
    batch: "Switch to Single to use this file as an icon",
    titleBar: "Drop this file under the title bar to use it as an icon",
    none: "Nothing there is a folder or an icon file",
    opening: "Opening…",
  },

  notBuilt: {
    myIcons: "Your saved icons, and the builder that makes them, aren't in this version yet.",
    patchedApps: "The list of patched apps isn't in this version yet.",
  },

  settings: {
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
  discardDialog: {
    title: "Discard the Icons You Picked?",
    switching: "They haven't been applied yet.",
    replacing: (folder: string) =>
      `The icons picked in ${folder} haven't been applied yet, and opening another folder replaces it.`,
    confirm: "Discard",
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
