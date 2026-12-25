# Icon Picker in Rust, a Prototype

A trial of moving Icon Picker from WinUI to Rust and Tauri 2 (Koma `ICON-006`). It isn't the app people install: that one is in `../src`. The results are in the Koma task.

## Layout

| Folder | What it holds |
| --- | --- |
| `core` | Icons, SVGs, folder icons, exe icons, the clipboard and the elevated job, without any UI. Written to be kept. |
| `core/tests` | The current app's tests, ported. They only change copies in temporary folders. |
| `src-tauri` | The window and its commands. Its folder listing (`session.rs`) only fills the grid: the real search isn't ported. |
| `src` | The UI. `src/bindings` is generated from the Rust types by `cargo test`. |
| `comparison` | Draws and extracts with both apps' code, to compare them. |
| `smoke` | Drives the real window. |

## Commands

Run in this folder.

| Command | What it does |
| --- | --- |
| `npm install` | Gets the UI's packages. |
| `npm run tauri dev` | Runs the app. |
| `npm run tauri build` | Builds it into Cargo's `target\release`. |
| `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` | Check the Rust side. |
| `npm run check` | Checks the UI's types and lint. |

A `.cargo\config.toml` in the repository's root, ignored by git, can set `target-dir` to build elsewhere.

## Real Window Test

`python smoke/window.py <the built exe> <a folder with many icons>` opens the app and tries Ctrl+V of copied files, setting and removing a folder icon, a refused folder and scrolling. `--elevate` also runs the administrator retry, and `--drop` drags a file onto the window with the real mouse once the PC has been idle for 45 seconds. The drop itself hasn't run yet: the PC was in use each time.

It needs Python with Playwright. Every folder it changes is a temporary one beside the exe.

## Comparison With the Current App

The SVGs come from the PC the comparison runs on and aren't kept here. It needs a folder holding `all.txt`, one SVG's full path per line.

1. `cargo run --release -p icon-picker-core --example compare -- svg <folder>/all.txt 256 <folder>/rust256`
2. `dotnet run -c Release --project comparison/current-app -- svg <folder>/all.txt 256 <folder>/skia256`
3. `python comparison/draw_with_edge.py <folder>/all.txt 256 <folder>/edge256`
4. `python comparison/compare.py <folder> 256`

Both programs also take `modules <list> <output>`, which writes a hash of every icon in the listed `.exe` and `.dll` files, so the two outputs can be compared as text.

A drawing counts as different from Edge's when more than 2% of its pixels match neither Edge's pixel nor anything between that pixel's neighbors.
