//! The settings, the recent icons and moving the data folder. Everything happens in temporary folders.

mod common;

use std::fs::{self, File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{
    HIDDEN_SYSTEM, READ_ONLY, attributes, create_folder, icon_exe, icon_file, write_file,
};
use icon_picker_core::applying::IconTarget;
use icon_picker_core::batch::RowFilters;
use icon_picker_core::builder::{IconShape, IconStyle, MyIconsStore};
use icon_picker_core::folders::{FolderIconState, IconWritePlan, set_icon};
use icon_picker_core::icons::{extract_icon_file, render_folder_icon};
use icon_picker_core::launch::DataMoveRequest;
use icon_picker_core::patching::PatchedAppStore;
use icon_picker_core::storage::{
    AppSettings, AppTheme, BuiltIconCache, DataLocation, RECENT_ICON_CAPACITY, RecentIconStore,
    SettingsStore, WindowPlacement, move_data,
};

fn attrib(changes: &[&str], path: &Path) {
    let status = std::process::Command::new("attrib")
        .args(changes)
        .arg(path)
        .status();
    assert!(status.unwrap().success());
}

#[test]
fn settings_are_kept_in_the_winui_apps_format() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("Icon Picker");
    let mut store = SettingsStore::load(&folder).unwrap();
    assert_eq!(*store.current(), AppSettings::default());

    store
        .update(|settings| {
            settings.theme = AppTheme::Dark;
            settings.icon_target = IconTarget::Link;
            settings.window_placement = Some(WindowPlacement {
                width: 1680,
                is_maximized: true,
                ..WindowPlacement::default()
            });
        })
        .unwrap();

    let text = fs::read_to_string(folder.join("settings.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["Theme"], "Dark");
    assert_eq!(json["IconTarget"], "Link");
    assert_eq!(json["AppFolderIconPath"], serde_json::Value::Null);
    assert_eq!(json["WindowPlacement"]["IsMaximized"], true);
    let reloaded = SettingsStore::load(&folder).unwrap();
    assert_eq!(reloaded.current(), store.current());
    assert!(!folder.join("settings.json.tmp").exists());
}

/// A data folder with everything 0.4.0, the last WinUI version, kept in it, written the way it did.
#[test]
fn data_of_the_last_winui_version_is_read() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path();
    let settings = r##"{
  "Theme": "Dark",
  "IconTarget": "Link",
  "IncludeShortcuts": false,
  "Libraries": [
    "D:\\Games"
  ],
  "MyIconsListWidth": 480,
  "PickerPanelWidth": 560,
  "SingleModeColumnWidth": 400,
  "AppFolderIconPath": "D:\\Apps\\Icon Picker",
  "RecentColors": [
    "#C42B1C"
  ],
  "WindowPlacement": {
    "X": 1233,
    "Y": 500,
    "Width": 1680,
    "Height": 1170,
    "IsMaximized": false
  }
}"##;
    write_file(folder, "settings.json", settings.replace('\n', "\r\n"));
    let recipe = r##"{
  "Name": "Music",
  "SourceFileName": "source.svg",
  "BuiltInIconId": null,
  "BuiltInIconStyle": null,
  "Style": {
    "IconColor": null,
    "Shape": "Circle",
    "BackgroundColor": "#0078D4",
    "IconScale": 0.6,
    "FillShape": true,
    "FillZoom": 1,
    "OutlineColor": "#FFFFFF",
    "OutlineThickness": 0.02,
    "UsesBackgroundColor": true,
    "ClampedScale": 0.6,
    "ClampedFillZoom": 1,
    "ClampedOutlineThickness": 0.02,
    "FillsShape": true,
    "HasOutline": true
  },
  "Created": "2026-10-19T03:02:01.1234567+02:00",
  "LastUsed": "2026-12-20T10:11:12.7654321+01:00"
}"##;
    let vector = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><rect width="9" height="9"/></svg>"#;
    write_file(folder, r"My icons\0123456789abcdef\recipe.json", recipe);
    write_file(folder, r"My icons\0123456789abcdef\source.svg", vector);
    let icon = icon_file([255, 0, 0]);
    write_file(folder, r"My icons\0123456789abcdef\icon.ico", &icon);
    let recent = r#"[
  {
    "Id": "0123456789abcdef",
    "Name": "Game.exe",
    "SourcePath": "D:\\Games\\Game\\Game.exe",
    "LastUsed": "2026-12-20T10:11:12.7654321+01:00"
  }
]"#;
    write_file(folder, r"Recent icons\recent.json", recent);
    write_file(folder, r"Recent icons\0123456789abcdef.ico", &icon);
    let patched = r#"[
  {
    "Id": "fedcba987654",
    "ExePath": "D:\\Games\\Game\\Game.exe",
    "PatchedAt": "2026-12-20T10:11:12.7654321+01:00",
    "OriginalSize": 1000,
    "HasFullCopy": true,
    "WasSigned": true,
    "PatchedSize": 900,
    "PatchedWriteTime": "2026-12-20T09:11:12.7654321Z"
  }
]"#;
    write_file(folder, r"Patched apps\patched.json", patched);
    write_file(
        folder,
        r"Patched apps\fedcba987654\original-icon.json",
        "{}",
    );

    let store = SettingsStore::load(folder).unwrap();
    let expected = AppSettings {
        theme: AppTheme::Dark,
        icon_target: IconTarget::Link,
        include_shortcuts: false,
        libraries: vec![r"D:\Games".into()],
        my_icons_list_width: 480.0,
        picker_panel_width: 560.0,
        single_mode_column_width: 400.0,
        app_folder_icon_path: Some(r"D:\Apps\Icon Picker".into()),
        recent_colors: vec!["#C42B1C".into()],
        window_placement: Some(WindowPlacement {
            x: 1233,
            y: 500,
            width: 1680,
            height: 1170,
            is_maximized: false,
        }),
        ..AppSettings::default()
    };
    assert_eq!(*store.current(), expected);

    let (saved, damaged) = MyIconsStore::new(folder).list();
    assert!(damaged.is_empty());
    assert_eq!(saved[0].recipe.name, "Music");
    assert_eq!(saved[0].recipe.style.shape, IconShape::Circle);
    assert!(saved[0].recipe.style.fill_shape && saved[0].load_glyph_source().is_some());

    let recent = RecentIconStore::new(folder);
    assert_eq!(recent.list()[0].name, "Game.exe");
    assert_eq!(
        fs::read(recent.icon_path(&recent.list()[0].id)).unwrap(),
        icon
    );

    let patched = PatchedAppStore::new(folder).list();
    assert_eq!(patched[0].exe_path, Path::new(r"D:\Games\Game\Game.exe"));
    assert!(patched[0].has_full_copy && patched[0].was_signed);
    assert_eq!(
        (patched[0].original_size, patched[0].patched_size),
        (1000, 900)
    );
}

