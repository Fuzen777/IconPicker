# Icon Picker's App

The app itself, in Rust and Tauri 2. What it does is in [FEATURES](../FEATURES.md), its conventions in [AGENTS](../AGENTS.md).

## Layout

| Folder | What it holds |
| --- | --- |
| `core` | Finding and ranking icons, SVGs, folder icons, shortcuts, exe icons, the clipboard, applying changes (elevated or not), settings and the data folder, without any UI. |
| `core/tests` | The core's tests. They only change copies in temporary folders. |
| `src-tauri` | The window, its commands, starting and restarting. `session.rs` holds the open folder, whatever page shows, and `folder.rs` its commands and its search. `builder.rs` holds the two icon builders, My Icons' and the open folder's. |
| `src` | The UI. `src/bindings` is generated from the Rust types by `cargo test`. |
| `assets` | The built-in icons, made by `..\Scripts\Build-FluentIconLibrary.ps1`, and their license. |
| `smoke` | Drives the real window. |

## Commands

Run in this folder.

| Command | What it does |
| --- | --- |
| `npm install` | Gets the UI's packages. |
| `..\Scripts\Dev.cmd` | Runs Icon Picker Dev, reloading as you change it. |
| `npm run build:dev` | Builds Icon Picker Dev into Cargo's `target\release`. |
| `..\Scripts\Package-App.ps1 -OutputFolder <folder>` | Builds the release's installer and portable zip. Publishes nothing. |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` | Check the Rust side. |
| `npm run check` | Checks the UI's types and lint, and runs its tests. |
| `..\Scripts\Check-App.cmd` | Runs all of these checks. |

A `.cargo\config.toml` in the repository's root, ignored by git, can set `target-dir` to build elsewhere.

## Data Folder

Icon Picker Dev keeps its settings in `%LocalAppData%\Icon Picker Dev`, apart from the installed app's. A plain `npm run tauri build` makes the daily app, which uses the real ones. Set `ICON_PICKER_APP_DATA` to a folder to use that one instead.

## Real Window Tests

`python smoke/shell.py <the built exe>` checks the settings and the window's place surviving a restart, a second launch with and without a folder, the themes, a narrow window, the right-click entry and the file types under a test key, What's New, and moving the data next to the app and back. `--screenshots <folder>` also saves pictures of the pages.

`python smoke/window.py <the built exe> <a folder with many icons>` makes a test library and drives Single through it: Ctrl+V, simulated drops, picks, Browse, shortcuts, applying and removing, recent icons and the divider surviving a restart, a refused folder, and scrolling. The folder with many icons is only searched. `--elevate` also runs the administrator retry, and `--drop` drags a file onto the window with the real mouse once the PC has been idle for 45 seconds. The real drop hasn't run yet: the PC was in use each time. `--screenshots <folder>` saves pictures.

`python smoke/batch.py <the built exe>` drives Batch and the libraries: starting ticks, filters, drops and Ctrl+V on rows, a whole library applied and removed, a search cancelled or applied before its end, a list of 1,000 folders, a drive, and several libraries as one list. Before each change it checks that every folder listed is in its temporary folder. `--elevate` and `--screenshots <folder>` do the same as above, and `--search <folder>`, as often as needed, also searches a real folder without changing it.

`python smoke/my_icons.py <the built exe>` drives My Icons and the builder with made-up icons: built-in icons, shapes, colors, sliders, moving an icon on a folder, icons that would vanish, saving, editing, duplicating, renaming and deleting, the question before unsaved changes are lost, simulated drops, Ctrl+V and copying, then Icons and Customize from a folder. It also times dragging and zooming a filled picture of 12 megapixels. `--screenshots <folder>` saves pictures.

All need Python with Playwright, and .NET's `dotnet.exe` as a sample program to copy, and run one at a time. They run a copy of the exe with its own data, in a temporary folder beside it, and every folder they change is in there. Close the app first: a copy already open would take their launches.

`python smoke/patched_apps.py <the built exe>` changes the icon of made-up apps, all copies of a signed exe in its temporary folder: the dialog's choices and warnings, a restore that gives back the exact original, an update followed by Reapply, a running exe, a missing one, and Forget. `--elevate` and `--screenshots <folder>` do the same as above.

`python smoke/packages.py <a folder outside the repository>` builds a test version, then installs and uninstalls "Icon Picker Test", and has its portable copy replace v0.4.0. The first run takes several minutes, later ones about a minute. `--previous <folder>` uses a real copy of v0.4.0 (its zip is on GitHub), which is only read and whose data is left out. `--screenshots <folder>` saves pictures. Delete the folder afterwards.
