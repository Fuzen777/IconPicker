---
type: Agent Instructions
---
# Icon Picker Design Reference

This file holds the app's declarations and its own surfaces. Everything else follows the workspace's shared `DESIGN.md`, which isn't in this repository; where the two differ, this file wins.

The choices marked *as previewed* were shown in the clickable preview of 2026-12-25 and not commented on. They stand until Fuzen says otherwise.

## Declarations

| Declaration | Choice |
| --- | --- |
| Signature color | Blue: Fill `#166ada` in light and `#1c6fdf` in dark, Text `#166ada` in light and `#82adec` in dark |
| Density | Comfortable |
| Icon set | Lucide |
| Touch support | No |
| Themes | Dark and light, following Windows by default (Settings → Theme) |

### Deviations

| Difference | Reason |
| --- | --- |
| The keyboard focus ring is Signature Text, not Signature Fill | The dark fill is too close to the dark window to show as a ring. Tsundoku does the same |
| The neutrals are Tsundoku's and Terminal Control Center's translucent layers, not the shared solid ladder | They come with a light theme, and the three apps look alike |

---

## Color

Every color is a token in the UI's `@theme` block, written `light-dark(light, dark)`. Never write a raw color in a component. The theme picked in Settings sets `color-scheme` on `:root` to `light`, `dark`, or `light dark` to follow Windows. Never use `prefers-color-scheme` or Tailwind's `dark:` variant: they follow Windows even when the user picked a theme.

### Signature

| Role | Light | Dark | Usage |
| --- | --- | --- | --- |
| Signature Text | `#166ada` | `#82adec` | The focus ring, links, checkboxes and sliders, the folder icon in Home's drop zone |
| Signature Text, hovered | `#1358b6` | `#99bcf1` | Links |
| Signature Fill | `#166ada` | `#1c6fdf` | Primary buttons |
| Signature Fill, hovered | `#1358b6` | `#207bf5` | Primary buttons |
| On Signature | `#ffffff` | `#ffffff` | Text and icons on the fill |

The light values are slightly darker, so the signature stays readable as text on the light gray window. The app icon keeps its own folder colors, and only the ribbon of the Dev icon takes the signature. The signature is never used for a status, and a warning always carries its icon and its words.

### Neutrals

| Role | Light | Dark | Usage |
| --- | --- | --- | --- |
| Page | `#f3f3f3` | `#202020` | The window: the title bar, and behind the content layer |
| Content Layer | black at 3.5% | black at 45% | The area holding the pages, sunk below the window |
| Card | white at 85% | white at 4% | Cards, settings rows, icon tiles, one step above the content layer |
| Control | black at 4.5% | white at 7.5% | Inputs, secondary buttons, hovered rows |
| Control, hovered | black at 7.5% | white at 11% | |
| Active Fill | `#d6d6d6` | `#404040` | The selected segment, tile or row, a toggle that is on |
| Border | black at 10% | white at 14% | Dividers and outlines |
| Border, strong | black at 20% | white at 24% | Home's drop zone, scrollbar thumbs, emphasis |
| Accent | `#767676` | `#a1a1a1` | The line under the current tab, hover rings, a focused field's border, an active control's border, the drop target's ring, progress |
| Text Primary | `#1b1b1b` | `#f2f2f2` | |
| Text Secondary | `#575757` | `#a3a3a3` | |
| Text Muted | `#767676` | `#808080` | |
| Tooltip | `#2b2b2b` | `#404040` | Tooltips and the label shown during a drag, under white text |

All of them are the values Tsundoku and Terminal Control Center use, except Active Fill and Accent: those apps mark a selection with their signature, where this one stays neutral as the shared file asks. Their light values are *as previewed*.

The window is solid, without Mica: confirmed by Fuzen on 2026-12-25.

### Status

| Status | Light | Dark |
| --- | --- | --- |
| Error, destructive | `#b3261e` | `#f87171` |
| Destructive button's fill | `#b3261e`, `#931f19` hovered | `#8f1d1d`, `#a32424` hovered |
| Warning | `#9a5b00` | `#e8b04a` |
| Success | `#0f7b0f` | `#6ccb5f` |

---

## Window and Navigation

- The title bar is the shared one, 48 px high. From the left: Back, the app's icon and name, then the tabs. At the right end, just before the window buttons: Settings, then the theme button, both icon boxes. The empty space between moves the window.
- The tabs are Home, My Icons, Patched Apps, then the folder opened last, named after it. The folder's tab is there only once a folder has been opened, and its full path is its tooltip.
- A tab is a 16 px icon and its label, as tall as the title bar. The current one has Text Primary and a 2 px Accent line under it; the others have Text Secondary. A hovered tab takes the Control fill.
- The page sits in the content layer, under the title bar, with a Border along its top and left and a rounded top-left corner.

| Place | Lucide icon |
| --- | --- |
| Back | `ArrowLeft` |
| Home | `House` |
| My Icons | `Palette` |
| Patched Apps | `AppWindow` |
| The open folder | `Folder` |
| Settings | `Settings` |
| Theme | `Sun`, `Moon`, or `SunMoon` when following Windows |

A folder name too long for the room is cut short with an ellipsis. When a folder is open and the window is under 920 px wide, the first three tabs keep only their icon, with the label as its tooltip, so the open folder's name stays. The preview didn't show a narrow window. The window opens at 1120 × 780 px and is at least 760 × 540.

