# Changelog

All notable changes to Icon Picker follow [Semantic Versioning](https://semver.org/) (`Major.Minor.Patch`). Day-to-day dev commits bump the patch version in `Directory.Build.props`, and user-facing release notes are curated here via the shared `/release` skill.

## 0.4.0 · 2026-12-21

### Features

- **Single and Batch Folder Icons** - Pick, preview, apply, and remove custom icons for individual folders or whole subfolder trees (with Deep Search, filters, and Retry as Admin).
- **My Icons Builder** - Recolor SVGs, set icons on custom backgrounds, organize saved icons, and reuse built-in Fluent UI icons across folders.
- **Exe Icon Patching** - Replace an executable's main icon with backup and restore support, signed-exe and anti-cheat warnings, and a Patched Apps tracker.
- **Portable Mode** - Switch cleanly between installed `%LocalAppData%` storage and a portable `Data` folder next to `IconPicker.exe`.
