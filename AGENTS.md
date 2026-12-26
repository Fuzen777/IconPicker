---
type: Agent Instructions
title: AGENTS
---

## Introduction

- Icon Picker is a native Windows app (WinUI 3, C#) that gives folders a custom icon picked from the icons and images inside them, one folder at a time or for every subfolder at once.
- It grew out of the PowerShell script `Set Folder Icons.ps1` (removed since) and stays compatible with the icons that script wrote. [PROJECT.md](./PROJECT.md) holds the original spec and its decisions.

## Rules

- All UI text lives in `src/IconPicker.App/Strings/en-US/Resources.resw`, in English: `x:Uid` in XAML, the `Strings` helper in code. Never hard-code UI text.
- UI labels use Title Case: buttons, toggles, chips, navigation and mode names, headings, dialog titles and buttons, placeholders and short names. Minor words (a, an, the, and, or, of, to, in, on, for, with, as, at, by, from) stay lowercase unless first or last, and hyphenated words take both capitals (Built-In Icons). Sentences, status texts ("Icon set") and generated names stay in sentence case.
- `IconPicker.Core` has no UI dependency. Scanning, ranking, conversion and file writing go there, with unit tests; the app only presents and orchestrates.
- Keep the on-disk format compatible with the script: a copied icon is `folder-icon.ico` (hidden, system) referenced as `IconResource=folder-icon.ico,0`.
- Meta files (docs, scripts) go at the project root. `src/` holds only what ends up in the build, `tests/` the tests and their fixtures.
- After implementing a feature, update [FEATURES](./FEATURES.md).
- The look of the Rust version (`icon-picker`) is settled in [DESIGN](./DESIGN.md): read it before touching its UI.

## Layout


| Path                          | Contents                                                                                                                                 |
| ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `src/IconPicker.Core`         | UI-free logic: command line, rules, detection, candidates, icons, desktop.ini, applying                                                  |
| `src/IconPicker.App`          | The WinUI 3 app (assembly `IconPicker.exe`), in `lib\` in a release                                                                      |
| `src/IconPicker.Launcher`     | The `IconPicker.exe` at the top of a release, starting `lib\IconPicker.exe` (.NET Framework 4.8, built into Windows, so a few kilobytes) |
| `tests/IconPicker.Core.Tests` | MSTest tests for the Core library                                                                                                        |
| `icon-picker`                 | The app's next version in Rust and Tauri (Koma ICON-007), being built: see its `README.md`                                                |
| `Scripts`                     | Build, check, run and install scripts                                                                                                    |


## Building and Testing


| Script                                | What it does                                                                                                                                                                                           |
| ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Scripts\Build.cmd`                   | Builds the solution in Debug                                                                                                                                                                           |
| `Scripts\Check.cmd`                   | Builds from scratch with warnings as errors, runs the tests and checks formatting. Run it before every commit.                                                                                         |
| `Scripts\Run.cmd [folder]`            | Builds and starts the app, optionally on a folder                                                                                                                                                      |
| `Scripts\Install.cmd`                 | Publishes Release, self-contained, to `%LocalAppData%\Programs\Icon Picker` and adds a Start menu shortcut                                                                                             |
| `Scripts\Publish.cmd <folder>`        | Publishes the release layout to a folder: the launcher `IconPicker.exe` and the licences at the top, the app in `lib\`; used by Package and Install                                                    |
| `Scripts\Package.cmd`                 | Makes the release zip, `IconPicker-<version>-win-x64.zip` holding an `Icon Picker` folder, and its `.sha256`, in the build root's `release` folder; needs PowerShell 7                                 |
| `Scripts\Uninstall.cmd`               | Removes the right-click entry, the shortcut and the install folder, first moving a portable `Data` folder back to `%LocalAppData%`                                                                     |
| `tests\Make-TestLibrary.ps1`          | Builds a throwaway game library in `%TEMP%\IconPicker\test-library` (or `-Path`) covering each case the app handles, for trying it by hand                                                             |
| `Scripts\Build-FluentIconLibrary.ps1` | Rebuilds the built-in icons asset (`src\IconPicker.App\Assets\FluentIcons.zip` and its license) from Microsoft's Fluent UI System Icons; downloads the npm package and the repository's metadata files |


- Build output goes to `artifacts\` unless `IconPickerBuildRoot` is set. On this PC the git-ignored `Directory.Build.user.props` sets it to `D:\Dev\icon-picker`, since the project sits in Google Drive, which would sync the output and lock files mid-build.
- Package versions are central in `Directory.Packages.props`.
- Releases: Hybrid workflow via the shared `/release` skill and `.release.json` — normal dev commits bump `<Version>` in `Directory.Build.props` without editing `CHANGELOG.md` or tagging. Running `/release` curates `CHANGELOG.md`, bumps the release version, tags `vX.Y.Z`, and optionally runs `Scripts\Icon Picker - Build-Portable.cmd` (`--build`) or triggers `.github/workflows/release.yml` via `workflow_dispatch` (`--publish`; a pre-release for 0.x, pairing the version's `CHANGELOG.md` section above `.github/release-notes.md`). Running the workflow manually with no tag builds the zip without publishing. Code signing comes later: [Code Signing](DOCUMENTATION/Specs/Code%20Signing.md).
- SVGs are drawn with Svg.Skia and SkiaSharp, referenced by Core. `Directory.Build.targets` keeps the native packages' `.pdb` files (about 120 MB) out of every build and publish, and the tests project sets the win-x64 `RuntimeIdentifier` so only those natives are copied. SkiaSharp 4 marks the paint-only `DrawImage`/`DrawBitmap` overloads obsolete, which fails the build: use the `SKSamplingOptions` ones.
- In the app, a collection expression with items passed as `IReadOnlyList<T>`, `IReadOnlyCollection<T>` or `IEnumerable<T>` fails the build (`CsWinRT1032`: the compiler picks a hidden type for it, which WinRT can't handle once trimmed). Cast it to an array: `(string[])[folderPath]`. Empty ones (`[]`) are fine.
- User-facing release notes live in root [CHANGELOG.md](./CHANGELOG.md) (maintained via Koma and `/release`; GitHub Releases pair the version's section above `.github/release-notes.md`).
- The project is its own git repository, public at [https://github.com/Fuzen777/IconPicker](https://github.com/Fuzen777/IconPicker); the Coding monorepo it sits in ignores this folder. Commits use the GitHub noreply address set in this repository's git config, so no personal email is published. `README.md` and the other files GitHub shows stay standard GFM, without Obsidian admonitions.

## Technical Notes

- Unpackaged, self-contained Windows App SDK app, x64 only through its `RuntimeIdentifier` (the projects stay AnyCPU so every build lands in the same folder). `Program.cs` replaces the XAML-generated `Main` (`DISABLE_XAML_GENERATED_MAIN`) to run the elevated helper and the single-instance redirect before XAML starts.
- The command line is read raw with `GetCommandLine`: .NET's own version starts with `IconPicker.dll` and splits `"D:\"` the standard way, which breaks drive paths.
- View models are public (the XAML compiler needs them); their constructors are internal because they take internal services.
- The data folder is `%LocalAppData%\Icon Picker`, or a `Data` folder next to `IconPicker.exe` when one exists (portable). `DataLocation` decides it once at startup; turning portable on or off in Settings restarts the app with `--move-data`, and the new copy moves the data (`DataFolderMover`) before anything reads it, once the old one has exited. In it: `settings.json`, the elevated helper's `jobs` (never moved), `error.log`, saved icons in `My icons\<id>\`, built icons not saved in `Built\` (deleted after a day) and the recent icons in `Recent icons\` (`recent.json` and one `.ico` per icon, named after its hash; files dropped from the list are deleted at the next start, so an icon still picked can be applied).
- Every SVG goes through `SvgFile` (which removes anything that reaches outside the file) and `SvgRenderer` (which turns off Svg.Skia's own external loading); never hand Svg.Skia a file or stream directly. See [SVG Rendering](DOCUMENTATION/Docs/SVG%20Rendering.md).
- The open folder's `FolderViewModel` belongs to `Navigator`, not to `FolderPage` (which is cached): visiting other pages leaves it running and as it was, and only opening another folder disposes it, after asking when picks would be lost. Leaving a page asks only for pages implementing `IHasUnappliedChanges` (My Icons).
- A release keeps only the launcher and the licences at its top; the app runs from `lib\`. The launcher passes its raw command line through, and lets the app take the foreground. `DataLocation.AppRoot` is lib's parent in that layout (the app's own folder in a build): the portable `Data` folder and the folder's own icon go there. The launcher's one error message is plain English, since the app's resources are out of its reach.
- Drag and drop goes through `IconFileDrop`: one handler on the window's root (and one on the builder dialog's content, which sits in a popup the window's handler can't reach) finds the elements under the pointer and walks up to the nearest `IIconFileDropTarget` that takes the drop there; a folder opens when nothing takes the files. DragOver's answer (`AcceptedOperation`) only counts when set before any `await`, so the drag's files are read in the background once per drag and the answer is tentative until then. Parts never handle drag events themselves, so they can't compete for a drag. Give a target's root a `Transparent` background so the gaps between its parts count. Ctrl+V outside a text box goes through `IconFilePaste` to the current page's `IIconFilePasteTarget` (the builder dialog handles it itself); `IconFileSelection` in Core sorts dropped and pasted paths for both.
- WinUI shows one `ContentDialog` at a time: custom dialogs go through `DialogService.ShowAsync`, and nothing opens a dialog from inside one (the builder swaps its own panes instead).
- The right-click entry is written under `HKCU\Software\Classes\{Directory,Directory\Background,Drive}\shell\IconPicker` and points at whichever copy turned it on, so turning it on from a Debug build points it at the build folder.
- A `DirectoryInfo` from a folder listing caches its attributes: call `Refresh()` before reading them after a change (`FolderIconState.Read` does).
- Exe icon patching lives in `Core\Patching`: `ExeIconResources` rewrites only the first icon group (the one Explorer shows) through `BeginUpdateResource`/`UpdateResource`, giving the new images numbers no other icon uses so a restore can give the originals back their own; `ExeIconPatcher` works on a copy beside the exe (`.iconpicker.tmp`, signature cut off first by `PeLayout`, since a changed file's signature is broken anyway) and swaps it in with `File.Replace`. It refuses exes with data after their sections (`PeLayout.HasAppendedData`): `EndUpdateResource` drops it, which breaks single-file .NET apps and games packed into their exe. `PatchedAppStore` keeps `Patched apps\patched.json` and a folder per exe; an exe counts as changed by an update when its size or last write time differs from right after the patch. The elevated helper takes one operation per run with `--patch-elevated <job>`.
- Win32 interop goes through CsWin32, with a `NativeMethods.txt` per project.
- Trimming is off.

### Rust Version

- **Its data is its own.** The product's name in `tauri.conf.json` names the data folder, the window and the right-click entry. A plain build is "Icon Picker Development", so it never touches the released app's `%LocalAppData%\Icon Picker`. Only `Scripts\Package-App.ps1` builds "Icon Picker", with `tauri.release.conf.json`: never run such a build in its own place on a PC that uses the app. The `ICON_PICKER_APP_DATA` environment variable names another folder: tests and trials set it, so they never touch the data of whoever runs them. A `Data` folder next to the exe wins over both, as it does in the WinUI app.
- The web view's own files go in the data folder's `WebView`. They are never moved: the restart that moves the data deletes them first, waiting for the previous window's web view to let go of them.
- `src-tauri/src/lib.rs` starts in this order: an elevated copy does its one job and exits; the restart that moves data moves it; the single-instance plugin hands a second launch over; then the window is made, hidden, and the page shows it once drawn (`show_window`, or after 4 seconds if the page never does).
- A second launch leaves its folder in `RequestedFolder` and emits `folder-requested`. The page takes it with `take_requested_folder`, once at start and at each event, so a folder asked for while the page loads isn't lost.
- `src/api.ts` is the only UI file that calls Tauri, and `src/strings.ts` holds every UI text. The one text outside it is `failure.rs`'s, for when the app can't start.
- Dialogs go through `useDialogs` in `App.tsx`, one at a time. While one is open, the rest of the window is `inert`, except the window buttons.
- The open folder belongs to `Session` (`session.rs`), not to the page: another page leaves its search running and its picks as they were. Every command in `folder.rs` gives the whole folder as it is afterwards (`FolderView`), and work that goes on by itself sends it with `folder-changed`. Answers and events can cross, so each view has a growing `version` and the page keeps the highest.
- `IconPicker` (`core/src/picker.rs`) and `IconPickerPanel.tsx` know nothing of the mode they are in: `Batch` (`core/src/batch.rs`) gives each row a picker of its own, and a row goes by its picker's ID. The page names icons and pickers by ID, never by path. An ID is never used twice, not even after a restart, since the web view keeps the pictures it drew by their ID.
- Batch's ticks, filters and what Apply or Remove act on are decided in `batch.rs`, never in the page. The page gets only the rows shown. Remove acts on the rows ticked when its question was asked, not on those a search ticked meanwhile.
- `RowList.tsx` draws only the rows near the view, so a row that isn't on screen isn't in the document. `api.ts` sends select, tick and filter commands one after the other: quick key presses could otherwise arrive in the wrong order.
- Each `IconBuilder` (`core/src/builder/icon_builder.rs`) lives in the app, not in the page: `builder.rs` holds one for My Icons and one for the open folder. The page sends one change at a time (`builderQueue.ts`, which joins a drag's waiting ones) and gets the whole builder back.
- The builder's previews are raw pixels put on canvases. While the pointer drags or zooms, only the large one is drawn (`draw_quick_preview`); all are drawn again once it rests.
- `TileList.tsx` draws every grid of icons, and only the rows near the view. The element that scrolls it must have `data-scroller`.
- The UI isn't formatted with Prettier's defaults: two spaces, no semicolons, and lines up to 120 characters.
- Exe icons: `core/src/patching/changes.rs` makes each change whole (save the original, patch, record), and `src-tauri/src/exes.rs` runs one at a time, through the elevated copy when Windows refuses. After one, the pictures drawn from that exe get new IDs (`redraw`). Records and backups are read and written by both apps. When applying again fails, the app keeps the record, where the WinUI one forgets the exe.
- Never test patching on an exe in its own place, only on copies in a temporary folder.
- The right-click entry (`core/src/shell/right_click_entry.rs`) goes under the key `ICON_PICKER_CLASSES_KEY` names, when set. Tests always set it. A terminal inside a packaged app has a private copy of the registry, so the smoke tests read and write it through WMI.
- `core/src/copy_kind.rs` tells an installed copy (`uninstall.exe` beside it) from a portable one (`.portable.txt`), and clears away the WinUI app a copy replaced. The app doesn't look for updates: a component shared by several apps will.
- A 0.x version is published as a normal release, not a pre-release: GitHub's latest release skips those, and the updates planned later will read it.
- `windows/hooks.nsh` keeps the installer out of the data folder and has the app take its right-click entry away when it is uninstalled. `smoke/packages.py` tests it all with a product of its own.

<!-- koma:start -->
## Issue Tracking (Koma)

- Prefer the `koma` MCP server when connected (`koma_prime` and `koma_ready_tasks`), and fall back to the CLI (`koma prime` or `koma ready --json`) otherwise.
- Log implementation notes as agent comments (`koma_update_task` with `comment`, or `koma_add_comment` with `author_type: "agent"`) instead of overwriting descriptions.
- Move verified work into `review` unless `AGENTS.md` asks to move directly to `done`.
- Change tasks, comments and checks only through Koma (MCP or CLI); never edit `.tasks/` files by hand, as that causes sync divergences.
<!-- koma:end -->
