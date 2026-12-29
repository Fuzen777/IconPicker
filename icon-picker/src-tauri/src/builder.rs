//! The commands behind My Icons and the builder. There are two builders: My Icons' own, and the one opened from a folder's icon
//! picker. A third one, without a glyph, is the look new icons start with, as Settings changes it.
//!
//! Each command that changes a builder gives it as it is afterwards. A builder is held only for a moment: files are read and
//! icons drawn away from it.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use icon_picker_core::builder::{
    BuilderChange, BuilderSnapshot, BuilderView, BuiltIcon, BuiltInIconStyle, BuiltOrigin,
    GlyphFile, GlyphSource, IconBuilder, IconStyle, SavedIcon, canvas_pixels, read_glyph,
    read_glyph_file, used_colors,
};
use icon_picker_core::icons::{Backdrops, SUPPORTED_EXTENSIONS};
use icon_picker_core::picker::PickerIcon;
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::shell;
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, WebviewWindow};
use ts_rs::TS;

use crate::data::AppData;
use crate::folder::{self, View};
use crate::in_background;
use crate::session::Session;

/// How many colors are kept to be used again.
const RECENT_COLOR_COUNT: usize = 8;

/// Which of the builders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum BuilderPlace {
    MyIcons,
    /// Opened from a folder's icon picker.
    Folder,
    /// The look new icons start with, in Settings.
    Defaults,
}

#[derive(Default)]
pub struct Builders {
    my_icons: Mutex<IconBuilder>,
    folder: Mutex<IconBuilder>,
    defaults: Mutex<IconBuilder>,
}

impl Builders {
    pub fn at(&self, place: BuilderPlace) -> MutexGuard<'_, IconBuilder> {
        let builder = match place {
            BuilderPlace::MyIcons => &self.my_icons,
            BuilderPlace::Folder => &self.folder,
            BuilderPlace::Defaults => &self.defaults,
        };
        // A change is made whole, so a panic elsewhere doesn't spoil the icon.
        builder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the module icon with this ID is in either builder, and what it is drawn from.
    pub fn module_icon(&self, id: u64) -> Option<PickerIcon> {
        let places = [BuilderPlace::MyIcons, BuilderPlace::Folder];
        let mut icons = places
            .into_iter()
            .filter_map(|place| self.at(place).module_icon(id).cloned());
        icons.next()
    }
}

fn view(app: &AppHandle, place: BuilderPlace) -> BuilderView {
    let data = app.state::<AppData>();
    let recent_colors = data.settings().current().recent_colors.clone();
    let builders = app.state::<Builders>();
    builders
        .at(place)
        .view(&data.built_in_icons, &recent_colors)
}

/// Runs a change of a builder away from the window's thread, and gives the builder as it is afterwards.
async fn change(
    app: AppHandle,
    place: BuilderPlace,
    work: impl FnOnce(&AppHandle) + Send + 'static,
) -> Result<BuilderView, String> {
    in_background(move || {
        work(&app);
        view(&app, place)
    })
    .await
}

#[tauri::command]
pub async fn builder(app: AppHandle, place: BuilderPlace) -> Result<BuilderView, String> {
    change(app, place, |_| ()).await
}

/// The look new icons start with, once one was chosen.
fn default_style(app: &AppHandle) -> Option<IconStyle> {
    let data = app.state::<AppData>();
    let settings = data.settings();
    settings.current().default_icon_style.clone()
}

/// Has new icons start with a look, or with the app's own when there is none.
fn save_default_style(app: &AppHandle, style: Option<IconStyle>) {
    let data = app.state::<AppData>();
    let saved = style.clone();
    let result = data
        .settings()
        .update(|settings| settings.default_icon_style = saved);
    if let Err(error) = result {
        data.log
            .write(&format!("The default icon style wasn't saved: {error}"));
    }
    let builders = app.state::<Builders>();
    for place in [
        BuilderPlace::MyIcons,
        BuilderPlace::Folder,
        BuilderPlace::Defaults,
    ] {
        builders.at(place).set_default_style(style.clone());
    }
}

/// Has new icons start with the look of the icon being built.
#[tauri::command]
pub async fn set_default_style(app: AppHandle, place: BuilderPlace) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        let style = app.state::<Builders>().at(place).style_as_default();
        save_default_style(app, Some(style));
    })
    .await
}

