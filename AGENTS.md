---
type: Agent Instructions
title: AGENTS
---

## Introduction

- Icon Picker is a Windows app (Rust, Tauri 2, React) that gives folders a custom icon picked from the icons and images inside them, one folder at a time or for every subfolder at once.
- It grew out of the PowerShell script `Set Folder Icons.ps1` (removed since) and stays compatible with the icons that script wrote. [PROJECT.md](./PROJECT.md) holds the original spec and its decisions.
- Versions up to 0.4.0 were a C# and WinUI 3 app, removed in December 2026 (Koma ICON-016). Its code is in git's history, up to the tag `v0.4.0`. The app must keep reading that version's data and replacing a copy of it.

## Rules

- All UI text lives in `icon-picker/src/strings.ts`, in English. Never hard-code UI text. The one text outside it is `failure.rs`'s, for when the app can't start.
- UI labels use Title Case: buttons, toggles, chips, navigation and mode names, headings, dialog titles and buttons, placeholders and short names. Minor words (a, an, the, and, or, of, to, in, on, for, with, as, at, by, from) stay lowercase unless first or last, and hyphenated words take both capitals (Built-In Icons). Sentences, status texts ("Icon set") and generated names stay in sentence case.
- `icon-picker/core` has no UI dependency and never depends on Tauri. Scanning, ranking, conversion and file writing go there, with tests; the app only presents and orchestrates.
- Keep the on-disk format compatible with the script: a copied icon is `folder-icon.ico` (hidden, system) referenced as `IconResource=folder-icon.ico,0`.
- Meta files (docs, scripts) go at the project root. `icon-picker/` holds the app and its tests.
- After implementing a feature, update [FEATURES](./FEATURES.md).
- The look is settled in [DESIGN](./DESIGN.md): read it before touching the UI.

## Layout


| Path | Contents |
| --- | --- |
| `icon-picker/core` | UI-free logic: command line, rules, detection, candidates, icons, desktop.ini, applying, settings |
| `icon-picker/src-tauri` | The window, its commands, starting and restarting, the installer's hooks |
| `icon-picker/src` | The interface, in React and TypeScript |
| `icon-picker/assets` | The built-in icons and their license, built into the program |
| `icon-picker/smoke` | Tests that drive the real window and the packages |
| `Scripts` | Check and packaging scripts, and the one that makes the built-in icons |
| `tests/Make-TestLibrary.ps1` | Builds a throwaway game library covering each case the app handles, for the smoke tests and for trying it by hand |

## Building and Testing


