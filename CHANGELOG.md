# Changelog

All notable changes to Icon Picker follow [Semantic Versioning](https://semver.org/) (`Major.Minor.Patch`). Day-to-day dev commits bump the patch version in `icon-picker`, and user-facing release notes are curated here via the shared `/release` skill.

## 0.5.0 · 2026-12-26

### Upgrading

- **Settings and Icons Are Kept** - Libraries, saved icons, recent icons and patched apps carry over from 0.4.0.
- **Microsoft Edge WebView2 Is Now Needed** - It comes with Windows 11, so there is normally nothing to install.

### Features

- **What's New** - Shows once after an update what changed. Settings lists the changes of every version, and can stop it from opening by itself.
- **Installer** - Icon Picker can be installed for your account without administrator rights. The portable zip is still there.

### Improved

- **New Look** - Pages are tabs in the title bar, and the window has a new light and dark theme. The Mica backdrop is gone.
- **Faster Libraries** - Opening a large library takes much less work from the processor.
- **Smaller App** - The portable copy takes about 15 MB instead of 262 MB.
- **Icon Builder** - The color panel has a field for hex codes, and the sliders show their values.
- **Patched Apps** - An app stays in the list when reapplying its icon fails, and a Forget that fails says why.

## 0.4.0 · 2026-12-21

### Features

- **Single and Batch Folder Icons** - Pick, preview, apply, and remove custom icons for individual folders or whole subfolder trees (with Deep Search, filters, and Retry as Admin).
- **My Icons Builder** - Recolor SVGs, set icons on custom backgrounds, organize saved icons, and reuse built-in Fluent UI icons across folders.
- **Exe Icon Patching** - Replace an executable's main icon with backup and restore support, signed-exe and anti-cheat warnings, and a Patched Apps tracker.
- **Portable Mode** - Switch cleanly between installed `%LocalAppData%` storage and a portable `Data` folder next to `IconPicker.exe`.