/// Has new icons start with the app's own looks again. Gives the default look's builder.
#[tauri::command]
pub async fn reset_default_style(app: AppHandle) -> Result<BuilderView, String> {
    let place = BuilderPlace::Defaults;
    change(app, place, move |app| {
        save_default_style(app, None);
        *app.state::<Builders>().at(place) = IconBuilder::of_default_style(None);
    })
    .await
}

/// Starts a new icon from nothing, or shows the default look as it is saved.
#[tauri::command]
pub async fn start_icon(app: AppHandle, place: BuilderPlace) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        let default = default_style(app);
        *app.state::<Builders>().at(place) = match place {
            BuilderPlace::Defaults => IconBuilder::of_default_style(default),
            BuilderPlace::MyIcons | BuilderPlace::Folder => IconBuilder::new(default),
        };
    })
    .await
}

#[tauri::command]
pub async fn change_builder(
    app: AppHandle,
    place: BuilderPlace,
    change: BuilderChange,
) -> Result<BuilderView, String> {
    self::change(app, place, move |app| {
        let builders = app.state::<Builders>();
        builders.at(place).change(change);
        if place == BuilderPlace::Defaults {
            let style = builders.at(place).edited_default_style();
            save_default_style(app, Some(style));
        }
    })
    .await
}

/// Takes a dropped or pasted file.
#[tauri::command]
pub async fn open_builder_file(
    app: AppHandle,
    place: BuilderPlace,
    file: PathBuf,
) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        let file = read_glyph_file(&file);
        app.state::<Builders>().at(place).take_file(file);
    })
    .await
}

/// Asks for a file with Windows' own window. `kind_name` is what that window calls the files it shows.
#[tauri::command]
pub async fn browse_for_glyph(
    app: AppHandle,
    window: WebviewWindow,
    place: BuilderPlace,
    kind_name: String,
) -> Result<BuilderView, String> {
    let dialog = FileDialog::new()
        .set_parent(&window)
        .add_filter(kind_name, &SUPPORTED_EXTENSIONS);
    change(app, place, move |app| {
        if let Some(file) = dialog.pick_file() {
            let file = read_glyph_file(&file);
            app.state::<Builders>().at(place).take_file(file);
        }
    })
    .await
}

#[tauri::command]
pub async fn pick_module_icon(
    app: AppHandle,
    place: BuilderPlace,
    icon: u64,
) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        let builders = app.state::<Builders>();
        let source = builders
            .at(place)
            .module_icon(icon)
            .map(|icon| icon.source().clone());
        if let Some(source) = source {
            let file = read_glyph(&source);
            builders.at(place).take_file(file);
        }
    })
    .await
}

#[tauri::command]
pub async fn leave_builder_module(
    app: AppHandle,
    place: BuilderPlace,
) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        app.state::<Builders>().at(place).leave_module();
    })
    .await
}

#[tauri::command]
pub async fn pick_built_in_icon(
    app: AppHandle,
    place: BuilderPlace,
    id: String,
    style: BuiltInIconStyle,
) -> Result<BuilderView, String> {
    change(app, place, move |app| {
        let library = &app.state::<AppData>().built_in_icons;
        let source = library.find(&id).and_then(|icon| {
            let svg = library.read_svg(&id, style)?;
            GlyphSource::from_built_in(icon, style, &svg)
        });
        if let Some(source) = source {
            app.state::<Builders>().at(place).take_built_in(source);
        }
    })
    .await
}

/// The large preview's pixels as they are now, for a glyph following the pointer, then the two bytes of what to show it on. Empty
/// when there is nothing to draw.
#[tauri::command]
pub async fn draw_quick_preview(app: AppHandle, place: BuilderPlace) -> Result<Response, String> {
    in_background(move || {
        let drawing = app.state::<Builders>().at(place).drawing();
        let preview = drawing.and_then(|drawing| drawing.draw_quick_preview());
        Response::new(preview.map_or_else(Vec::new, |preview| {
            let mut pixels = canvas_pixels(&preview);
            pixels.extend(Backdrops::of(&preview).to_bytes());
            pixels
        }))
    })
    .await
}