#[test]
fn older_settings_and_a_byte_order_mark_are_read() {
    let data = tempfile::tempdir().unwrap();
    let text = "\u{FEFF}{ \"Theme\": \"Light\", \"MyIconsListWidth\": 420, \"Retired\": 1 }";
    write_file(data.path(), "settings.json", text);

    let store = SettingsStore::load(data.path()).unwrap();

    let expected = AppSettings {
        theme: AppTheme::Light,
        my_icons_list_width: 420.0,
        ..AppSettings::default()
    };
    assert_eq!(*store.current(), expected);
}

#[test]
fn batch_filters_are_kept() {
    let data = tempfile::tempdir().unwrap();
    let filters = RowFilters {
        no_match: false,
        ..RowFilters::default()
    };
    let mut store = SettingsStore::load(data.path()).unwrap();
    store
        .update(|settings| settings.batch_filters = filters)
        .unwrap();
    let load = || SettingsStore::load(data.path()).unwrap();
    assert_eq!(load().current().batch_filters, filters);

    // A filter the file doesn't name is on.
    let text = r#"{ "BatchFilters": { "NoMatch": false } }"#;
    write_file(data.path(), "settings.json", text);
    assert_eq!(load().current().batch_filters, filters);
}

#[test]
fn default_icon_style_is_kept() {
    let data = tempfile::tempdir().unwrap();
    let style = IconStyle {
        shape: IconShape::Circle,
        icon_scale: 0.55,
        outline_thickness: 0.035,
        ..IconStyle::default()
    };
    let mut store = SettingsStore::load(data.path()).unwrap();
    assert_eq!(store.current().default_icon_style, None);
    store
        .update(|settings| settings.default_icon_style = Some(style.clone()))
        .unwrap();

    let store = SettingsStore::load(data.path()).unwrap();
    let saved = store.current().default_icon_style.clone().unwrap();
    assert!(saved.looks_like(&style));
}

#[test]
fn damaged_settings_are_kept_aside() {
    let data = tempfile::tempdir().unwrap();
    write_file(data.path(), "settings.json", "{ half");

    let store = SettingsStore::load(data.path()).unwrap();

    assert_eq!(*store.current(), AppSettings::default());
    let kept = fs::read_to_string(data.path().join("settings.json.bak")).unwrap();
    assert_eq!(kept, "{ half");
}

