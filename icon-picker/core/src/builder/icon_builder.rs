//! The icon being built: its glyph, its look and its name, and what each change made in the builder does to them. My Icons and
//! the builder opened from a folder share it.
//!
//! Whoever holds a builder reads files and draws away from it, with what `read_glyph_file`, `drawing` and `snapshot` give.

use std::path::Path;
use std::sync::Arc;

use resvg::tiny_skia::Pixmap;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::built_in::BuiltInLibrary;
use super::cache::GlyphRenderCache;
use super::composer::{
    BuiltIcon, build_icon, compose_icon, compose_quick_preview, measure_content_aspect,
    shape_side_share,
};
use super::glyph::{Glyph, GlyphSource};
use super::my_icons::SavedIcon;
use super::readability::Ink;
use super::style::{
    IconShape, IconStyle, MAXIMUM_FILL_ZOOM, MAXIMUM_OUTLINE_THICKNESS, MAXIMUM_SCALE,
    MINIMUM_FILL_ZOOM, StartingLook,
};
use crate::icons::{IconSource, IconSourceKind};
use crate::picker::{IconView, PickerIcon, next_id};
use crate::progress::{Cancelled, TaskProgress};
use crate::search::{IconCandidate, inspect_file};

/// The previews' sizes, in pixels: the large one, then those on light and dark.
pub const PREVIEW_SIZES: [u32; 4] = [256, 48, 32, 16];

/// The color a glyph is given first, and a built-in icon's.
const FIRST_ICON_COLOR: &str = "#FFFFFF";

/// What a wheel notch adds to the icon's size or its zoom, and to the outline, in percent.
const SIZE_STEP: f64 = 5.0;
const OUTLINE_STEP: f64 = 0.5;

/// For a glyph whose file has no name either.
const DEFAULT_NAME: &str = "My icon";

/// What a built icon was made from, so its tile shows its name and Customize opens it again as it was.
#[derive(Clone)]
pub struct BuiltOrigin {
    /// None when a saved icon's copy of its source can't be read.
    pub source: Option<GlyphSource>,
    pub style: IconStyle,
    pub name: String,
    /// Its ID in My Icons, or none when it wasn't saved.
    pub saved_icon: Option<String>,
}

impl BuiltOrigin {
    pub fn of_saved(saved: &SavedIcon) -> Self {
        Self {
            source: saved.load_glyph_source(),
            style: saved.recipe.style.clone(),
            name: saved.recipe.name.clone(),
            saved_icon: Some(saved.id.clone()),
        }
    }
}

/// What a file gives the builder.
pub enum GlyphFile {
    Glyph(GlyphSource),
    /// An .exe or .dll holding several icons, to pick one from.
    Module {
        name: String,
        icons: Vec<IconCandidate>,
    },
    Problem(BuilderProblem),
}

/// Reads any file an icon can come from. A shortcut gives the icon it shows.
pub fn read_glyph_file(path: &Path) -> GlyphFile {
    if let Some(kind) = IconSourceKind::of_file(path)
        && kind != IconSourceKind::Module
    {
        return read_glyph(&IconSource::new(path.to_path_buf(), kind));
    }
    let mut icons = inspect_file(path, path.parent().unwrap_or(path));
    match icons.len() {
        0 => GlyphFile::Problem(BuilderProblem::NoIcon {
            file: file_name(path),
        }),
        1 => read_glyph(&icons.remove(0).source),
        _ => GlyphFile::Module {
            name: file_name(path),
            icons,
        },
    }
}