/// The pixels of every preview, one after the other, then what to show the large one on, for the look the page asks for. Empty when it changed since, and when there
/// is nothing to draw, which the builder then says.
#[tauri::command]
pub async fn draw_previews(
    app: AppHandle,
    place: BuilderPlace,
    look: u64,
) -> Result<Response, String> {
    in_background(move || {
        let builders = app.state::<Builders>();
        let is_wanted = || builders.at(place).look() == look;
        let drawing = builders.at(place).drawing();
        let Some(drawing) = drawing.filter(|drawing| drawing.look == look) else {
            return Response::new(Vec::new());
        };
        if builders.at(place).needs_measuring() {
            let content_aspect = drawing.measure_content_aspect();
            let mut builder = builders.at(place);
            builder.set_content_aspect(&drawing, content_aspect);
        }
        let Some(previews) = drawing.draw_previews(is_wanted) else {
            let mut builder = builders.at(place);
            if builder.look() == look {
                builder.report_nothing_to_draw();
            }
            return Response::new(Vec::new());
        };
        if drawing.is_filled() {
            // Draws the glyph for the highest zoom ahead of time, so the first wheel notch over the preview doesn't wait for it.
            thread::spawn(move || drawing.draw_quick_preview());
        }
        let mut pixels: Vec<u8> = previews.iter().flat_map(canvas_pixels).collect();
        pixels.extend(
            previews
                .first()
                .map(Backdrops::of)
                .unwrap_or_default()
                .to_bytes(),
        );
        Response::new(pixels)
    })
    .await
}

fn snapshot(app: &AppHandle, place: BuilderPlace) -> Option<(u64, BuilderSnapshot)> {
    let builders = app.state::<Builders>();
    let builder = builders.at(place);
    Some((builder.id(), builder.snapshot()?))
}

/// Draws the finished icon. Gives none when there is nothing to draw, which the builder then says.
fn build(app: &AppHandle, place: BuilderPlace, snapshot: &BuilderSnapshot) -> Option<BuiltIcon> {
    let icon = snapshot.build(&TaskProgress::default()).ok().flatten();
    if icon.is_none() {
        let builders = app.state::<Builders>();
        builders.at(place).report_nothing_to_draw();
    }
    icon
}

/// Saves the icon to My Icons, as a new one or over the one being edited. None when there is nothing to save.
fn save(
    app: &AppHandle,
    place: BuilderPlace,
) -> Result<Option<(BuilderSnapshot, SavedIcon)>, String> {
    let Some((builder, snapshot)) = snapshot(app, place) else {
        return Ok(None);
    };
    let Some(icon) = build(app, place, &snapshot) else {
        return Ok(None);
    };
    let data = app.state::<AppData>();
    let (source, style, name) = (&snapshot.source, snapshot.style(), &snapshot.name);
    let mut store = data.my_icons.store();
    // One deleted since is saved again, as a new icon.
    let edited = snapshot.edited_icon.as_ref();
    let saved = match edited.filter(|edited| store.find(&edited.id).is_some()) {
        Some(edited) => store.update(edited, source, style, name, &icon),
        None => store.save(source, style, name, &icon),
    };
    let saved = saved.map_err(|error| error.to_string())?;
    drop(store);
    remember_colors(app, &snapshot);
    let builders = app.state::<Builders>();
    let mut builder = Some(builders.at(place)).filter(|own| own.id() == builder);
    if let Some(builder) = &mut builder {
        builder.finish_save(&snapshot, saved.clone());
    }
    drop(builder);
    Ok(Some((snapshot, saved)))
}

