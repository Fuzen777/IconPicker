import type { AppTheme } from "./bindings/AppTheme"
import type { BuiltInIconStyle } from "./bindings/BuiltInIconStyle"
import type { IconBadge } from "./bindings/IconBadge"
import type { IconShape } from "./bindings/IconShape"
import type { IconSourceProblem } from "./bindings/IconSourceProblem"
import type { IconTarget } from "./bindings/IconTarget"
import type { RowFilters } from "./bindings/RowFilters"

const folders = (count: number) => (count === 1 ? "1 folder" : `${count} folders`)

/** Every piece of UI text. Labels are Title Case; sentences are sentence case (workspace DESIGN.md → Copy). */
export const strings = {
  appName: "Icon Picker",
  devAppName: "Icon Picker Dev",
  cancel: "Cancel",
  ok: "OK",
  dismiss: "Dismiss",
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
    allHidden: "Your filters leave out every folder here. Show them for now, or turn a filter back on.",
    showHidden: "Show Hidden Folders",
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
    iconsHint: "Pick one of your saved icons, or build one from Microsoft's Fluent icons",
    customize: "Customize",
    customizeHint: "Put the picked icon on a background in the builder, and recolor an SVG drawn in one color",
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
    fromMyIcons: (name: string) => `${name}, from My Icons`,
    builtHere: (name: string) => `${name}, built for this folder`,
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

  myIcons: {
    title: "My Icons",
    saved: "Saved Icons",
    builder: "Icon Builder",
    newIcon: "New Icon",
    edit: "Edit",
    duplicate: "Duplicate",
    duplicateName: (name: string) => `${name} (copy)`,
    rename: "Rename",
    delete: "Delete",
    openFolder: "Open Folder",
    copyIconPath: "Copy Icon Path",
    copyFolderPath: "Copy Folder Path",
    copyIcon: "Copy Icon",
    noneTitle: "No Icons Yet",
    none: "Build an icon from Microsoft's Fluent icons or any SVG: give it a color, set it on a background, and use it for any folder.",
    browseBuiltIn: "Browse Built-In Icons",
    save: "Save to My Icons",
    resize: "Resize the Icon List",
    discardDialog: {
      title: "Discard Your Changes to This Icon?",
      body: "They haven't been saved to My Icons.",
      confirm: "Discard",
    },
    renameDialog: { title: "Rename Icon", label: "New Name", confirm: "Rename" },
    deleteDialog: {
      title: (name: string) => `Delete ${name}?`,
      body: "Folders already using it keep their icon.",
      confirm: "Delete",
    },
  },

  builder: {
    preview: "Preview",
    previewHint: "Drag to Move, Scroll to Zoom\nDouble-click to center",
    folderPreviewHint: "Drag to Move, Scroll to Resize\nDouble-click to center",
    empty: "Choose an icon to start.",
    icon: "Icon",
    noSource: "No icon chosen yet.",
    from: (source: string) => `From ${source}`,
    builtInIcons: "Built-In Icons",
    severalColors: "This SVG has several colors, which are kept.",
    recolor: "Custom Color",
    iconColor: "Icon Color",
    background: "Background",
    shape: "Background Shape",
    shapes: {
      None: "No Background",
      Square: "Square",
      Rounded: "Rounded Square",
      Circle: "Circle",
      Folder: "Windows Folder",
    } satisfies Record<IconShape, string>,
    backgroundColor: "Background Color",
    folderColor: "Folder Color",
    backToYellow: "Back to Yellow",
    hardlyShows: "The icon hardly shows on this background.",
    fixBackground: "Fix Background",
    fillShape: "Fill Shape",
    fillShapeHint: "The icon covers the whole shape. Drag it on the preview to move it.",
    outline: "Outline",
    outlineColor: "Outline Color",
    iconSize: "Icon Size",
    zoom: "Zoom",
    sliderHint: "Scroll to Adjust\nRight-click to reset",
    percent: (value: number) => `${value}%`,
    automaticIconColor: "Automatic Icon Color",
    automaticIconColorHint: "Built-in icons are white or black, whichever shows on the background, or a shade of the folder's color. Other files keep their colors.",
    setAsDefault: "Set as Default",
    setAsDefaultHint: "New icons start with this look.",
    editDefaultLook: "Edit Default Look",
    defaultLook: "Default Look",
    defaultLookDescription: "How new icons start. The icon being built stays as it is.",
    name: "Name",
    back: "Back",
    unreadableSource: "This icon's source can no longer be read.",
    unreadableFile: (file: string) => `${file} can't be read.`,
    nothingToDraw: "This icon has nothing to draw.",
  },

  builderDialog: {
    listTitle: "Icons",
    title: "Build an Icon",
    use: "Use for This Folder",
    save: "Save to My Icons",
    saveChanges: "Save the Changes to My Icons",
  },

  colors: {
    presets: "Colors",
    recent: "Recent",
    any: "Any Color",
    hex: "Hex Value",
  },

  iconList: {
    search: "Search Icons",
    style: "Style",
    styles: [
      { value: "Regular", label: "Regular" },
      { value: "Filled", label: "Filled" },
    ] satisfies { value: BuiltInIconStyle; label: string }[],
    noMatch: "No built-in icon matches.",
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
    exe: {
      patched: (name: string) => `${name} patched`,
      restored: (name: string) => `${name} restored`,
      restartHint: "Windows caches icons: if the old one still shows, restart Explorer.",
      notListed: "It couldn't be added to Patched Apps, so it can't be restored from there:",
      stillListed: "It couldn't be taken off this list:",
      runningTitle: (name: string) => `${name} is running`,
      running: "Close it, then try again. Nothing was changed.",
      declined: "The exe was left as it is.",
      failedTitle: (name: string) => `Couldn't change ${name}`,
      reasons: {
        refused: "Windows refused access, even as admin.",
        noIcon: "It has no icon to replace.",
        appendedData: "It carries data after its code, which patching would destroy.",
        missing: "The exe, or the file saved to restore it, is gone.",
        changed: "It changed since it was patched, probably by an update, which restoring would undo.",
      },
    },
  },

  patchDialog: {
    title: (file: string) => `Patch ${file}`,
    intro: "Writes the new icon into the exe itself. Patched Apps can restore the original.",
    exe: "Exe",
    runningTitle: (file: string) => `${file} Is Running`,
    running: "Close it before patching.",
    appendedDataTitle: "Can't Patch This Exe",
    appendedData:
      "It carries data after its code (a single-file app or a packed game), which patching would destroy.",
    noIconTitle: "No Icon to Replace",
    noIcon: "This exe has no icon of its own.",
    antiCheatTitle: (antiCheat: string) => `${antiCheat} Found`,
    antiCheat: "Online games can flag or ban a changed exe. Patch only a game you play offline.",
    signedTitle: "Signed Exe",
    signed:
      "Patching breaks its signature: Windows may warn when it starts, and antivirus may flag it. Only a full copy brings the signature back.",
    alreadyPatched: "Already patched: the original icon saved the first time stays.",
    keepFullCopy: (size: string) => `Keep a Full Copy of the Exe (${size})`,
    keepFullCopyHint:
      "Restoring then gives back the exact original file, signature included. Otherwise only its original icon is saved, which takes a few KB.",
    confirm: "Patch Exe",
  },

  patchedApps: {
    title: "Patched Apps",
    details: (date: string, kept: string) => `Patched ${date} · ${kept}`,
    copyKept: (size: string) => `full copy kept (${size})`,
    iconSaved: "original icon saved",
    restore: "Restore Original",
    reapply: "Reapply",
    openFolder: "Open Folder",
    forget: "Forget",
    states: {
      changed:
        "Changed since patching, probably by an update that brought its own icon back. Reapply gives it the patched icon again.",
      missing: "The exe is gone. Forget it to delete what was saved for it.",
    },
    noneTitle: "No Patched Apps",
    none: "Open an app's folder, pick an icon, then use Patch Exe Icon to write it into the exe itself.",
    forgetDialog: {
      title: (name: string) => `Forget ${name}?`,
      body: "Its saved original icon is deleted, so it can no longer be restored. The exe stays as it is.",
      confirm: "Forget",
    },
    forgetFailed: (name: string) => `Couldn't forget ${name}`,
  },

  files: {
    useAsIcon: "Use as Icon",
    startIcon: "Start a New Icon",
    openFolder: "Open in Icon Picker",
    nowhere: "Open a folder or My Icons to use this file as an icon",
    batch: "Drop this file on a folder to use it as its icon",
    nothingSelected: "Select a folder first, to use this file as its icon",
    titleBar: "Drop this file under the title bar to use it as an icon",
    none: "Nothing there is a folder or an icon file",
    opening: "Opening…",
  },

  settings: {
    theme: "Theme",
    themeDescription: "Light, dark, or the same as Windows.",
    themes: { System: "Windows", Light: "Light", Dark: "Dark" } satisfies Record<AppTheme, string>,
    iconTarget: "Icon Target",
    iconTargetDescription:
      "When the icon comes from an .exe or .ico inside the folder. A copy survives updates that rename or move the file; a link adds no file. Pictures and files from elsewhere are always copied.",
    iconTargets: { copy: "Copy", link: "Link" } satisfies Record<IconTarget, string>,
    builderDefaults: "Icon Builder Defaults",
    builderDefaultsDescription:
      "How new icons start. Until you change it, built-in icons start on a blue rounded square and files without a background.",
    showOptions: "Show Options",
    hideOptions: "Hide Options",
    resetToDefault: "Reset to Default",
    rightClickEntry: "Right-Click Entry",
    useThisCopy: "Use This Copy",
    rightClickEntryElsewhere: (program: string) => `The entry opens another copy of Icon Picker: ${program}`,
    rightClickEntryDescription:
      "Adds \"Pick Folder Icon…\" when right-clicking a folder, the empty space inside one, or a drive. On Windows 11 it sits under \"Show more options\".",
    fileTypes: "File Types",
    fileTypesDescription: "Open these files with Icon Picker. Each starts a new icon in My Icons.",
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
    whatsNew: "What's New",
    whatsNewUnseen: "What's New, Not Seen Yet",
    showWhatsNew: "Show What's New After Updating",
    showWhatsNewDescription: "Opens the list of changes once, the first time a new version starts.",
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