#[test]
fn library_is_listed_once_however_it_is_written() {
    let data = tempfile::tempdir().unwrap();
    let mut store = SettingsStore::load(data.path()).unwrap();

    store.add_library(Path::new(r"C:\Games\")).unwrap();
    store.add_library(Path::new(r"c:\games")).unwrap();

    assert_eq!(store.current().libraries, [PathBuf::from(r"C:\Games")]);
    assert!(store.is_library(Path::new(r"C:\GAMES\")));
    store.remove_library(Path::new(r"c:\Games\")).unwrap();
    assert!(store.current().libraries.is_empty());
}

#[test]
fn built_icons_go_after_a_day() {
    let data = tempfile::tempdir().unwrap();
    let cache = BuiltIconCache::new(data.path());
    let (old, new) = (cache.write(b"old").unwrap(), cache.write(b"new").unwrap());
    let two_days_ago = SystemTime::now() - Duration::from_hours(48);
    let file = OpenOptions::new().write(true).open(&old).unwrap();
    file.set_modified(two_days_ago).unwrap();
    drop(file);

    cache.delete_old_icons();

    assert!(!old.exists());
    assert_eq!(fs::read(new).unwrap(), b"new");
}

#[test]
fn recent_icons_drop_the_oldest_past_the_capacity() {
    let data = tempfile::tempdir().unwrap();
    let store = RecentIconStore::new(data.path());

    for index in 0..=RECENT_ICON_CAPACITY {
        let icon = icon_file([index as u8 * 20, 0, 0]);
        store.add(&icon, &format!("icon{index}.ico"), None).unwrap();
    }

    let icons = store.list();
    assert_eq!(icons.len(), RECENT_ICON_CAPACITY);
    assert_eq!(icons[0].name, format!("icon{RECENT_ICON_CAPACITY}.ico"));
    assert!(icons.iter().all(|icon| icon.name != "icon0.ico"));
}

#[test]
fn same_icon_from_another_file_is_listed_once_at_the_top() {
    let data = tempfile::tempdir().unwrap();
    let store = RecentIconStore::new(data.path());
    let icon = icon_file([255, 0, 0]);
    let first = Path::new(r"C:\Icons\first.ico");
    let same = Path::new(r"C:\Elsewhere\same.ico");
    store.add(&icon, "first.ico", Some(first)).unwrap();
    store.add(&icon_file([0, 0, 0]), "other.ico", None).unwrap();

    store.add(&icon, "same.ico", Some(same)).unwrap();

    let icons = store.list();
    assert_eq!(icons.len(), 2);
    assert_eq!(icons[0].name, "same.ico");
    assert_eq!(icons[0].source_path.as_deref(), Some(same));
    assert!(icons[1].is_built());
    // The copy, not the source, is what a recent icon gives.
    assert_eq!(fs::read(store.icon_path(&icons[0].id)).unwrap(), icon);
}

#[test]
fn removed_recent_icon_keeps_its_file_until_the_next_start() {
    let data = tempfile::tempdir().unwrap();
    let store = RecentIconStore::new(data.path());
    let removed = store
        .add(&icon_file([255, 0, 0]), "removed.ico", None)
        .unwrap();
    let kept = store.add(&icon_file([0, 0, 0]), "kept.ico", None).unwrap();

    store.remove(&removed.id).unwrap();

    assert_eq!(store.list(), std::slice::from_ref(&kept));
    // A removed icon may still be picked in the open folder.
    assert!(store.icon_path(&removed.id).is_file());
    store.delete_unlisted();
    assert!(!store.icon_path(&removed.id).exists());
    assert!(store.icon_path(&kept.id).is_file());
    assert_eq!(store.list(), [kept]);
}

#[test]
fn damaged_recent_list_starts_afresh() {
    let data = tempfile::tempdir().unwrap();
    let store = RecentIconStore::new(data.path());
    let list = data.path().join(r"Recent icons\recent.json");
    write_file(
        data.path(),
        r"Recent icons\recent.json",
        r#"[{"Id": "..\\..\\escape", "Name": "x"}, {"Id": 3"#,
    );
    assert!(store.list().is_empty());
    let icon = store
        .add(&icon_file([255, 0, 0]), "icon.ico", None)
        .unwrap();
    assert_eq!(store.list(), std::slice::from_ref(&icon));

    // An entry naming a file elsewhere is left out, and the others stay.
    let text = fs::read_to_string(&list).unwrap();
    let escaping = r#"[{"Id": "..\\..\\escape", "Name": "x"},"#;
    fs::write(&list, text.replacen('[', escaping, 1)).unwrap();
    assert_eq!(store.list(), [icon]);
}

#[test]
fn folder_shows_its_own_or_the_standard_icon() {
    let folder = tempfile::tempdir().unwrap();
    let draw = || {
        let state = FolderIconState::read(folder.path()).unwrap();
        render_folder_icon(&state, 64).unwrap()
    };

    let standard = draw();
    let icon = extract_icon_file(&icon_exe(), 0).unwrap();
    set_icon(folder.path(), &IconWritePlan::Copy(icon)).unwrap();

    assert_ne!(draw(), standard);
    fs::remove_file(folder.path().join("folder-icon.ico")).ok();
    let missing = FolderIconState {
        is_broken: true,
        ..FolderIconState::read(folder.path()).unwrap()
    };
    assert_eq!(render_folder_icon(&missing, 64).unwrap(), standard);
}

fn read(folder: &Path, relative_path: &str) -> String {
    fs::read_to_string(folder.join(relative_path)).unwrap()
}

fn folder_names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap().map(Result::unwrap);
    entries
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect()
}

/// A saved icon's folder: read-only, with a hidden, system desktop.ini.
fn create_icon_folder(folder: &Path, relative_path: &str) -> PathBuf {
    let icon_folder = create_folder(folder, relative_path);
    write_file(&icon_folder, "icon.ico", "icon");
    let ini = write_file(
        &icon_folder,
        "desktop.ini",
        "[.ShellClassInfo]\r\nIconResource=icon.ico,0\r\n",
    );
    attrib(&["+H", "+S"], &ini);
    attrib(&["+R"], &icon_folder);
    icon_folder
}

#[test]
fn everything_but_the_jobs_and_web_view_moves_into_a_missing_folder() {
    let root = tempfile::tempdir().unwrap();
    let app_data = create_folder(root.path(), "AppData");
    let app = create_folder(root.path(), "App");
    let (source, destination) = (app_data.join("Icon Picker"), app.join("Data"));
    write_file(&source, "settings.json", "{}");
    write_file(&source, "settings.json.tmp", "half");
    write_file(&source, r"My icons\abc\recipe.json", "recipe");
    write_file(&source, r"jobs\job.json", "job");
    write_file(&source, r"WebView\EBWebView\Local State", "cache");
    let read_only_icon = write_file(&source, r"My icons\abc\icon.ico", "icon");
    attrib(&["+R"], &read_only_icon);

    move_data(&source, &destination).unwrap();

    assert_eq!(read(&destination, "settings.json"), "{}");
    assert_eq!(read(&destination, r"My icons\abc\recipe.json"), "recipe");
    assert_eq!(read(&destination, r"My icons\abc\icon.ico"), "icon");
    assert!(!destination.join("jobs").exists());
    assert!(!destination.join("WebView").exists());
    assert!(!destination.join("settings.json.tmp").exists());
    // No leftovers under other names next to either folder.
    assert_eq!(folder_names(&app), ["Data"]);
    assert!(folder_names(&app_data).is_empty());
}

#[test]
fn moving_nothing_still_makes_the_destination() {
    // Turning portable on before the app saved anything still has to leave a Data folder behind.
    let root = tempfile::tempdir().unwrap();
    let destination = root.path().join("Data");

    move_data(&root.path().join("Missing"), &destination).unwrap();

    assert!(destination.is_dir());
}

#[test]
fn moving_into_an_existing_folder_merges_and_joins_the_error_logs() {
    let root = tempfile::tempdir().unwrap();
    let source = create_folder(root.path(), "Data");
    write_file(&source, "settings.json", "moved");
    write_file(&source, "error.log", "second\n");
    write_file(&source, r"My icons\new\recipe.json", "new");
    let destination = create_folder(root.path(), "Icon Picker");
    write_file(&destination, "settings.json", "old");
    write_file(&destination, "error.log", "first\n");
    write_file(&destination, r"My icons\kept\recipe.json", "kept");

    move_data(&source, &destination).unwrap();

    assert!(!source.exists());
    assert_eq!(read(&destination, "settings.json"), "moved");
    assert_eq!(read(&destination, "error.log"), "first\nsecond\n");
    assert_eq!(read(&destination, r"My icons\new\recipe.json"), "new");
    assert_eq!(read(&destination, r"My icons\kept\recipe.json"), "kept");
}

#[test]
fn moved_icon_folders_keep_their_own_icon() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("Data");
    create_icon_folder(&source, r"My icons\abc");
    let destination = root.path().join("Icon Picker");
    let icon_folder = create_icon_folder(&destination, r"My icons\abc");

    move_data(&source, &destination).unwrap();

    assert!(!source.exists());
    assert_ne!(attributes(&icon_folder) & READ_ONLY, 0);
    let ini_attributes = attributes(&icon_folder.join("desktop.ini"));
    assert_eq!(ini_attributes & HIDDEN_SYSTEM, HIDDEN_SYSTEM);

    // Into a missing folder, through the partial copy.
    let portable = root.path().join("Portable");
    move_data(&destination, &portable).unwrap();

    assert!(!destination.exists());
    assert_ne!(attributes(&portable.join(r"My icons\abc")) & READ_ONLY, 0);
}

fn lock(path: &Path) -> File {
    let mut options = OpenOptions::new();
    options.read(true).share_mode(0).open(path).unwrap()
}

#[test]
fn failed_move_leaves_the_source_and_no_destination() {
    let root = tempfile::tempdir().unwrap();
    let source = create_folder(root.path(), "Icon Picker");
    write_file(&source, r"My icons\abc\recipe.json", "recipe");
    let settings = write_file(&source, "settings.json", "{}");
    let destination = root.path().join("Data");

    let locked = lock(&settings);
    assert!(move_data(&source, &destination).is_err());
    drop(locked);

    assert_eq!(read(&source, "settings.json"), "{}");
    assert_eq!(read(&source, r"My icons\abc\recipe.json"), "recipe");
    // A half-made Data folder would switch the app to it.
    assert_eq!(folder_names(root.path()), ["Icon Picker"]);
}

#[test]
fn failed_move_into_an_existing_folder_keeps_the_source_whole() {
    let root = tempfile::tempdir().unwrap();
    let source = create_folder(root.path(), "Data");
    write_file(&source, r"My icons\abc\recipe.json", "recipe");
    let settings = write_file(&source, "settings.json", "moved");
    let destination = create_folder(root.path(), "Icon Picker");
    write_file(&destination, r"My icons\kept\recipe.json", "kept");

    let locked = lock(&settings);
    assert!(move_data(&source, &destination).is_err());
    drop(locked);
    assert_eq!(read(&source, r"My icons\abc\recipe.json"), "recipe");

    // Trying again finishes the move.
    move_data(&source, &destination).unwrap();
    assert!(!source.exists());
    assert_eq!(read(&destination, "settings.json"), "moved");
    assert_eq!(read(&destination, r"My icons\abc\recipe.json"), "recipe");
    assert_eq!(read(&destination, r"My icons\kept\recipe.json"), "kept");
}

#[test]
fn data_goes_portable_and_back_through_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let app_data = root.path().join(r"AppData\Icon Picker");
    let app = create_folder(root.path(), "App");
    write_file(&app_data, "settings.json", "{}");
    let mut exited = std::process::Command::new("cmd")
        .args(["/c", "exit"])
        .spawn()
        .unwrap();
    exited.wait().unwrap();
    let locate = || DataLocation::new(app_data.clone(), app.clone());
    let request = |to_portable| DataMoveRequest {
        to_portable,
        previous_process_id: exited.id(),
    };

    let location = locate();
    assert!(!location.is_portable() && location.can_be_portable());
    assert_eq!(location.folder(), app_data);
    assert_eq!(location.other_folder(), app.join("data"));
    // Trying it out leaves nothing behind.
    assert!(folder_names(&app).is_empty());

    location.move_for_restart(request(true)).unwrap();
    let location = locate();
    assert!(location.is_portable());
    assert_eq!(location.other_folder(), app_data);
    assert_eq!(read(&location.folder(), "settings.json"), "{}");
    assert!(!app_data.exists());
    assert_eq!(
        fuzen_launch::read_meta(&app)
            .unwrap()
            .unwrap()
            .data_location,
        Some(fuzen_launch::DataLocationKind::Local)
    );

    location.move_for_restart(request(false)).unwrap();
    let location = locate();
    assert_eq!(location.folder(), app_data);
    assert_eq!(read(&app_data, "settings.json"), "{}");
    assert_eq!(
        fuzen_launch::read_meta(&app)
            .unwrap()
            .unwrap()
            .data_location,
        Some(fuzen_launch::DataLocationKind::AppData)
    );
}