/// The colors of an icon that was saved or used come first among the recent ones.
fn remember_colors(app: &AppHandle, snapshot: &BuilderSnapshot) {
    let mut colors = used_colors(snapshot.style());
    let data = app.state::<AppData>();
    let mut settings = data.settings();
    colors.extend(settings.current().recent_colors.iter().cloned());
    let mut kept: Vec<String> = Vec::new();
    for color in colors {
        if kept.len() < RECENT_COLOR_COUNT
            && !kept.iter().any(|own| own.eq_ignore_ascii_case(&color))
        {
            kept.push(color);
        }
    }
    if let Err(error) = settings.update(|settings| settings.recent_colors = kept) {
        data.log
            .write(&format!("The recent colors weren't saved: {error}"));
    }
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SavedIconView {
    pub id: String,
    pub name: String,
    /// Addresses its picture. Another one once the icon looks different.
    #[ts(type = "number")]
    pub picture: u64,
}

/// The saved icons, most recently used first.
#[tauri::command]
pub async fn my_icons(app: AppHandle) -> Result<Vec<SavedIconView>, String> {
    in_background(move || {
        let my_icons = &app.state::<AppData>().my_icons;
        let (icons, _) = my_icons.store().list();
        let views = icons.into_iter().map(|icon| SavedIconView {
            picture: my_icons.picture_of(&icon),
            id: icon.id,
            name: icon.recipe.name,
        });
        views.collect()
    })
    .await
}

/// Saves the icon in My Icons' builder. Gives its ID, or none when it can't be drawn.
#[tauri::command]
pub async fn save_icon(app: AppHandle) -> Result<Option<String>, String> {
    in_background(move || {
        let saved = save(&app, BuilderPlace::MyIcons)?;
        Ok(saved.map(|(_, saved)| saved.id))
    })
    .await?
}

/// Runs an action on a saved icon. Fails when it isn't there any more.
async fn with_saved_icon<T: Send + 'static>(
    app: AppHandle,
    id: String,
    action: impl FnOnce(&AppHandle, SavedIcon) -> std::io::Result<T> + Send + 'static,
) -> Result<T, String> {
    in_background(move || {
        let saved = app.state::<AppData>().my_icons.store().find(&id);
        let saved = saved.ok_or_else(|| "The saved icon isn't there any more.".to_owned())?;
        action(&app, saved).map_err(|error| error.to_string())
    })
    .await?
}

/// Opens a saved icon in My Icons' builder.
#[tauri::command]
pub async fn edit_saved_icon(app: AppHandle, id: String) -> Result<BuilderView, String> {
    with_saved_icon(app, id, |app, saved| {
        let mut builder = IconBuilder::edit(saved);
        builder.set_default_style(default_style(app));
        *app.state::<Builders>().at(BuilderPlace::MyIcons) = builder;
        Ok(view(app, BuilderPlace::MyIcons))
    })
    .await
}

