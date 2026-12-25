import type { AppTheme } from "./bindings/AppTheme"
import type { IconBadge } from "./bindings/IconBadge"
import type { IconSourceProblem } from "./bindings/IconSourceProblem"
import type { IconTarget } from "./bindings/IconTarget"
import type { RowFilters } from "./bindings/RowFilters"

const folders = (count: number) => (count === 1 ? "1 folder" : `${count} folders`)

/** Every piece of UI text. Labels are Title Case; sentences are sentence case (workspace DESIGN.md → Copy). */
export const strings = {
  appName: "Icon Picker",
  cancel: "Cancel",
  ok: "OK",
  dismiss: "Dismiss",
  notAvailable: "Not Available Yet",
  resizeHint: "Drag to Resize\nDouble-click to reset",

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
  },

  libraries: {
    title: "Libraries",
    none: "No libraries yet. Use the Library button on a folder's page to add one.",
    notFound: "Not found",
    rescan: "Rescan",
    rescanAll: "Rescan All",
    add: "Add Library",
    remove: "Remove",
    /** A button that acts on one library, for a screen reader. */
    actionOn: (action: string, library: string) => `${action}: ${library}`,
  },

  folder: {
    openedThrough: (shortcut: string) => `Opened through the shortcut ${shortcut}, which shows the icon too`,
    library: "Library",
    libraryHint: "Keep this folder in your libraries, to rescan it from Home in one click.",
    allLibraries: (count: number) => `All Libraries (${count})`,
    changeFolder: "Change Folder",
    mode: "Mode",
    single: "Single",
    batch: "Batch",
    detecting: "Looking at the folder…",
    deepSearch: "Deep Search",
    deepSearchHint: "Look for game and app folders at any depth, instead of taking the direct subfolders.",
  },

  batch: {
    selectAll: "Select All",
    selectAllHint:
      "Unticks every folder shown when any is ticked, and otherwise ticks them all. Hidden folders keep their tick and are never applied.",
    show: "Show",
    filters: {
      alreadySet: {
        label: "Already Set",
        hint: "Folders that already have a working icon. Turn off to hide them.",
      },
      onlyPictures: {
        label: "Only Pictures",
        hint: "Folders where every icon found is a picture or an SVG, with no .exe, .ico or shortcut icon. Turn off to hide them. A folder whose icon you picked by hand stays.",
      },
      noMatch: { label: "No Match", hint: "Folders where no icon was found. Turn off to hide them." },
    } satisfies Record<keyof RowFilters, { label: string; hint: string }>,
    progress: (searched: number, count: number) => `Searching: ${searched} of ${count}`,
    findingRows: "Looking for game and app folders…",
    findingFolders: "Looking for folders…",
    rows: "Folders",
    noRowsTitle: "No Subfolders to Work On",
    noRows: "Nothing below this folder is worth searching. Try Deep Search, or switch to Single.",
    noRowsDeep: "No game or app was found below this folder. Turn off Deep Search to list its direct subfolders.",
    cancelledTitle: "Search Cancelled",
    cancelled: "No folder was found yet. Turn Deep Search off and on to search again.",
    allHiddenTitle: "Every Folder Is Hidden",
    allHidden: "Turn a filter back on to list them.",
    selectRow: "Select a folder to see every icon it can take, or to pick one with Browse.",
    resize: "Resize the Icon Picker",
    summary: (count: number, withIcon: number) =>
      `${folders(count)} · ${withIcon} already ${withIcon === 1 ? "has" : "have"} an icon`,
    hidden: (count: number) => ` · ${count} hidden`,
    apply: (count: number) => `Apply (${count})`,
    removeIcons: (count: number) => `Remove Icons (${count})`,
    row: {
      searching: "Searching…",
      noIcon: "No icon found",
      notSearched: "Not searched",
      from: (origin: string) => `From ${origin}`,
      shortcut: (name: string) => `${name} (Shortcut)`,
      shortcutHint: (folder: string) => `A shortcut to ${folder}: the folder gets the icon, and the shortcut shows it.`,
      iconSet: "Icon set",
      iconRemoved: "Icon removed",
      needsAdmin: "Needs admin rights",
      failed: (reason: string) => `Failed: ${reason}`,
      breaks:
        "This link will break at the next update: the file sits in a version folder. Set Icon Target to Copy in Settings to avoid this.",
    },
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
    notSearchedTitle: "Not Searched",
    notSearched: "The search was cancelled before this folder's end. Use Browse to pick any icon or picture.",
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
    batch: "Drop this file on a folder to use it as its icon",
    nothingSelected: "Select a folder first, to use this file as its icon",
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
  removeDialog: {
    title: (count: number) => (count === 1 ? "Remove 1 Icon?" : `Remove ${count} Icons?`),
    body: "The ticked folders get the standard folder icon back. Their other settings are kept, and so are icon files the app didn't make.",
    confirm: "Remove",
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
