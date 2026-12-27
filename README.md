# Icon Picker

Icon Picker gives Windows folders a proper icon. Point it at a game or app folder, and it ranks every icon it finds inside (exe icons, `.ico` files, pictures, SVGs, shortcuts), picks the best one, and sets it as the folder's icon. Point it at a folder full of games, such as a Steam library, and it does every subfolder at once.

It's a small Windows app, installed or portable, made with Rust and [Tauri](https://tauri.app).

![Batch mode on a folder of games: each game with its current icon and the one it would get, and every icon found in the selected game](DOCUMENTATION/Images/Batch.png)

## Features

- **Single** mode, for one folder: its current icon, the best icon found inside it, and every other candidate to choose from. Apply sets it; Remove Icon takes it off. The last icons you applied wait under Apply, to give another folder the same one.
- **Batch** mode, for every subfolder at once: one row per subfolder with its predicted icon, ticked when it has none yet. Apply sets them all, and a deep search finds game and app folders at any depth.
- **Ranking**: executables named like the folder first, sharp square icons before blurry or wide ones, and uninstallers, crash handlers, and redistributables left out.
- **My Icons**: build your own icons from Microsoft's Fluent icons, an SVG, a picture, or an exe icon, set on a square, circle, or Windows folder background in your own colors.
- **Drag and drop**: drag an exe, icon, picture, SVG, or shortcut from Explorer onto the icons or the builder to use it, or copy it (or its path) and press Ctrl+V.
- **Shortcuts**: a shortcut inside a folder provides the icon it shows, and a shortcut to a folder can get an icon of its own.
- **Copy or link**: icons are copied into the folder as `folder-icon.ico` by default, so they survive the folder moving or the drive letter changing.
- **Right-Click Entry** (optional): "Pick Folder Icon…" on folders and drives in Explorer.
- **Portable**: keep the app's settings and saved icons next to it, to carry it with its data.
- **Updates**: Settings → About looks for new versions and installs them, and What's New shows what changed.

The full list is in [FEATURES.md](FEATURES.md).

## Download

From [Releases](https://github.com/Fuzen777/IconPicker/releases), take one of these:

- **Installer**: `IconPicker-<version>-setup.exe` installs the app for your account, without administrator rights.
- **Portable**: extract `IconPicker-<version>-portable.zip` anywhere and run `IconPicker.exe` in the `Icon Picker` folder it holds.

Version 0.4.0 and earlier only have `IconPicker-<version>-win-x64.zip`, an older app without the installer.

The app isn't code-signed yet, so Windows SmartScreen may say "Windows protected your PC" the first time: choose **More info**, then **Run anyway**. For the zip, you can also right-click it, choose **Properties** and tick **Unblock** before extracting it.

To update by hand, close the app, then run the new installer, or extract the new zip to the same place, over the old `Icon Picker` folder. Settings and saved icons are kept, those of 0.4.0 too.

To remove an installed copy, uninstall it from Windows' Settings. For a portable one, turn off the right-click entry in Settings if you turned it on, then delete the folder. Settings and saved icons kept in `%LocalAppData%\Icon Picker` stay until you delete that folder.

### Requirements

- Windows 11, 64-bit (x64). Windows 10 version 2004 or later should work, but hasn't been tested.
- Microsoft Edge WebView2, which comes with Windows 11. The installer gets it when it's missing.

## Building From Source

You need Windows, [Rust](https://rustup.rs) with Visual Studio's C++ build tools, and [Node.js](https://nodejs.org). The app is in `icon-picker`, whose [README](icon-picker/README.md) lists every command. Run these there:

| Command | What it does |
| --- | --- |
| `npm install` | Gets the interface's packages |
| `npm run tauri dev` | Builds and starts the app |
| `..\Scripts\Check-App.cmd` | Checks formatting, lint and types, and runs the tests |
| `..\Scripts\Package-App.ps1 -OutputFolder <folder>` | Makes the installer and the portable zip, with PowerShell 7 |

A build of your own is called Icon Picker Development and keeps its data apart from the released app's.

[PROJECT.md](PROJECT.md) explains how the app came to be and why it works the way it does; [AGENTS.md](AGENTS.md) holds the conventions for working on it.

## License

Icon Picker is released under the [MIT License](LICENSE). It includes third-party components under their own licenses, listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