/// Gives the copy's ID.
#[tauri::command]
pub async fn duplicate_saved_icon(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<String, String> {
    with_saved_icon(app, id, move |app, saved| {
        let data = app.state::<AppData>();
        let copy = data.my_icons.store().duplicate(&saved, &name)?;
        Ok(copy.id)
    })
    .await
}

#[tauri::command]
pub async fn rename_saved_icon(app: AppHandle, id: String, name: String) -> Result<(), String> {
    with_saved_icon(app, id, move |app, saved| {
        let data = app.state::<AppData>();
        let renamed = data.my_icons.store().rename(&saved, &name)?;
        let builders = app.state::<Builders>();
        builders.at(BuilderPlace::MyIcons).follow_rename(&renamed);
        Ok(())
    })
    .await
}

/// Deletes a saved icon, and starts a new one when it was being edited.
#[tauri::command]
pub async fn delete_saved_icon(app: AppHandle, id: String) -> Result<(), String> {
    with_saved_icon(app, id, |app, saved| {
        let data = app.state::<AppData>();
        data.my_icons.store().delete(&saved)?;
        let default = default_style(app);
        let builders = app.state::<Builders>();
        let mut builder = builders.at(BuilderPlace::MyIcons);
        if builder.edited_icon_id() == Some(&saved.id) {
            *builder = IconBuilder::new(default);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn open_saved_icon_folder(app: AppHandle, id: String) -> Result<(), String> {
    with_saved_icon(app, id, |_, saved| shell::open_folder(&saved.folder)).await
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CopiedPart {
    /// Its picture and its .ico.
    Icon,
    IconPath,
    FolderPath,
}

#[tauri::command]
pub async fn copy_saved_icon(app: AppHandle, id: String, part: CopiedPart) -> Result<(), String> {
    with_saved_icon(app, id, move |_, saved| match part {
        CopiedPart::Icon => {
            let preview = std::fs::read(saved.preview_path())?;
            shell::copy_picture_and_file(preview, &saved.icon_path())
        }
        CopiedPart::IconPath => shell::copy_text(&saved.icon_path().to_string_lossy()),
        CopiedPart::FolderPath => shell::copy_text(&saved.folder.to_string_lossy()),
    })
    .await
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct BuiltInIconView {
    pub id: String,
    pub name: String,
}

/// The built-in icons matching a search, the best first, or all of them by name.
#[tauri::command]
pub async fn find_built_in_icons(
    app: AppHandle,
    query: String,
    style: BuiltInIconStyle,
) -> Result<Vec<BuiltInIconView>, String> {
    in_background(move || {
        let library = &app.state::<AppData>().built_in_icons;
        let found = library.search(&query, style).into_iter();
        let views = found.map(|icon| BuiltInIconView {
            id: icon.id.clone(),
            name: icon.name.clone(),
        });
        views.collect()
    })
    .await
}

/// Starts the folder's builder on an SVG from Browse.
pub fn open_from_folder(app: &AppHandle, glyph: GlyphFile) -> BuilderView {
    let mut builder = IconBuilder::new(default_style(app));
    builder.take_file(glyph);
    *app.state::<Builders>().at(BuilderPlace::Folder) = builder;
    view(app, BuilderPlace::Folder)
}

/// Opens a picker's chosen icon in the folder's builder: a built one as it was, anything else on a background. Gives none when it
/// can't be read, which the picker then says.
#[tauri::command]
pub async fn customize_icon(app: AppHandle, picker: u64) -> Result<Option<BuilderView>, String> {
    in_background(move || {
        let session = app.state::<Session>();
        let icon = session.chosen_icon(picker)?;
        let builder = if let Some(origin) = &icon.built {
            let store = app.state::<AppData>();
            let saved = origin.saved_icon.as_ref();
            let saved = saved.and_then(|id| store.my_icons.store().find(id));
            let mut builder = IconBuilder::reopen(origin, saved);
            builder.set_default_style(default_style(&app));
            builder
        } else if let GlyphFile::Glyph(source) = read_glyph(icon.source()) {
            let source = GlyphSource {
                name: icon.name_without_extension(),
                ..source
            };
            IconBuilder::customize(source, default_style(&app))
        } else {
            session.change_picker(picker, |picker| {
                picker.add_files(vec![(icon.source().path.clone(), Vec::new())])
            });
            folder::publish(&app);
            return None;
        };
        *app.state::<Builders>().at(BuilderPlace::Folder) = builder;
        Some(view(&app, BuilderPlace::Folder))
    })
    .await
}

/// Picks the icon in the folder's builder, saving it to My Icons first when asked. Gives none when it can't be drawn, which the
/// builder then says.
#[tauri::command]
pub async fn use_built_icon(app: AppHandle, picker: u64, saves: bool) -> View {
    in_background(move || {
        let place = BuilderPlace::Folder;
        let data = app.state::<AppData>();
        let (icon_file, origin) = if saves {
            let Some((snapshot, saved)) = save(&app, place)? else {
                return Ok(None);
            };
            let icon_file = std::fs::read(saved.icon_path()).map_err(|error| error.to_string())?;
            (icon_file, snapshot.origin(Some(saved.id)))
        } else {
            let Some((_, snapshot)) = snapshot(&app, place) else {
                return Ok(None);
            };
            let Some(icon) = build(&app, place, &snapshot) else {
                return Ok(None);
            };
            remember_colors(&app, &snapshot);
            (icon.icon_file, snapshot.origin(None))
        };
        pick_built_icon(&app, &data, picker, &icon_file, origin)
    })
    .await?
}

/// Picks a saved icon as it is, which moves it to the top of My Icons.
#[tauri::command]
pub async fn use_saved_icon(app: AppHandle, picker: u64, id: String) -> View {
    in_background(move || {
        let data = app.state::<AppData>();
        let saved = data.my_icons.store().find(&id);
        let saved = saved.ok_or_else(|| "The saved icon isn't there any more.".to_owned())?;
        let icon_file = std::fs::read(saved.icon_path()).map_err(|error| error.to_string())?;
        if let Err(error) = data.my_icons.store().mark_used(&saved) {
            data.log
                .write(&format!("A saved icon's last use wasn't noted: {error}"));
        }
        pick_built_icon(
            &app,
            &data,
            picker,
            &icon_file,
            BuiltOrigin::of_saved(&saved),
        )
    })
    .await?
}

/// Picks a copy of a finished icon, so saving the icon again later doesn't change what was picked.
fn pick_built_icon(
    app: &AppHandle,
    data: &AppData,
    picker: u64,
    icon_file: &[u8],
    origin: BuiltOrigin,
) -> View {
    let path = data.built_icons.write(icon_file);
    let icon = PickerIcon::from_built(path.map_err(|error| error.to_string())?, origin);
    let session = app.state::<Session>();
    session.change_picker(picker, |picker| picker.pick_from_elsewhere(icon));
    Ok(folder::view(app))
}
