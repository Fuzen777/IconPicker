# Icon Picker in Rust

The next version of Icon Picker, moving from WinUI to Rust and Tauri 2 (Koma `ICON-007`). It isn't the app people install yet: that one is in `../src`.

Built so far: the window with its tabs, Home, Settings, Single and Batch with their icon picker, the libraries, My Icons with the icon builder, changing an exe's own icon with Patched Apps, the right-click entry, the installer, the portable zip and What's New. Not built yet: updating itself.

## Layout

| Folder | What it holds |
| --- | --- |
| `core` | Finding and ranking icons, SVGs, folder icons, shortcuts, exe icons, the clipboard, applying changes (elevated or not), settings and the data folder, without any UI. |
| `core/tests` | The current app's tests, ported. They only change copies in temporary folders. |
| `src-tauri` | The window, its commands, starting and restarting. `session.rs` holds the open folder, whatever page shows, and `folder.rs` its commands and its search. `builder.rs` holds the two icon builders, My Icons' and the open folder's. |
| `src` | The UI. `src/bindings` is generated from the Rust types by `cargo test`. |
| `comparison` | Draws, extracts, searches and keeps data with both apps' code, to compare them. |
| `smoke` | Drives the real window. |

## Commands

Run in this folder.

| Command | What it does |
| --- | --- |
| `npm install` | Gets the UI's packages. |
| `npm run tauri dev` | Runs the app. |
| `npm run tauri build` | Builds it into Cargo's `target\release`, as Icon Picker Development. |
| `..\Scripts\Package-App.ps1 -OutputFolder <folder>` | Builds the release's installer and portable zip. Publishes nothing. |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` | Check the Rust side. |
| `npm run check` | Checks the UI's types and lint, and runs its tests. |
| `..\Scripts\Check-App.cmd` | Runs all of these checks. |

A `.cargo\config.toml` in the repository's root, ignored by git, can set `target-dir` to build elsewhere.

## Data Folder

A build other than a release keeps its settings in `%LocalAppData%\Icon Picker Development`, apart from the installed app's. Set `ICON_PICKER_APP_DATA` to a folder to use that one instead.

## Real Window Tests

`python smoke/shell.py <the built exe>` checks the settings and the window's place surviving a restart, a second launch with and without a folder, the themes, a narrow window, the right-click entry under a test key, What's New, and moving the data next to the app and back. `--screenshots <folder>` also saves pictures of the pages.

`python smoke/window.py <the built exe> <a folder with many icons>` makes a test library and drives Single through it: Ctrl+V, simulated drops, picks, Browse, shortcuts, applying and removing, recent icons and the divider surviving a restart, a refused folder, and scrolling. The folder with many icons is only searched. `--elevate` also runs the administrator retry, and `--drop` drags a file onto the window with the real mouse once the PC has been idle for 45 seconds. The real drop hasn't run yet: the PC was in use each time. `--screenshots <folder>` saves pictures.

`python smoke/batch.py <the built exe>` drives Batch and the libraries: starting ticks, filters, drops and Ctrl+V on rows, a whole library applied and removed, a search cancelled or applied before its end, a list of 1,000 folders, a drive, and several libraries as one list. Before each change it checks that every folder listed is in its temporary folder. `--elevate` and `--screenshots <folder>` do the same as above, and `--search <folder>`, as often as needed, also searches a real folder without changing it.

`python smoke/my_icons.py <the built exe>` drives My Icons and the builder with made-up icons: built-in icons, shapes, colors, sliders, saving, editing, duplicating, renaming and deleting, the question before unsaved changes are lost, simulated drops, Ctrl+V and copying, then Icons and Customize from a folder. It also times dragging and zooming a filled picture of 12 megapixels. `--screenshots <folder>` saves pictures.

All need Python with Playwright and run one at a time. They run a copy of the exe with its own data, in a temporary folder beside it, and every folder they change is in there. Close the app first: a copy already open would take their launches.

`python smoke/patched_apps.py <the built exe>` changes the icon of made-up apps, all copies of a signed exe in its temporary folder: the dialog's choices and warnings, a restore that gives back the exact original, an update followed by Reapply, a running exe, a missing one, and Forget. `--elevate` and `--screenshots <folder>` do the same as above.

`python smoke/packages.py <a folder outside the repository>` builds a test version, then installs and uninstalls "Icon Picker Test", and has its portable copy replace v0.4.0. The first run takes several minutes, later ones about a minute. `--previous <folder>` uses a real copy of v0.4.0, which is only read and whose data is left out. `--screenshots <folder>` saves pictures. Delete the folder afterwards.

## Comparison With the Current App

The SVGs come from the PC the comparison runs on and aren't kept here. It needs a folder holding `all.txt`, one SVG's full path per line.

1. `cargo run --release -p icon-picker-core --example compare -- svg <folder>/all.txt 256 <folder>/rust256`
2. `dotnet run -c Release --project comparison/current-app -- svg <folder>/all.txt 256 <folder>/skia256`
3. `python comparison/draw_with_edge.py <folder>/all.txt 256 <folder>/edge256`
4. `python comparison/compare.py <folder> 256`

Both programs also take:

- `modules <list> <output>`, which writes a hash of every icon in the listed `.exe` and `.dll` files.
- `folders <list> <output>`, which writes each listed folder's mode, rows and ranked candidates to `<output>.txt`, and the time each took to `<output>.tsv`. A folder written as `deep:<path>` gets the deep search. Nothing in the folders changes.
- `rows <list> <output>`, which writes how Batch starts each row of the listed folders: the folder's icon, the icon predicted, the tick and the version folder warning. `deep:<path>` works here too.
- `icons <list> <output>`, which writes the `.ico` each listed file gives a folder to the `<output>` folder.
- `recipes <list> <output>`, which draws built icons at every size to `<output>.rgba`. Each line of the list is a file, a tab, then a style as `recipe.json` holds it.
- `data <folder> <output>`, which writes everything a data folder holds.
- `change <folder> <zip> <exe>`, which changes a data folder in every way the app does. `<zip>` is the app's `FluentIcons.zip`, and `<exe>` gets another icon.

- `apply <folder> <copy or link> <file>` and `remove <folder>`, which change a folder's icon. Only give them test folders.

The Rust program's `elevate <app> <jobs folder> <file> <folder>...` gives several folders an icon, first as the user, then through one elevated copy of the app.

`python comparison/compare_exes.py <the Rust program> <the current app's program> <an empty folder> <an .ico> <exe>...` patches copies of exes with both programs' `exe` command and compares the files byte for byte. Each app also applies again and restores what the other patched. Then it ends the Rust program at 40 moments of a patch and checks that a whole exe is always there. The exes given are only read.

Only give `change` a copy of a data folder and of an exe. To check that both apps read each other's files, change the copy with one program, then run `data` with both and compare. The current app also writes values it works out from a style, such as `ClampedScale`, which can be ignored. The Rust program's `move <folder> <new folder>` moves a copy as going portable does.

The text outputs of `modules`, `folders` and `rows` can be compared as they are. Run each program twice before reading the times: the first one to open a folder waits for the disk.

A drawing counts as different from Edge's when more than 2% of its pixels match neither Edge's pixel nor anything between that pixel's neighbors.