---

## Pages

What each page does is in [FEATURES](./FEATURES.md). Its parts are arranged like this (*as previewed*):

- **Home**: the title and its sentence, the drop zone with Choose Folder, then the libraries.
- **Single**: the folder's path with Library and Change Folder, the Single and Batch switch, then two columns: the current and new icons, the actions and the recent icons; a divider; the icons found.
- **Batch**: the same top with Deep Search, Select All and the filters, the rows, a divider, the selected row's icons in a card, and a footer with the counts and the two actions.
- **My Icons**: the saved icons under their toolbar, a divider, then the builder with its preview beside its settings. In a narrow builder the preview is smaller and above them. The built-in icons, and those of a file holding several, take the place of the settings, with Back above them, and so does the default look. Set as Default and Edit Default Look sit at the right of the Background heading, and the warning about an icon that hardly shows under it.
- **The builder over a folder**: a dialog as large as the window allows, up to 980 by 680 px. It starts with the saved and built-in icons, or with the builder when there is already an icon to change.
- **Behind an icon**: the card, unless the icon's edge would vanish on it. Then the other theme's backdrop (`#202020` in light, `#f3f3f3` in dark) or a gray (`#808080`) for an edge both light and dark: the whole box where it holds one icon, a plate with round corners behind the picture in a list.
- **Patched Apps**: one card per exe, its actions on the right and its warning, if any, under them. What became of the last change shows above the cards until the page is left.
- **Patch dialog**: opened by Patch Exe Icon… in Single. The exe (a select when there are several), what patching it means as warnings, then the full copy checkbox. Cancel has the focus, and an exe that can't be patched leaves Patch Exe disabled.
- **Settings**: one card per setting: an icon, the name with a line of explanation, and the control on the right. Icon Builder Defaults has a chevron there, which opens the builder's own controls under a divider. File Types holds the shared picker.

### Batch Rows

- A row is 56 px high with an 8 px radius: its checkbox, the current icon, an arrow, the new icon, then its name over one line of 12 px text. Both icons are 32 px. A folder that keeps its own icon shows the new one at 40%, until it is ticked.
- The line under the name says where the new icon comes from, that the row is being searched or has none, or what became of its last change, in the status color and with its icon.
- The selected row takes Active Fill, a hovered one the Control fill. The space around the checkbox ticks the row; the rest of the row selects it. With the keyboard, arrows, Page Up and Down, Home and End select, and Space ticks.
- A link that would break at the next update has the warning icon at the row's right end, with the reason as its tooltip.
- Several libraries share one list. Each has a heading with its name and its path, since two can have the same name. The page then has no Single, Library or Change Folder, and Deep Search moves up beside the title.
- Search progress (its count, a 4 px bar and Cancel) sits at the right of the filters, and is there only during a search.
- Both dividers move by whole tiles: Single's by one recent icon, Batch's by one icon of the panel, which starts with three to a row and goes down to one.

### Controls

- On/off switches become checkboxes: Deep Search, Right-Click Entry and Keep Data with the App (*as previewed*).
- Single and Batch are a segmented control, and so are Theme and Icon Target in Settings. Batch's filters are pill-shaped toggles, with their count after the label in 12 px Text Secondary.
- A slider has its name over its left end and its value over its right end. The wheel moves it by a step, and a right-click puts it back.
- A color button shows its color and opens a panel: the presets, the last ones used, any color, and its hex value.
- Controls are 32 px high with 14 px text. The filters are 28 px high.
- An icon tile is a card with an 8 px radius: the icon, its name and its size, with the kind (EXE, ICO, IMG…) as a badge in its top right corner: white on black at 60%, so it reads over any icon. The selected tile takes the Active state.
- A setting not built yet has "Not Available Yet" in place of its control.
- The primary buttons are Choose Folder, Apply, New Icon and Save to My Icons. My Icons has two on one page, one for each side of its divider.

---

## Dragging Files and Folders

Tauri can't change the text beside the pointer, nor refuse a drop on part of the window, so the window shows both itself (*as previewed*).

| Dragged | Over | Shown |
| --- | --- | --- |
| Files | Single, anywhere in the view | The view gets the ring, with "Use as Icon" |
| Files | A Batch row | That row gets the ring, with "Use as Icon" at its right end |
| Files | Batch's side panel | The panel gets the ring, with "Use as Icon" |
| Files | My Icons' list | The list gets the ring, with "Start a New Icon" |
| Files | The builder | The builder gets the ring, with "Use as Icon" |
| Files | Home, Patched Apps, Settings | No ring; a line at the bottom says "Open a folder or My Icons to use this file as an icon" |
| Files | Batch, anywhere else | No ring; the line says "Drop this file on a folder to use it as its icon" |
| Files | The title bar, over Single or Batch | No ring; the line says "Drop this file under the title bar to use it as an icon" |
| A folder | Anywhere | The whole window is covered by a veil (Page at 70%) with the ring, and "Open in Icon Picker" |

- The ring is 2 px of Accent, drawn inside the target's edge, over the Control fill's hovered shade.
- The label has the tooltip's fill, white semibold text, an 8 px radius, a shadow and an icon (`Download`, or `FolderOpen` for a folder). It never takes the pointer.
- The line at the bottom also says when a paste or a drop holds nothing to use, and when files are pasted in Batch while no row is selected.
- Only the target under the pointer lights up, and everything goes back as soon as the drag leaves or ends.
