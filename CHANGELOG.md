# Changelog

All notable changes to Icon Picker follow [Semantic Versioning](https://semver.org/) (`Major.Minor.Patch`). Day-to-day dev commits bump the patch version in `icon-picker`, and user-facing release notes are curated here via the shared `/release` skill.

## 0.6.0 - 2026-12-30

### Upgrading

- **Settings and Icons Are Kept** - Your libraries, saved icons and recent icons carry over from 0.4.0. <!-- icon: folder-check -->
- **Microsoft Edge WebView2 Is Now Needed** - Windows 11 comes with it, so there is normally nothing to install. <!-- icon: globe -->

### Features

- **Installer** - Install Icon Picker for your account, without administrator rights. The portable zip is still there. <!-- icon: package -->
- **In-App Updates** - Settings → About checks for new versions, downloads them and installs them. What's New then shows what changed. <!-- icon: refresh-cw -->
- **Exe Icons** - Patch Exe Icon writes the icon you picked into an app's own exe. Patched Apps restores the original, or puts yours back after an update. <!-- icon: app-window -->
- **Open Icon Files** - Tick .ico or .svg in Settings to open those files with Icon Picker, each as the start of a new icon in My Icons. <!-- icon: file-image -->
- **Default Icon Style** - Choose the shape, colors, outline and size new icons start with, in Settings or with Set as Default in the icon builder. <!-- icon: palette -->

### Improved

- **New Look** - The app is rebuilt, with its pages as tabs in the title bar and new light and dark themes. The Mica backdrop is gone. <!-- icon: sparkles -->
- **Smaller and Faster** - The portable copy takes about 15 MB instead of 262 MB, and large libraries open with much less work. <!-- icon: gauge -->
- **Folder Colors** - Give the folder shape any color and drag the icon anywhere on it. <!-- icon: folder-pen -->
- **Fill Shape and Outline** - A picture can fill its square, rounded square or circle, with a zoom of its own, and shapes can take an outline in any color. <!-- icon: shapes -->
- **Readable Icons** - The icon builder warns you when an icon hardly shows on its background, with Fix Icon and Fix Background to sort it out. <!-- icon: wand-sparkles -->
- **Icons That Would Vanish Stand Out** - The box behind an icon turns dark, light or gray when you couldn't see the icon's edge on it. <!-- icon: contrast -->
- **Batch Filters** - Your filters stay as you left them, and each shows how many folders it stands for. <!-- icon: list-filter -->
- **Theme and Icon Target** - Settings shows their choices side by side, so changing one takes a single click. <!-- icon: settings-2 -->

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