/// Reads one icon, such as the one picked among an executable's.
pub fn read_glyph(source: &IconSource) -> GlyphFile {
    match GlyphSource::from_file(source) {
        Some(glyph) => {
            // Looked at here, away from the builder, since a large picture takes a moment.
            glyph.tones();
            GlyphFile::Glyph(glyph)
        }
        None => GlyphFile::Problem(BuilderProblem::UnreadableFile {
            file: file_name(&source.path),
        }),
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Why there is no icon to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase", tag = "type")]
#[ts(export)]
pub enum BuilderProblem {
    NoIcon {
        file: String,
    },
    UnreadableFile {
        file: String,
    },
    /// The copy of its source that a saved icon keeps.
    UnreadableSource,
    /// The file draws nothing: a template left uncolored, a sprite sheet.
    NothingToDraw,
}

/// One thing done in the builder. Sizes, zooms and thicknesses are in percent, colors are #RRGGBB, and `steps` are wheel
/// notches, up being positive.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
#[ts(export)]
pub enum BuilderChange {
    Name {
        name: String,
    },
    Recolor {
        is_on: bool,
    },
    IconColor {
        color: String,
    },
    Shape {
        shape: IconShape,
    },
    BackgroundColor {
        color: String,
    },
    /// None gives back Windows' yellow.
    FolderColor {
        color: Option<String>,
    },
    /// Gives the background the nearest shade the glyph shows on.
    FixBackground,
    /// Gives a glyph that takes a color one that shows on its background.
    FixIcon,
    FillShape {
        is_on: bool,
    },
    IconSize {
        percent: f64,
    },
    FillZoom {
        percent: f64,
    },
    /// Moves the icon's size, or the zoom of one covering its shape.
    NudgeSize {
        steps: i32,
    },
    /// Back to the shape's natural size, or to just covering the shape.
    ResetSize,
    /// Zooms a glyph covering its shape around a point, given from the shape's center as shares of its side.
    ZoomAt {
        steps: i32,
        x: f64,
        y: f64,
    },
    /// Moves a glyph covering its shape or on a folder, by shares of the shape's side.
    Pan {
        x: f64,
        y: f64,
    },
    /// Puts a glyph that was moved back in its place.
    Center,
    Outline {
        percent: f64,
    },
    NudgeOutline {
        steps: i32,
    },
    ResetOutline,
    OutlineColor {
        color: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct BuilderView {
    /// Another one for each icon started or opened.
    #[ts(type = "number")]
    pub id: u64,
    /// Another one each time the icon looks different, so its previews are due.
    #[ts(type = "number")]
    pub look: u64,
    /// What the glyph is called where it comes from. None without a glyph.
    pub source: Option<String>,
    /// The ID of the saved icon being edited, or none for a new one.
    pub edited_icon: Option<String>,
    pub name: String,
    pub can_recolor: bool,
    /// An SVG drawn in several colors, which it keeps.
    pub has_several_colors: bool,
    pub is_recolored: bool,
    pub icon_color: String,
    pub shape: IconShape,
    /// The shape has a color, an outline and can be covered by the glyph.
    pub uses_background_color: bool,
    pub background_color: String,
    pub folder_color: String,
    /// The folder isn't Windows' yellow.
    pub is_folder_colored: bool,
    /// The glyph can hardly be seen on its background.
    pub hardly_shows: bool,
    /// It hardly shows, and another color would mend that.
    pub can_fix_icon: bool,
    /// The glyph can be moved over the preview.
    pub can_move: bool,
    pub is_fill_shape: bool,
    /// The glyph covers its shape, so it has a zoom instead of a size.
    pub is_filled: bool,
    pub icon_size: f64,
    pub minimum_icon_size: f64,
    pub fill_zoom: f64,
    pub outline: f64,
    pub outline_color: String,
    /// New icons start with this very look, chosen as the default.
    pub is_default_style: bool,
    pub problem: Option<BuilderProblem>,
    /// Changed since it was opened or saved.
    pub is_dirty: bool,
    /// The icons of an .exe or .dll, to pick one from.
    pub module: Option<ModuleView>,
    /// The last colors used, newest first.
    pub recent_colors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ModuleView {
    pub name: String,
    pub icons: Vec<IconView>,
}

struct Module {
    name: String,
    icons: Vec<PickerIcon>,
}

pub struct IconBuilder {
    id: u64,
    look: u64,
    source: Option<GlyphSource>,
    edited_icon: Option<SavedIcon>,
    name: String,
    /// Typed, or a saved icon's: another glyph doesn't replace it.
    is_name_chosen: bool,
    is_recolored: bool,
    /// Kept while the glyph isn't recolored.
    icon_color: String,
    /// A built-in icon's color that nobody chose, so it follows the folder's.
    is_icon_color_automatic: bool,
    /// The rest of the look. `icon_color` stays empty here.
    style: IconStyle,
    /// Changed by hand, so another shape doesn't bring its natural size.
    is_scale_chosen: bool,
    /// The proportions of the glyph's visible part, once measured, which bound how far it can be moved.
    content_aspect: Option<f64>,
    /// The glyph's renders, so moving it only places it again.
    cache: Arc<GlyphRenderCache>,
    problem: Option<BuilderProblem>,
    is_dirty: bool,
    module: Option<Module>,
    /// The look new icons start with, once one was chosen. Until then it depends on what they are made from.
    default_style: Option<IconStyle>,
}

impl Default for IconBuilder {
    /// A new icon, starting from nothing.
    fn default() -> Self {
        let id = next_id();
        Self {
            id,
            look: id,
            source: None,
            edited_icon: None,
            name: String::new(),
            is_name_chosen: false,
            is_recolored: false,
            icon_color: FIRST_ICON_COLOR.to_owned(),
            is_icon_color_automatic: false,
            style: IconStyle::default(),
            is_scale_chosen: false,
            content_aspect: None,
            cache: Arc::default(),
            problem: None,
            is_dirty: false,
            module: None,
            default_style: None,
        }
    }
}

impl IconBuilder {
    /// A new icon, starting from nothing with the look chosen as the default.
    pub fn new(default_style: Option<IconStyle>) -> Self {
        let mut builder = Self::default();
        if let Some(style) = &default_style {
            builder.load(None, style, None);
        }
        builder.default_style = default_style;
        builder
    }

    /// The default look itself, to change it. It never gets a glyph.
    pub fn of_default_style(default_style: Option<IconStyle>) -> Self {
        let mut builder = Self::default();
        let first = || IconStyle::starting(StartingLook::Customized);
        builder.load(None, &default_style.clone().unwrap_or_else(first), None);
        builder.default_style = default_style;
        builder
    }

    /// Another look was chosen as the default. The icon being built stays as it is.
    pub fn set_default_style(&mut self, default_style: Option<IconStyle>) {
        self.default_style = default_style;
    }

    /// The look as set in `of_default_style`, where a glyph's color not set is automatic.
    pub fn edited_default_style(&self) -> IconStyle {
        IconStyle {
            icon_color: self.is_recolored.then(|| self.icon_color.clone()),
            ..self.style.clone()
        }
    }

    /// The icon's look, as new icons would start with. Its color is automatic when it is what that would give, and stays as it
    /// was chosen when this glyph has none to tell.
    pub fn style_as_default(&self) -> IconStyle {
        let style = self.current_style().centered();
        let default = self.default_style.as_ref();
        let default_color = default.and_then(|default| default.icon_color.clone());
        let icon_color = if self.can_recolor() {
            let automatic = style.automatic_icon_color();
            let is_chosen =
                |color: &String| default_color.as_ref() == Some(color) || *color != automatic;
            style.icon_color.clone().filter(is_chosen)
        } else {
            default_color
        };
        IconStyle {
            icon_color,
            ..style
        }
    }

    /// How a new icon looks at first.
    fn starting_style(&self, look: StartingLook) -> IconStyle {
        let Some(style) = self.default_style.clone() else {
            return IconStyle::starting(look);
        };
        let automatic = (look == StartingLook::BuiltIn).then(|| style.automatic_icon_color());
        IconStyle {
            icon_color: style.icon_color.clone().or(automatic),
            ..style
        }
    }

    /// Opens a saved icon to edit it.
    pub fn edit(saved: SavedIcon) -> Self {
        Self::reopen(&BuiltOrigin::of_saved(&saved), Some(saved))
    }

    /// Opens a built icon as it was. `edited_icon` is the one it was saved as, while that is still there.
    pub fn reopen(origin: &BuiltOrigin, edited_icon: Option<SavedIcon>) -> Self {
        let mut builder = Self {
            edited_icon,
            ..Self::default()
        };
        let source = origin.source.clone();
        let is_readable = source.is_some();
        builder.load(source, &origin.style, Some(&origin.name));
        if !is_readable {
            builder.problem = Some(BuilderProblem::UnreadableSource);
        }
        // As it was saved. One that wasn't has yet to be.
        builder.is_dirty = is_readable && builder.edited_icon.is_none();
        builder
    }

    /// Opens a picked icon to put it on a background.
    pub fn customize(source: GlyphSource, default_style: Option<IconStyle>) -> Self {
        let mut builder = Self::new(default_style);
        let style = builder.starting_style(StartingLook::Customized);
        builder.load(Some(source), &style, None);
        builder.start_readable();
        builder
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn edited_icon_id(&self) -> Option<&String> {
        self.edited_icon.as_ref().map(|icon| &icon.id)
    }

    pub fn look(&self) -> u64 {
        self.look
    }

    /// Takes what a file gave. Another glyph keeps the look and the name chosen so far.
    pub fn take_file(&mut self, file: GlyphFile) {
        self.module = None;
        match file {
            GlyphFile::Glyph(source) => {
                let is_new = self.source.is_none() && self.edited_icon.is_none();
                let style = if is_new {
                    self.starting_style(StartingLook::File)
                } else {
                    self.centered_style()
                };
                self.load(Some(source), &style, None);
                if is_new {
                    self.start_readable();
                }
            }
            GlyphFile::Module { name, icons } => {
                let icons = icons.into_iter().map(PickerIcon::new).collect();
                self.module = Some(Module { name, icons });
            }
            GlyphFile::Problem(problem) => self.problem = Some(problem),
        }
    }

    /// Takes a built-in icon. One replacing another keeps the look chosen so far, and so does one replacing any glyph once new
    /// icons all start alike.
    pub fn take_built_in(&mut self, source: GlyphSource) {
        self.module = None;
        let has_chosen_look =
            self.edited_icon.is_some() || (self.default_style.is_some() && self.source.is_some());
        let had_built_in = self
            .source
            .as_ref()
            .is_some_and(|source| source.built_in.is_some());
        let keeps_look = had_built_in || has_chosen_look;
        let style = if keeps_look {
            let style = self.centered_style();
            IconStyle {
                icon_color: style
                    .icon_color
                    .clone()
                    .or_else(|| Some(style.automatic_icon_color())),
                ..style
            }
        } else {
            self.starting_style(StartingLook::BuiltIn)
        };
        self.load(Some(source), &style, None);
        if !keeps_look {
            self.start_readable();
        }
    }

    /// Goes back from an executable's icons to the settings.
    pub fn leave_module(&mut self) {
        self.module = None;
    }

    pub fn module_icon(&self, id: u64) -> Option<&PickerIcon> {
        let mut icons = self.module.iter().flat_map(|module| &module.icons);
        icons.find(|icon| icon.id == id)
    }

    /// Has a new icon start on a background it shows on.
    fn start_readable(&mut self) {
        if self.hardly_shows() {
            self.fix_background();
        }
    }

    /// The color behind the glyph and what the glyph is drawn with, where both can be seen.
    fn ground_and_ink(&self) -> Option<(&str, Ink<'_>)> {
        let source = self.source.as_ref()?;
        let ground = self.style.ground_color()?;
        if self.is_recolored && self.can_recolor() {
            return Some((ground, Ink::Color(&self.icon_color)));
        }
        let tones = source.tones();
        // One without holes that covers its shape leaves nothing of the background.
        let is_covered = self.style.fills_shape() && tones.is_opaque();
        (!is_covered).then_some((ground, Ink::Own(tones)))
    }

    fn hardly_shows(&self) -> bool {
        self.ground_and_ink()
            .is_some_and(|(ground, ink)| ink.hardly_shows_on(ground))
    }

    fn fix_background(&mut self) {
        let fixed = self
            .ground_and_ink()
            .map(|(ground, ink)| ink.readable_ground(ground));
        if let Some(color) = fixed {
            self.style = self.style.clone().with_ground_color(color);
        }
    }

    fn fix_icon(&mut self) {
        let fixed = self
            .ground_and_ink()
            .filter(|_| self.can_recolor())
            .map(|(ground, ink)| ink.readable_color(ground));
        if let Some(color) = fixed {
            self.icon_color = color;
            self.is_recolored = true;
            self.is_icon_color_automatic = false;
        }
    }

    /// The look with a glyph covering its shape back in the middle.
    fn centered_style(&self) -> IconStyle {
        self.current_style().centered()
    }

    fn load(&mut self, source: Option<GlyphSource>, style: &IconStyle, name: Option<&str>) {
        self.cache = Arc::default();
        self.content_aspect = None;
        self.problem = None;
        self.is_recolored = style.icon_color.is_some();
        let icon_color = style.icon_color.as_deref().unwrap_or(FIRST_ICON_COLOR);
        self.icon_color = readable_color(icon_color);
        self.style = IconStyle {
            icon_color: None,
            background_color: readable_color(&style.background_color),
            folder_color: style.folder_color.as_deref().and_then(parse_hex_color),
            icon_scale: style.clamped_scale(),
            fill_zoom: style.clamped_fill_zoom(),
            outline_color: readable_color(&style.outline_color),
            outline_thickness: style.clamped_outline_thickness(),
            ..style.clone()
        };
        let is_built_in = source
            .as_ref()
            .is_some_and(|source| source.built_in.is_some());
        self.is_icon_color_automatic = is_built_in
            && self.is_recolored
            && self.icon_color == self.style.automatic_icon_color();
        self.is_scale_chosen = (self.style.icon_scale - style.shape.default_scale()).abs() > 0.001;
        if let Some(name) = name {
            name.clone_into(&mut self.name);
            self.is_name_chosen = !name.is_empty();
        } else if !self.is_name_chosen {
            self.name = source
                .as_ref()
                .map(|source| source.name.clone())
                .unwrap_or_default();
        }
        self.is_dirty = source.is_some();
        self.source = source;
        self.look = next_id();
    }

    fn can_recolor(&self) -> bool {
        let glyph = self.source.as_ref().map(|source| &source.glyph);
        glyph.is_some_and(|glyph| glyph.can_recolor())
    }

    pub fn current_style(&self) -> IconStyle {
        let is_recolored = self.is_recolored && self.can_recolor();
        IconStyle {
            icon_color: is_recolored.then(|| self.icon_color.clone()),
            ..self.style.clone()
        }
    }

    pub fn change(&mut self, change: BuilderChange) {
        let look = |builder: &Self| {
            let Self {
                is_recolored,
                icon_color,
                style,
                ..
            } = builder;
            (*is_recolored, icon_color.clone(), style.clone())
        };
        let (old_look, old_name) = (look(self), self.name.clone());
        self.make(change);
        let is_new_look = look(self) != old_look;
        if is_new_look {
            self.look = next_id();
            self.problem = None;
        }
        if is_new_look || self.name != old_name {
            // Without an icon there is nothing to lose.
            self.is_dirty = self.source.is_some();
        }
    }

    fn make(&mut self, change: BuilderChange) {
        let style = &mut self.style;
        match change {
            BuilderChange::Name { name } => {
                self.name = name;
                self.is_name_chosen = true;
            }
            BuilderChange::Recolor { is_on } => self.is_recolored = is_on,
            BuilderChange::IconColor { color } => {
                set_color(&mut self.icon_color, &color);
                self.is_icon_color_automatic = false;
            }
            BuilderChange::BackgroundColor { color } => {
                set_color(&mut style.background_color, &color);
            }
            BuilderChange::OutlineColor { color } => set_color(&mut style.outline_color, &color),
            BuilderChange::Shape { shape } => {
                let involves_folder = [style.shape, shape].contains(&IconShape::Folder);
                style.shape = shape;
                if !self.is_scale_chosen {
                    style.icon_scale = shape.default_scale();
                }
                style.icon_scale = style.clamped_scale();
                if involves_folder {
                    self.follow_folder_color();
                }
            }
            BuilderChange::FolderColor { color } => {
                style.folder_color = match color {
                    Some(color) => parse_hex_color(&color).or(style.folder_color.take()),
                    None => None,
                };
                self.follow_folder_color();
            }
            BuilderChange::FixBackground => self.fix_background(),
            BuilderChange::FixIcon => self.fix_icon(),
            BuilderChange::FillShape { is_on } => style.fill_shape = is_on,
            BuilderChange::IconSize { percent } => self.set_icon_size(percent),
            BuilderChange::FillZoom { percent } => self.set_fill_zoom(percent),
            BuilderChange::NudgeSize { steps } if style.fills_shape() => {
                let percent = nudged(style.fill_zoom, steps);
                self.set_fill_zoom(percent);
            }
            BuilderChange::NudgeSize { steps } => {
                let percent = nudged(style.icon_scale, steps);
                self.set_icon_size(percent);
            }
            BuilderChange::ResetSize if style.fills_shape() => self.set_fill_zoom(100.0),
            BuilderChange::ResetSize => {
                style.icon_scale = style.shape.default_scale();
                self.is_scale_chosen = false;
            }
            BuilderChange::ZoomAt { steps, x, y } if style.fills_shape() => {
                let zoom = nudged(style.fill_zoom, steps) / 100.0;
                let zoom = zoom.clamp(MINIMUM_FILL_ZOOM, MAXIMUM_FILL_ZOOM);
                if zoom != style.fill_zoom && x.is_finite() && y.is_finite() {
                    *style = style
                        .clone()
                        .zoom_fill_at(zoom, (x, y), self.content_aspect);
                }
            }
            BuilderChange::Pan { x, y }
                if style.fills_shape() && x.is_finite() && y.is_finite() =>
            {
                style.fill_offset_x += x;
                style.fill_offset_y += y;
                self.keep_fill_offset_inside();
            }
            BuilderChange::Pan { x, y }
                if style.shape == IconShape::Folder && x.is_finite() && y.is_finite() =>
            {
                let share = shape_side_share(PREVIEW_SIZES[0]);
                // From where it is drawn, or a drag the other way would first have to make up for what was cut off.
                let mut moved = style.clone().with_clamped_folder_offset();
                moved.folder_offset_x += x * share;
                moved.folder_offset_y += y * share;
                *style = moved.with_clamped_folder_offset();
            }
            BuilderChange::ZoomAt { .. } | BuilderChange::Pan { .. } => {}
            BuilderChange::Center if style.shape == IconShape::Folder => {
                (style.folder_offset_x, style.folder_offset_y) = (0.0, 0.0);
            }
            BuilderChange::Center => {
                (style.fill_offset_x, style.fill_offset_y) = (0.0, 0.0);
            }
            BuilderChange::Outline { percent } => set_outline(style, percent),
            BuilderChange::NudgeOutline { steps } => {
                let notches = (style.outline_thickness * 100.0 / OUTLINE_STEP).round();
                set_outline(style, (notches + f64::from(steps)) * OUTLINE_STEP);
            }
            BuilderChange::ResetOutline => set_outline(style, 0.0),
        }
    }

    /// Gives a glyph whose color nobody chose the shade that goes with the folder, or the usual color off it.
    fn follow_folder_color(&mut self) {
        if self.is_icon_color_automatic {
            self.icon_color = self.style.automatic_icon_color();
        }
    }

    fn set_icon_size(&mut self, percent: f64) {
        let scale = in_range(percent, self.style.shape.minimum_scale(), MAXIMUM_SCALE);
        if scale != self.style.icon_scale {
            self.style.icon_scale = scale;
            self.is_scale_chosen = true;
        }
    }

    fn set_fill_zoom(&mut self, percent: f64) {
        self.style.fill_zoom = in_range(percent, MINIMUM_FILL_ZOOM, MAXIMUM_FILL_ZOOM);
        // Zooming out leaves less room to move.
        self.keep_fill_offset_inside();
    }

    fn keep_fill_offset_inside(&mut self) {
        if let Some(aspect) = self.content_aspect {
            self.style = self.style.clone().with_clamped_fill_offset(aspect);
        }
    }

    /// What a preview is drawn from. None without a glyph.
    pub fn drawing(&self) -> Option<BuilderDrawing> {
        let source = self.source.as_ref()?;
        Some(BuilderDrawing {
            look: self.look,
            glyph: Arc::clone(&source.glyph),
            style: self.current_style(),
            cache: Arc::clone(&self.cache),
        })
    }

    /// Whether the glyph's proportions are still to be measured, for one covering its shape.
    pub fn needs_measuring(&self) -> bool {
        self.content_aspect.is_none() && self.style.fills_shape()
    }

    /// Takes the proportions a drawing measured, unless the glyph was replaced since.
    pub fn set_content_aspect(&mut self, drawing: &BuilderDrawing, content_aspect: Option<f64>) {
        if Arc::ptr_eq(&drawing.cache, &self.cache) {
            self.content_aspect = content_aspect;
        }
    }

    /// The icon as it is now, to build it. None without a glyph.
    pub fn snapshot(&self) -> Option<BuilderSnapshot> {
        let source = self.source.clone()?;
        let names = [self.name.trim(), &source.name, DEFAULT_NAME];
        let name = names.iter().find(|name| !name.is_empty())?.to_string();
        Some(BuilderSnapshot {
            drawing: self.drawing()?,
            source,
            name,
            edited_icon: self.edited_icon.clone(),
        })
    }

    /// The icon couldn't be built.
    pub fn report_nothing_to_draw(&mut self) {
        self.problem = Some(BuilderProblem::NothingToDraw);
    }

    /// The icon was saved as it was in `snapshot`, and can have changed since.
    pub fn finish_save(&mut self, snapshot: &BuilderSnapshot, saved: SavedIcon) {
        self.is_dirty = self.snapshot().is_none_or(|current| {
            current.drawing.look != snapshot.drawing.look || current.name != snapshot.name
        });
        self.edited_icon = Some(saved);
    }

    /// The saved icon being edited was renamed in the list: the builder follows, unless another name was typed since.
    pub fn follow_rename(&mut self, renamed: &SavedIcon) {
        let Some(edited) = self.edited_icon.as_mut().filter(|own| own.id == renamed.id) else {
            return;
        };
        let has_old_name = self.name.trim() == edited.recipe.name;
        *edited = renamed.clone();
        if has_old_name || self.name.trim().is_empty() {
            self.name.clone_from(&renamed.recipe.name);
        }
    }

    pub fn view(&self, library: &BuiltInLibrary, recent_colors: &[String]) -> BuilderView {
        let style = &self.style;
        // A built-in icon goes by its own name, even in a saved icon renamed since.
        let source_name = |source: &GlyphSource| {
            let built_in = source
                .built_in
                .as_ref()
                .and_then(|(id, _)| library.find(id));
            built_in.map_or_else(|| source.name.clone(), |icon| icon.name.clone())
        };
        let is_vector = self
            .source
            .as_ref()
            .is_some_and(|source| source.glyph.is_vector());
        let hardly_shows = self.hardly_shows();
        BuilderView {
            id: self.id,
            look: self.look,
            source: self.source.as_ref().map(source_name),
            edited_icon: self.edited_icon.as_ref().map(|icon| icon.id.clone()),
            name: self.name.clone(),
            can_recolor: self.can_recolor(),
            has_several_colors: is_vector && !self.can_recolor(),
            is_recolored: self.is_recolored,
            icon_color: self.icon_color.clone(),
            shape: style.shape,
            uses_background_color: style.shape.uses_background_color(),
            background_color: style.background_color.clone(),
            folder_color: style.shown_folder_color().to_owned(),
            is_folder_colored: style.folder_color.is_some(),
            hardly_shows,
            can_fix_icon: hardly_shows && self.can_recolor(),
            can_move: style.fills_shape() || style.shape == IconShape::Folder,
            is_fill_shape: style.fill_shape,
            is_filled: style.fills_shape(),
            icon_size: to_percent(style.icon_scale),
            minimum_icon_size: to_percent(style.shape.minimum_scale()),
            fill_zoom: to_percent(style.fill_zoom),
            outline: to_percent(style.outline_thickness),
            outline_color: style.outline_color.clone(),
            is_default_style: self
                .default_style
                .as_ref()
                .is_some_and(|default| default.looks_like(&self.style_as_default())),
            problem: self.problem.clone(),
            is_dirty: self.is_dirty,
            module: self.module.as_ref().map(|module| ModuleView {
                name: module.name.clone(),
                icons: module.icons.iter().map(PickerIcon::view).collect(),
            }),
            recent_colors: recent_colors.to_vec(),
        }
    }
}

/// The colors a style shows, to join the recent ones.
pub fn used_colors(style: &IconStyle) -> Vec<String> {
    let background = style
        .shape
        .uses_background_color()
        .then(|| style.background_color.clone())
        .or_else(|| {
            let folder_color = style.folder_color.clone();
            folder_color.filter(|_| style.shape == IconShape::Folder)
        });
    let outline = style.has_outline().then(|| style.outline_color.clone());
    let colors = [background, style.icon_color.clone(), outline];
    colors.into_iter().flatten().collect()
}

/// The icon as it was at one moment, to draw it away from the builder.
pub struct BuilderDrawing {
    pub look: u64,
    glyph: Arc<dyn Glyph>,
    style: IconStyle,
    cache: Arc<GlyphRenderCache>,
}

impl BuilderDrawing {
    /// The large preview, for a glyph following the pointer.
    pub fn draw_quick_preview(&self) -> Option<Pixmap> {
        compose_quick_preview(&self.glyph, &self.style, PREVIEW_SIZES[0], &self.cache)
    }

    /// Every preview, in the order of `PREVIEW_SIZES`. None when there is nothing to draw, or once `is_wanted` says no.
    pub fn draw_previews(&self, is_wanted: impl Fn() -> bool) -> Option<Vec<Pixmap>> {
        if self.draws_nothing() {
            return None;
        }
        let draw = |size| {
            is_wanted()
                .then(|| compose_icon(&self.glyph, &self.style, size, Some(&self.cache)))
                .flatten()
        };
        PREVIEW_SIZES.into_iter().map(draw).collect()
    }

    /// Whether the glyph covers its shape, and so can be moved and zoomed over the preview.
    pub fn is_filled(&self) -> bool {
        self.style.fills_shape()
    }

    pub fn measure_content_aspect(&self) -> Option<f64> {
        measure_content_aspect(&self.glyph, Some(&self.cache))
    }

    fn draws_nothing(&self) -> bool {
        let color = self.style.icon_color.as_deref();
        match color.and_then(|color| self.glyph.recolored(color)) {
            Some(recolored) => recolored.draws_nothing(),
            None => self.glyph.draws_nothing(),
        }
    }
}

/// What saving or using the icon works from: the builder can change meanwhile.
pub struct BuilderSnapshot {
    pub source: GlyphSource,
    pub name: String,
    pub edited_icon: Option<SavedIcon>,
    drawing: BuilderDrawing,
}

impl BuilderSnapshot {
    pub fn style(&self) -> &IconStyle {
        &self.drawing.style
    }

    /// The finished icon, or none when there is nothing to draw.
    pub fn build(&self, progress: &TaskProgress) -> Result<Option<BuiltIcon>, Cancelled> {
        if self.drawing.draws_nothing() {
            return Ok(None);
        }
        let BuilderDrawing {
            glyph,
            style,
            cache,
            ..
        } = &self.drawing;
        build_icon(glyph, style, Some(cache), progress)
    }

    /// What Customize opens the icon with later.
    pub fn origin(&self, saved_icon: Option<String>) -> BuiltOrigin {
        BuiltOrigin {
            source: Some(self.source.clone()),
            style: self.style().clone(),
            name: self.name.clone(),
            saved_icon,
        }
    }
}

/// A picture's pixels as a web page's canvas takes them: red, green, blue and alpha, not premultiplied.
pub fn canvas_pixels(picture: &Pixmap) -> Vec<u8> {
    let pixels = picture.pixels().iter().flat_map(|pixel| {
        let color = pixel.demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    pixels.collect()
}

fn set_outline(style: &mut IconStyle, percent: f64) {
    style.outline_thickness = in_range(percent, 0.0, MAXIMUM_OUTLINE_THICKNESS);
}

/// A percentage as a share within a range.
fn in_range(percent: f64, minimum: f64, maximum: f64) -> f64 {
    if percent.is_finite() {
        (percent / 100.0).clamp(minimum, maximum)
    } else {
        minimum
    }
}

/// A share in percent, without the digits binary fractions add (0.55 × 100 is 55.000000000000007).
fn to_percent(share: f64) -> f64 {
    (share * 1e6).round() / 1e4
}

/// A size moved by wheel notches, in percent.
fn nudged(share: f64, steps: i32) -> f64 {
    (share * 100.0).round() + f64::from(steps) * SIZE_STEP
}

fn set_color(current: &mut String, color: &str) {
    if let Some(color) = parse_hex_color(color) {
        *current = color;
    }
}

/// #RRGGBB in capitals, as the WinUI app writes it. None for anything else.
fn parse_hex_color(text: &str) -> Option<String> {
    let digits = text.trim_start_matches('#');
    let is_color = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_color.then(|| format!("#{}", digits.to_ascii_uppercase()))
}

/// Black for a recipe's color that isn't one, as in the WinUI app.
fn readable_color(color: &str) -> String {
    parse_hex_color(color).unwrap_or_else(|| "#000000".to_owned())
}