| Script | What it does |
| --- | --- |
| `Scripts\Check-App.cmd` | Checks formatting, lint and types, and runs the Rust and UI tests. Run it before every commit. Passed or not, it then runs `Prune-Build.ps1` and keeps the checks' exit code. |
| `Scripts\Prune-Build.ps1` | Deletes old builds of our own crates from the build folder (copied from Tsundoku's). `-WhatIf` only lists. The daily Cap Build Folders task runs it too. |
| `Scripts\Package-App.ps1 -OutputFolder <folder>` | Makes the release's installer and portable zip, with a `.sha256` of each. Publishes nothing. Needs PowerShell 7. |
| `Scripts\Icon Picker - Build-Portable.cmd` | Publishes the app to the portable copy in use on this PC, through the workspace's `Publish-Portable.ps1` |
| `tests\Make-TestLibrary.ps1` | Builds the test library in `%TEMP%\IconPicker\test-library` (or `-Path`) |
| `Scripts\Build-FluentIconLibrary.ps1` | Rebuilds the built-in icons (`icon-picker\assets\FluentIcons.zip` and its license) from Microsoft's Fluent UI System Icons; downloads the npm package and the repository's metadata files |

- The other commands, and the tests that drive the real window, are in [icon-picker's README](./icon-picker/README.md).
- Build output goes to `icon-picker\target` unless a git-ignored `.cargo\config.toml` at the root says otherwise. On this PC it sets `D:\Dev\icon-picker\target`, since the project sits in Google Drive, which would sync the output and lock files mid-build.
- Releases: Hybrid workflow via the shared `/release` skill and `.release.json` — normal dev commits bump the version in `icon-picker/package.json`, `package-lock.json`, `Cargo.toml` and `Cargo.lock` without editing `CHANGELOG.md` or tagging. Running `/release` curates `CHANGELOG.md`, bumps the release version, tags `vX.Y.Z`, and optionally runs `Scripts\Icon Picker - Build-Portable.cmd` (`--build`) or triggers `.github/workflows/release.yml` via `workflow_dispatch` (`--publish`, pairing the version's `CHANGELOG.md` section above `.github/release-notes.md`). Running the workflow manually with no tag builds the files without publishing. Code signing comes later: [Code Signing](DOCUMENTATION/Specs/Code%20Signing.md).
- User-facing release notes live in root [CHANGELOG.md](./CHANGELOG.md) (maintained via Koma and `/release`; GitHub Releases pair the version's section above `.github/release-notes.md`).
- The project is its own git repository, public at [https://github.com/Fuzen777/IconPicker](https://github.com/Fuzen777/IconPicker); the Coding monorepo it sits in ignores this folder. Commits use the GitHub noreply address set in this repository's git config, so no personal email is published. `README.md` and the other files GitHub shows stay standard GFM, without Obsidian admonitions.

## Technical Notes

- **Data folder**: `%LocalAppData%\Icon Picker`, or a `data` folder next to `IconPicker.exe` when the copy is portable. `DataLocation` decides it once at startup, from the copy's `.meta.json` or else from the folder's presence; the setting restarts the app, and the new copy moves the data before anything reads it, once the old one has exited. In it: `settings.json`, the elevated helper's `jobs` (never moved), `error.log`, saved icons in `My icons\<id>\`, built icons not saved in `Built\` (deleted after a day), the patched exes' records and backups in `Patched apps\`, and the recent icons in `Recent icons\` (`recent.json` and one `.ico` per icon, named after its hash; files dropped from the list are deleted at the next start, so an icon still picked can be applied).
- Every SVG goes through `SvgFile` (which removes anything that reaches outside the file) and `render_svg` (which turns off resvg's own loading); never hand resvg a file directly. See [SVG Rendering](DOCUMENTATION/Docs/SVG%20Rendering.md).
- The command line is read raw (`core/src/launch.rs`): the standard rules split `"D:\"` wrongly, which breaks drive paths.
- The right-click entry is written under `HKCU\Software\Classes\{Directory,Directory\Background,Drive}\shell\IconPicker` and points at whichever copy turned it on. Icon Picker Dev has an entry of its own, `IconPickerDev`, off until turned on in its settings.
- Exe icon patching (`core/src/patching`) rewrites only the first icon group (the one Explorer shows), giving the new images numbers no other icon uses so a restore can give the originals back their own. It works on a copy beside the exe, signature cut off first, since a changed file's signature is broken anyway, then swaps it in. It refuses exes with data after their sections, which Windows' resource editor drops: that breaks single-file .NET apps and games packed into their exe. An exe counts as changed by an update when its size or last write time differs from right after the patch.
- **Icon Picker Dev is a separate app** (`io.github.fuzen777.icon-picker.dev`). The product's name names the data folder, the window and the right-click entry, so Dev uses `%LocalAppData%\Icon Picker Dev` and never touches the daily app's. Every debug build is Dev, and so is an optimized one compiled with `FUZEN_CHANNEL=dev`. Ask `IS_DEV_BUILD`, never `debug_assertions`. `Scripts\Dev.cmd` runs it with live reload, and `Scripts\Icon Picker Dev - Build-Portable.cmd` builds it into `D:\Dev\Apps\Icon Picker Dev`.
- The web view's own files go in the data folder's `WebView`. They are never moved: the restart that moves the data deletes them first, waiting for the previous window's web view to let go of them.
- `src-tauri/src/lib.rs` starts in this order: an elevated copy does its one job and exits; the restart that moves data moves it; the single-instance plugin hands a second launch over; then the window is made, hidden, and the page shows it once drawn (`show_window`, or after 4 seconds if the page never does).
- A second launch leaves its folder or file in `RequestedPath` and emits `path-requested`. The page takes it with `take_requested_path`, once at start and at each event, so one asked for while the page loads isn't lost.
- `src/api.ts` is the only UI file that calls Tauri.
- Dialogs go through `useDialogs` in `App.tsx`, one at a time. While one is open, the rest of the window is `inert`, except the window buttons.
- The open folder belongs to `Session` (`session.rs`), not to the page: another page leaves its search running and its picks as they were. Every command in `folder.rs` gives the whole folder as it is afterwards (`FolderView`), and work that goes on by itself sends it with `folder-changed`. Answers and events can cross, so each view has a growing `version` and the page keeps the highest.
- `IconPicker` (`core/src/picker.rs`) and `IconPickerPanel.tsx` know nothing of the mode they are in: `Batch` (`core/src/batch.rs`) gives each row a picker of its own, and a row goes by its picker's ID. The page names icons and pickers by ID, never by path. An ID is never used twice, not even after a restart, since the web view keeps the pictures it drew by their ID.
- Batch's ticks, filters and what Apply or Remove act on are decided in `batch.rs`, never in the page. The page gets only the rows shown. Remove acts on the rows ticked when its question was asked, not on those a search ticked meanwhile.
- `RowList.tsx` draws only the rows near the view, so a row that isn't on screen isn't in the document. `api.ts` sends select, tick and filter commands one after the other: quick key presses could otherwise arrive in the wrong order.
- Each `IconBuilder` (`core/src/builder/icon_builder.rs`) lives in the app, not in the page: `builder.rs` holds one for My Icons and one for the open folder, besides the default look's. The page sends one change at a time (`builderQueue.ts`, which joins a drag's waiting ones) and gets the whole builder back.
- The look new icons start with is `default_icon_style` in the settings, none until chosen. Settings changes it through a third `IconBuilder` (`BuilderPlace::Defaults`), which never has a glyph; `save_default_style` tells the other two.
- `core/src/builder/readability.rs` decides whether a glyph shows on its background and picks the shades that make it. It looks at a small drawing of the glyph (`GlyphSource::tones`), made once as a file is read, away from the builder's lock.
- `core/src/icons/backdrop.rs` picks what an icon is shown on, from its outer edge, for both themes at once. The builder's previews carry it as two bytes after their pixels, a box of its own asks for it (`icon_backdrops`), and in lists the app draws the plate into the picture itself, at `/<id>/<size>/<theme>`. The colors it measures against are also in `index.css`: change both.
- A folder's color and the glyph's place on it are fields of their own in `IconStyle`, empty in icons saved before them, which so keep their look. The place is kept as it was dragged and only drawn within the icon, so a glyph made larger then smaller goes back where it was.
- The builder's previews are raw pixels put on canvases. While the pointer drags or zooms, only the large one is drawn (`draw_quick_preview`); all are drawn again once it rests.
- `TileList.tsx` draws every grid of icons, and only the rows near the view. The element that scrolls it must have `data-scroller`.
- The UI isn't formatted with Prettier's defaults: two spaces, no semicolons, and lines up to 120 characters.
- Exe icons: `core/src/patching/changes.rs` makes each change whole (save the original, patch, record), and `src-tauri/src/exes.rs` runs one at a time, through the elevated copy when Windows refuses. After one, the pictures drawn from that exe get new IDs (`redraw`). When applying again fails, the app keeps the record.
- Never test patching on an exe in its own place, only on copies in a temporary folder.
- The right-click entry (`core/src/shell/right_click_entry.rs`) goes under the key `ICON_PICKER_CLASSES_KEY` names, when set. Tests always set it. A terminal inside a packaged app has a private copy of the registry, so the smoke tests read and write it through WMI.
- The .ico and .svg file types (`core/src/shell/file_types.rs`) go through `fuzen-launch`'s file associations, in the same test key when it is set. The engine always writes an icon's path in quotes and with an index, so `UserRegistry` turns it into the bare `%1` that has each .ico show itself.
- `core/src/copy_kind.rs` tells an installed copy (`uninstall.exe` beside it, known to Windows) from a portable one (`.meta.json`), and clears away the WinUI app a copy replaced. Updates go through the workspace's shared `tauri-plugin-fuzen-updater`.
- A 0.x version is published as a normal release, not a pre-release: GitHub's latest release skips those, and the updater reads it.
- `windows/hooks.nsh` keeps the installer out of the data folder and has the app take its right-click entry and file types away when it is uninstalled. `smoke/packages.py` tests it all with a product of its own.

<!-- koma:start -->
## Issue Tracking (Koma)

- Prefer the `koma` MCP server when connected (`koma_prime` and `koma_ready_tasks`), and fall back to the CLI (`koma prime` or `koma ready --json`) otherwise.
- Log implementation notes as agent comments (`koma_update_task` with `comment`, or `koma_add_comment` with `author_type: "agent"`) instead of overwriting descriptions.
- Structure agent comments for quick scanning: lead with a plain-English `> [!abstract] TL;DR` callout (1–2 sentences, no file paths or code symbols), follow with short plain-English bullets, tuck file paths, symbols and commands inside a collapsed `> [!note]- Technical Details` callout, and end with a single-line status strip (`> [!tip] **Now:** ...` for ready/done, `> [!info] **Now:** ...` for review, `> [!warning] **Now:** ...` for blocked/partial). Preserve `**Pass**` and `**Deferred**` first-line headings when applicable.
- Sign comments and check runs with your model name, not your harness name (`Gemini`, not `Antigravity`). Include the version only if your system prompt or environment states it (`Claude Opus 5.6`); otherwise use the family name alone (`Claude`). Never guess a version.
- Record your reasoning effort with each comment (`comment_reasoning_effort` on `koma_update_task`, `reasoning_effort` on `koma_add_comment`) only when your environment or system prompt states it. In Claude Code, run `echo $CLAUDE_EFFORT` in the Bash tool (the `koma` CLI reads it by itself there). Leave it out when unknown; never guess.
- Move verified work into `review` unless `AGENTS.md` asks to move directly to `done`.
- Change tasks, comments, checks, and releases only through Koma (MCP or CLI); `koma.db` is the sole source of truth (never create or edit legacy `.tasks/` files).
- Before committing, check all staged files (code, docs, and attachments) for secrets and identifying information (local user paths such as `C:\Users\<name>\...`, emails, real names, private URLs) and replace with repo-relative paths or placeholders.
- **Track all work in Koma**, including work outside /koma-grill and /koma-work. Before you change any files, search for an existing task and use it. If there is none and the work is clear enough to start, create the task without asking. If it isn't clear enough, create it in Triage with what is known, then ask only for what's missing. Creating a task is not approval to write code. Questions and read-only lookups don't need a task.
- **Choose where to ask grill questions.** Once /koma-grill or /koma-cycle has ordered its queue, count the questions for the whole queue. If there are 1 to 3 and each is quick to answer, ask them in chat as cards. Otherwise, read the koma-grill-page skill and put them all on one Fuzen-Lab page. If I ask for the page or the chat, that always wins.
- **Check the title of every task you grill.** If an agent couldn't tell what the task is about from the title alone, rewrite it. Name the feature and the change or problem, in one short line. If the old title held details the new one drops, keep them in the description. Report each rename as "old title → new title".
<!-- koma:end -->
