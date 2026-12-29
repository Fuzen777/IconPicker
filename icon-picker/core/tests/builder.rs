//! Drawing built icons, the built-in set and My Icons.

mod common;

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{HIDDEN_SYSTEM, attributes, icon_exe, png, write_file};
use icon_picker_core::builder::{
    BuiltIcon, BuiltInIcon, BuiltInIconStyle, BuiltInLibrary, GLYPH_CACHE_CAPACITY, Glyph,
    GlyphRenderCache, GlyphSource, IconShape, IconStyle, MyIconsStore, RasterGlyph, SavedIcon,
    VectorGlyph, build_icon, compose_icon, compose_quick_preview, measure_content_aspect,
    shows_own_folder_icon,
};
use icon_picker_core::folders::{DesktopIni, ICON_FILE_NAME};
use icon_picker_core::icons::{
    ICON_SIZES, IcoImage, IconSource, IconSourceKind, SvgFile, build_ico, has_visible_pixels,
    read_ico_images,
};
use icon_picker_core::progress::TaskProgress;
use image::{ImageFormat, Rgba, RgbaImage};
use resvg::tiny_skia::Pixmap;
use tempfile::TempDir;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const SIZE: u32 = 256;
const RED: &str = "#FF0000";
const GREEN: &str = "#00FF00";
const BLACK_PIXEL: [u8; 4] = [0, 0, 0, 255];
const RED_PIXEL: [u8; 4] = [255, 0, 0, 255];
const GREEN_PIXEL: [u8; 4] = [0, 255, 0, 255];
const BLUE_PIXEL: [u8; 4] = [0, 0, 255, 255];

/// A black square filling its viewBox: the glyph covers exactly its share of the icon.
const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/></svg>"#;

/// A black picture twice as wide as tall: drawn within a square, it leaves transparent bands above and below.
const WIDE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"><rect width="48" height="24"/></svg>"#;

/// A picture twice as wide as tall, its left half blue and its right half black.
const HALVES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"><rect width="48" height="24"/><rect width="24" height="24" fill="#0000FF"/></svg>"##;

/// A black square with a blue square in its middle third, to see how far a glyph is zoomed.
const TARGET: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24"/><rect x="8" y="8" width="8" height="8" fill="#0000FF"/></svg>"##;

fn vector(svg: &str) -> Arc<dyn Glyph> {
    Arc::new(VectorGlyph::new(SvgFile::parse(svg.as_bytes()).unwrap()))
}

fn raster(path: PathBuf, kind: IconSourceKind) -> Arc<dyn Glyph> {
    Arc::new(RasterGlyph(IconSource::new(path, kind)))
}

/// A style on a red background, with the glyph at 60%.
fn style(shape: IconShape) -> IconStyle {
    IconStyle {
        shape,
        background_color: RED.into(),
        icon_scale: 0.6,
        ..IconStyle::default()
    }
}

fn filled(shape: IconShape) -> IconStyle {
    IconStyle {
        fill_shape: true,
        ..style(shape)
    }
}

fn compose(glyph: &Arc<dyn Glyph>, style: &IconStyle) -> Pixmap {
    compose_icon(glyph, style, SIZE, None).unwrap()
}

fn pixel(icon: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let color = icon.pixel(x, y).unwrap().demultiply();
    [color.red(), color.green(), color.blue(), color.alpha()]
}

/// A glyph counting how often it is drawn.
struct CountingGlyph {
    glyph: Arc<dyn Glyph>,
    renders: Arc<AtomicUsize>,
}

impl Glyph for CountingGlyph {
    fn render(&self, size: u32) -> Option<Pixmap> {
        self.renders.fetch_add(1, Ordering::Relaxed);
        self.glyph.render(size)
    }
}

/// The glyph, and a function giving how often it was drawn.
fn counting(svg: &str) -> (Arc<dyn Glyph>, impl Fn() -> usize) {
    let renders = Arc::new(AtomicUsize::new(0));
    let glyph = CountingGlyph {
        glyph: vector(svg),
        renders: Arc::clone(&renders),
    };
    (Arc::new(glyph), move || renders.load(Ordering::Relaxed))
}

#[test]
fn fill_offset_moves_the_glyph_without_leaving_a_gap() {
    let glyph = vector(HALVES);
    let moved = |x: f64, y: f64| {
        let style = IconStyle {
            fill_offset_x: x,
            fill_offset_y: y,
            ..filled(IconShape::Square)
        };
        compose(&glyph, &style)
    };

    let centered = moved(0.0, 0.0);
    assert_eq!(pixel(&centered, 30, 128), BLUE_PIXEL);
    assert_eq!(pixel(&centered, 226, 128), BLACK_PIXEL);
    // Moved right by half the shape, the blue half fills it.
    assert_eq!(pixel(&moved(0.5, 0.0), 226, 128), BLUE_PIXEL);
    // Asked to go further, it stops at the edge: still covered, top to bottom.
    let past_the_edge = moved(5.0, 5.0);
    assert_eq!(pixel(&past_the_edge, 14, 14), BLUE_PIXEL);
    assert_eq!(pixel(&past_the_edge, 241, 241), BLUE_PIXEL);
    assert_eq!(pixel(&moved(-0.5, 0.0), 30, 128), BLACK_PIXEL);
}

#[test]
fn cache_draws_a_moved_glyph_once_and_gives_the_same_icon() {
    let (glyph, renders) = counting(HALVES);
    let cache = GlyphRenderCache::default();
    let style = filled(IconShape::Circle);
    let moved_style = IconStyle {
        fill_offset_x: 0.3,
        ..style.clone()
    };

    let first = compose_icon(&glyph, &style, SIZE, Some(&cache)).unwrap();
    let count = renders();
    let moved = compose_icon(&glyph, &moved_style, SIZE, Some(&cache)).unwrap();

    // Moving it draws nothing again, and gives what drawing afresh would.
    assert_eq!(renders(), count);
    assert!(moved == compose(&glyph, &moved_style));
    assert!(first == compose(&glyph, &style));
}

#[test]
fn cache_keeps_the_newest_renders_per_glyph_and_color() {
    let (glyph, renders) = counting(SQUARE);
    let cache = GlyphRenderCache::default();
    let draw = |style: &IconStyle| compose_icon(&glyph, style, SIZE, Some(&cache)).unwrap();

    draw(&style(IconShape::Square));
    draw(&style(IconShape::Circle));
    assert_eq!(renders(), 1);

    for step in 0..=GLYPH_CACHE_CAPACITY {
        draw(&IconStyle {
            icon_scale: 0.41 + step as f64 * 0.01,
            ..style(IconShape::Square)
        });
    }
    assert_eq!(cache.count(), GLYPH_CACHE_CAPACITY);
    cache.clear();
    assert_eq!(cache.count(), 0);
}

#[test]
fn recolored_glyph_has_its_own_place_in_the_cache() {
    let glyph = vector(SQUARE);
    let cache = GlyphRenderCache::default();
    let center = |color: Option<&str>| {
        let style = IconStyle {
            icon_color: color.map(Into::into),
            ..style(IconShape::Square)
        };
        pixel(
            &compose_icon(&glyph, &style, SIZE, Some(&cache)).unwrap(),
            128,
            128,
        )
    };

    assert_eq!(center(None), BLACK_PIXEL);
    assert_eq!(center(Some(GREEN)), GREEN_PIXEL);
    assert_eq!(center(Some("#00ff00")), GREEN_PIXEL);
    assert_eq!(center(None), BLACK_PIXEL);
    assert_eq!(cache.count(), 2);
}

#[test]
fn quick_preview_zooms_from_one_render_and_looks_like_the_exact_icon() {
    let (glyph, renders) = counting(TARGET);
    let cache = GlyphRenderCache::default();
    let zoomed = IconStyle {
        fill_zoom: 2.0,
        ..filled(IconShape::Square)
    };

    compose_quick_preview(&glyph, &filled(IconShape::Square), SIZE, &cache).unwrap();
    let count = renders();
    let quick = compose_quick_preview(&glyph, &zoomed, SIZE, &cache).unwrap();

    // Zooming draws nothing again; the result matches the exact one but for slight resampling.
    assert_eq!(renders(), count);
    assert_eq!(pixel(&quick, 128, 128), BLUE_PIXEL);
    assert_eq!(pixel(&quick, 20, 20), BLACK_PIXEL);
    let exact = compose(&glyph, &zoomed);
    let values = quick.data().iter().zip(exact.data());
    let differing = values.filter(|(quick, exact)| quick.abs_diff(**exact) > 8);
    assert!(differing.count() < quick.data().len() / 100);
}

#[test]
fn content_aspect_is_the_visible_parts() {
    let aspect = measure_content_aspect(&vector(WIDE), None).unwrap();
    assert!((aspect - 2.0).abs() < 0.05, "{aspect}");
}

#[test]
fn filled_glyph_covers_the_circle_and_is_clipped_to_it() {
    let icon = compose(&vector(WIDE), &filled(IconShape::Circle));

    // The wide picture is cropped at its sides so its height covers the circle: black at the top and bottom of the circle,
    // where it would have left bands.
    for (x, y) in [(128, 14), (128, 242), (14, 128)] {
        assert_eq!(pixel(&icon, x, y), BLACK_PIXEL, "{x}, {y}");
    }
    // Nothing in the circle's corners, nor in the margin.
    assert_eq!(pixel(&icon, 30, 30)[3], 0);
    assert_eq!(pixel(&icon, 128, 4)[3], 0);
}

#[test]
fn small_filled_glyph_is_centered_to_the_half_pixel() {
    // A picture three by two is drawn 21 pixels wide to cover a side of 14, so it starts three and a half pixels before it.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("wide.png");
    let picture = RgbaImage::from_fn(600, 400, |x, _| {
        let shade = if (200..400).contains(&x) { 255 } else { 0 };
        Rgba([shade, shade, shade, 255])
    });
    picture.save(&path).unwrap();
    let glyph = raster(path, IconSourceKind::Image);
    let icon = compose_icon(&glyph, &filled(IconShape::Square), 16, None).unwrap();
    for x in 0..8 {
        let (left, right) = (pixel(&icon, x, 8)[0], pixel(&icon, 15 - x, 8)[0]);
        assert!(left.abs_diff(right) <= 2, "{left} and {right} at {x}");
    }
}

#[test]
fn filled_glyph_zooms_into_its_middle() {
    let glyph = vector(TARGET);
    let covering = compose(&glyph, &filled(IconShape::Square));
    let zoomed = compose(
        &glyph,
        &IconStyle {
            fill_zoom: 3.0,
            ..filled(IconShape::Square)
        },
    );

    assert_eq!(pixel(&covering, 20, 20), BLACK_PIXEL);
    assert_eq!(pixel(&covering, 128, 128), BLUE_PIXEL);
    // At 300%, the middle third covers the whole square.
    assert_eq!(pixel(&zoomed, 20, 20), BLUE_PIXEL);
    assert_eq!(pixel(&zoomed, 236, 236), BLUE_PIXEL);
}

#[test]
fn filled_glyph_covers_by_its_visible_part() {
    // Empty margins: only its middle third is drawn.
    let glyph = vector(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="8" y="8" width="8" height="8"/></svg>"#,
    );

    let icon = compose(&glyph, &filled(IconShape::Square));

    assert_eq!(pixel(&icon, 14, 14), BLACK_PIXEL);
    assert_eq!(pixel(&icon, 241, 241), BLACK_PIXEL);
}

#[test]
fn outline_is_drawn_inside_the_shapes_edge_on_top() {
    let outlined = IconStyle {
        icon_scale: 1.0,
        outline_color: GREEN.into(),
        outline_thickness: 0.05,
        ..style(IconShape::Square)
    };

    let icon = compose(&vector(SQUARE), &outlined);

    // 13 px thick, from the shape's edge at 10 px inward, over the glyph that fills the icon; the margin keeps the glyph.
    assert_eq!(pixel(&icon, 5, 128), BLACK_PIXEL);
    assert_eq!(pixel(&icon, 11, 128), GREEN_PIXEL);
    assert_eq!(pixel(&icon, 21, 128), GREEN_PIXEL);
    assert_eq!(pixel(&icon, 30, 128), BLACK_PIXEL);
    assert_eq!(pixel(&icon, 128, 244), GREEN_PIXEL);
}

#[test]
fn outline_needs_a_background() {
    let outlined = IconStyle {
        icon_scale: 0.5,
        outline_thickness: 0.1,
        ..style(IconShape::None)
    };
    assert_eq!(pixel(&compose(&vector(SQUARE), &outlined), 14, 128)[3], 0);
}

#[test]
fn circle_has_transparent_corners_and_a_recolored_glyph() {
    let recolored = IconStyle {
        icon_color: Some(GREEN.into()),
        ..style(IconShape::Circle)
    };

    let icon = compose(&vector(SQUARE), &recolored);

    assert_eq!(pixel(&icon, 4, 4)[3], 0);
    assert_eq!(pixel(&icon, 128, 30), RED_PIXEL);
    assert_eq!(pixel(&icon, 128, 128), GREEN_PIXEL);
}

#[test]
fn square_fills_to_its_margin() {
    let icon = compose(&vector(SQUARE), &style(IconShape::Square));

    assert_eq!(pixel(&icon, 2, 2)[3], 0);
    assert_eq!(pixel(&icon, 14, 14), RED_PIXEL);
    // No color asked: the glyph keeps its own black.
    assert_eq!(pixel(&icon, 128, 128), BLACK_PIXEL);
}

#[test]
fn folder_is_windows_own_and_ignores_the_background_color() {
    let emblem = IconStyle {
        icon_color: Some(GREEN.into()),
        icon_scale: 0.3,
        ..style(IconShape::Folder)
    };

    let icon = compose(&vector(SQUARE), &emblem);

    let colors: Vec<[u8; 4]> = (0..SIZE * SIZE)
        .map(|index| pixel(&icon, index % SIZE, index / SIZE))
        .collect();
    assert!(!colors.contains(&RED_PIXEL));
    let folder = colors
        .iter()
        .filter(|color| color[3] > 0 && **color != GREEN_PIXEL);
    assert!(folder.count() > (SIZE * SIZE / 4) as usize);
    // The emblem sits on the folder's front, below the middle.
    assert_eq!(pixel(&icon, 128, 148), GREEN_PIXEL);
}

#[test]
fn folder_takes_a_color_and_keeps_its_light_and_shade() {
    let colored = |folder_color: Option<&str>| {
        let style = IconStyle {
            icon_color: Some(GREEN.into()),
            icon_scale: 0.25,
            folder_color: folder_color.map(Into::into),
            ..style(IconShape::Folder)
        };
        compose(&vector(SQUARE), &style)
    };
    let (yellow, blue) = (colored(None), colored(Some("#3B8EE0")));

    for (x, y) in [(40, 180), (200, 100)] {
        let [red, _, blue_part, alpha] = pixel(&blue, x, y);
        assert!(blue_part > red && alpha == 255, "at {x}, {y}");
        assert!(pixel(&yellow, x, y)[0] > pixel(&yellow, x, y)[2]);
    }
    // The back, seen above the front, is darker than it.
    let brightness = |color: [u8; 4]| color[..3].iter().map(|part| u32::from(*part)).sum::<u32>();
    assert!(brightness(pixel(&blue, 40, 50)) < brightness(pixel(&blue, 40, 120)));
    let outline =
        |icon: &Pixmap| -> Vec<u8> { icon.pixels().iter().map(|pixel| pixel.alpha()).collect() };
    assert_eq!(outline(&yellow), outline(&blue));
}

#[test]
fn emblem_moves_on_the_folder_and_stays_whole() {
    let at = |x: f64, y: f64| {
        let style = IconStyle {
            icon_color: Some(GREEN.into()),
            icon_scale: 0.25,
            folder_offset_x: x,
            folder_offset_y: y,
            ..style(IconShape::Folder)
        };
        let icon = compose(&vector(SQUARE), &style);
        let places = (0..SIZE * SIZE)
            .filter(|index| pixel(&icon, index % SIZE, index / SIZE) == GREEN_PIXEL);
        let places: Vec<(u32, u32)> = places.map(|index| (index % SIZE, index / SIZE)).collect();
        (*places.first().unwrap(), places.len())
    };
    let ((left, top), area) = at(0.0, 0.0);
    let ((moved_left, moved_top), moved_area) = at(0.25, 0.125);
    assert_eq!((moved_left - left, moved_top - top), (64, 32));
    assert_eq!(moved_area, area);
    assert_eq!(at(5.0, -5.0).1, area, "whole in the corner");
}

#[test]
fn small_raster_icon_is_enlarged_smoothly() {
    let folder = tempfile::tempdir().unwrap();
    // 32 px, left half red and right half blue.
    let halves = RgbaImage::from_fn(32, 32, |x, _| {
        Rgba(if x < 16 { RED_PIXEL } else { BLUE_PIXEL })
    });
    let mut halves_png = std::io::Cursor::new(Vec::new());
    halves.write_to(&mut halves_png, ImageFormat::Png).unwrap();
    let icon_file = build_ico(&[IcoImage::from_png(32, halves_png.into_inner())]);
    let path = write_file(folder.path(), "small.ico", icon_file);

    let icon = compose(
        &raster(path, IconSourceKind::IconFile),
        &IconStyle::default(),
    );

    assert_eq!(pixel(&icon, 10, 128), RED_PIXEL);
    assert_eq!(pixel(&icon, 245, 128), BLUE_PIXEL);
    // The edge between the halves blends instead of jumping in one step.
    let between = 31..225;
    let blended = (118..138)
        .map(|x| pixel(&icon, x, 128))
        .filter(|color| between.contains(&color[0]) && between.contains(&color[2]));
    assert!(blended.count() >= 2);
}

#[test]
fn raster_icon_gives_its_closest_image() {
    let folder = tempfile::tempdir().unwrap();
    let icon_file = build_ico(&[
        IcoImage::from_png(32, png(32, [255, 0, 0])),
        IcoImage::from_png(256, png(256, [0, 255, 0])),
    ]);
    let glyph = raster(
        write_file(folder.path(), "two.ico", icon_file),
        IconSourceKind::IconFile,
    );
    // The 32 px image is red, the 256 px one green: each size comes from the closest image of at least that size.
    for (size, color) in [
        (24, RED_PIXEL),
        (32, RED_PIXEL),
        (154, GREEN_PIXEL),
        (300, GREEN_PIXEL),
    ] {
        let icon = glyph.render(size).unwrap();
        assert_eq!((icon.width(), icon.height()), (size, size));
        assert_eq!(pixel(&icon, size / 2, size / 2), color, "{size}");
    }
}

#[test]
fn built_icon_has_every_size_and_a_preview() {
    let icon = build_square(&style(IconShape::Rounded));

    let images = read_ico_images(&icon.icon_file).unwrap();
    let sizes: Vec<u32> = images.iter().map(|image| image.size().0).collect();
    assert_eq!(sizes, ICON_SIZES);
    let preview = image::load_from_memory(&icon.preview_png).unwrap();
    assert_eq!((preview.width(), preview.height()), (256, 256));
}

#[test]
fn unreadable_glyph_builds_nothing_and_a_cancelled_build_stops() {
    let folder = tempfile::tempdir().unwrap();
    let fake = write_file(folder.path(), "fake.png", "not a picture");
    let progress = TaskProgress::default();
    let glyph = raster(fake, IconSourceKind::Image);
    assert_eq!(
        build_icon(&glyph, &IconStyle::default(), None, &progress).unwrap(),
        None
    );

    progress.cancel();
    assert!(build_icon(&vector(SQUARE), &IconStyle::default(), None, &progress).is_err());
}

#[test]
fn glyph_source_keeps_only_what_is_needed() {
    let folder = tempfile::tempdir().unwrap();
    let svg = write_file(
        folder.path(),
        "Logo.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="x()"><rect width="10" height="10"/></svg>"#,
    );

    let vector = GlyphSource::from_file(&IconSource::new(svg, IconSourceKind::Vector)).unwrap();
    let executable =
        GlyphSource::from_file(&IconSource::new(icon_exe(), IconSourceKind::Module)).unwrap();

    assert_eq!((&*vector.name, &*vector.file_extension), ("Logo", "svg"));
    assert!(
        !String::from_utf8(vector.file_bytes)
            .unwrap()
            .contains("onload")
    );
    assert!(vector.glyph.can_recolor());
    // An executable's icon is kept as an .ico file, not the whole executable.
    assert_eq!(executable.file_extension, "ico");
    assert!(read_ico_images(&executable.file_bytes).is_some());
    assert!(!executable.glyph.can_recolor());
    let missing = IconSource::new(folder.path().join("missing.png"), IconSourceKind::Image);
    assert!(GlyphSource::from_file(&missing).is_none());
}

fn build_square(style: &IconStyle) -> BuiltIcon {
    build_icon(&vector(SQUARE), style, None, &TaskProgress::default())
        .unwrap()
        .unwrap()
}

fn built_in_source() -> GlyphSource {
    let icon = BuiltInIcon {
        id: "folder".into(),
        name: "Folder".into(),
        description: String::new(),
        keywords: Vec::new(),
        styles: vec![BuiltInIconStyle::Regular],
    };
    GlyphSource::from_built_in(&icon, BuiltInIconStyle::Regular, SQUARE.as_bytes()).unwrap()
}

struct TestIcons {
    data: TempDir,
    store: MyIconsStore,
    source: GlyphSource,
    built: BuiltIcon,
}

impl TestIcons {
    fn new() -> Self {
        let data = tempfile::tempdir().unwrap();
        Self {
            store: MyIconsStore::new(data.path()),
            data,
            source: built_in_source(),
            built: build_square(&IconStyle::default()),
        }
    }

    fn save(&mut self, name: &str) -> SavedIcon {
        self.store
            .save(&self.source, &IconStyle::default(), name, &self.built)
            .unwrap()
    }

    fn names(&self) -> Vec<String> {
        let (icons, _) = self.store.list();
        icons.into_iter().map(|icon| icon.recipe.name).collect()
    }
}

fn entry_count(folder: &Path) -> usize {
    fs::read_dir(folder).unwrap().count()
}

#[test]
fn my_icons_are_saved_listed_and_edited() {
    let mut icons = TestIcons::new();
    let square = style(IconShape::Square);

    let music = icons.save("Music");
    let copy = icons.store.duplicate(&music, "Music (copy)").unwrap();
    let music = icons.store.mark_used(&music).unwrap();
    let renamed = icons.store.rename(&copy, "Songs").unwrap();
    let updated = icons
        .store
        .update(
            &music,
            &icons.source,
            &square,
            "Music",
            &build_square(&square),
        )
        .unwrap();

    assert_eq!(icons.names(), ["Music", "Songs"]);
    let (listed, _) = icons.store.list();
    assert_eq!(listed[0], updated);
    assert_eq!(listed[0].recipe.style.shape, IconShape::Square);
    for path in [
        updated.icon_path(),
        updated.preview_path(),
        updated.source_path(),
    ] {
        assert!(path.is_file(), "{}", path.display());
    }
    let found = icons.store.find_by_icon_path(&renamed.icon_path());
    assert_eq!(found.unwrap().id, renamed.id);
    let elsewhere = icons.data.path().join("icon.ico");
    assert_eq!(icons.store.find_by_icon_path(&elsewhere), None);
    assert_eq!(icons.store.find(r"..\escape"), None);

    icons.store.delete(&renamed).unwrap();

    assert_eq!(icons.names(), ["Music"]);
    assert!(!renamed.folder.exists());
}

#[test]
fn my_icons_folders_show_their_own_icon() {
    let mut icons = TestIcons::new();
    let saved = icons.save("Folder");
    let copy = icons.store.duplicate(&saved, "Copy").unwrap();
    let square = style(IconShape::Square);
    let updated = icons
        .store
        .update(&saved, &icons.source, &square, "Folder", &icons.built)
        .unwrap();

    for folder in [&saved.folder, &copy.folder] {
        assert!(shows_own_folder_icon(folder));
        let ini = DesktopIni::read(folder).unwrap();
        assert_eq!(ini.value("IconResource"), Some("icon.ico,0"));
        let ini_attributes = attributes(&folder.join("desktop.ini"));
        assert_eq!(ini_attributes & HIDDEN_SYSTEM, HIDDEN_SYSTEM);
        assert!(!folder.join(ICON_FILE_NAME).exists());
    }
    assert_eq!(icons.names().len(), 2);

    icons.store.delete(&updated).unwrap();
    icons.store.delete(&copy).unwrap();
    assert_eq!(entry_count(icons.store.folder()), 0);
}

#[test]
fn only_folders_without_their_own_icon_are_given_one() {
    let mut icons = TestIcons::new();
    let older = icons.save("Older");
    let newer = icons.save("Newer");
    let newer_ini = newer.folder.join("desktop.ini");
    let written = fs::metadata(&newer_ini).unwrap().modified().unwrap();
    // As saved before folders had their own icon.
    let older_ini = older.folder.join("desktop.ini");
    let attrib = std::process::Command::new("attrib")
        .args(["-H", "-S"])
        .arg(&older_ini)
        .status();
    assert!(attrib.unwrap().success());
    fs::remove_file(older_ini).unwrap();

    assert_eq!(icons.store.ensure_own_folder_icons(), 1);
    assert_eq!(icons.store.ensure_own_folder_icons(), 0);

    assert!(shows_own_folder_icon(&older.folder));
    let still_written = fs::metadata(&newer_ini).unwrap().modified().unwrap();
    assert_eq!(still_written, written);
    let missing = icons.data.path().join("Missing");
    assert_eq!(MyIconsStore::new(&missing).ensure_own_folder_icons(), 0);
}

#[test]
fn updating_with_another_glyph_replaces_the_source() {
    let mut icons = TestIcons::new();
    let saved = icons.save("Folder");
    let picture = write_file(icons.data.path(), "photo.PNG", png(64, [255, 0, 0]));
    let picture = GlyphSource::from_file(&IconSource::new(picture, IconSourceKind::Image)).unwrap();

    let updated = icons
        .store
        .update(
            &saved,
            &picture,
            &IconStyle::default(),
            "Photo",
            &icons.built,
        )
        .unwrap();

    assert_eq!(updated.recipe.source_file_name, "source.png");
    assert_eq!(updated.recipe.built_in_icon_id, None);
    assert!(updated.source_path().is_file());
    assert!(!saved.source_path().exists());
    let reloaded = icons.store.find(&saved.id).unwrap();
    let source = reloaded.load_glyph_source().unwrap();
    assert_eq!(source.file_bytes, picture.file_bytes);
    assert!(!source.glyph.can_recolor());
}

#[test]
fn failed_duplicate_leaves_nothing_behind() {
    let mut icons = TestIcons::new();
    let saved = icons.save("Folder");
    let locked = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(saved.source_path())
        .unwrap();

    assert!(icons.store.duplicate(&saved, "Copy").is_err());

    drop(locked);
    assert_eq!(entry_count(icons.store.folder()), 1);
}

#[test]
fn damaged_folders_are_skipped_and_icons_edit_without_the_built_in_set() {
    let mut icons = TestIcons::new();
    let saved = icons.save("Folder");
    let recipe = fs::read(saved.folder.join("recipe.json")).unwrap();
    let folder = icons.store.folder();
    write_file(folder, r"damaged\recipe.json", "{ not json");
    write_file(folder, r"noicon\recipe.json", recipe);

    let (listed, skipped) = icons.store.list();

    assert_eq!((listed.len(), skipped.len()), (1, 2));
    // The recipe holds its own copy of the SVG, so it edits with no built-in set at hand.
    let source = listed[0].load_glyph_source().unwrap();
    assert!(source.glyph.can_recolor());
    let built_in = Some(("folder".to_owned(), BuiltInIconStyle::Regular));
    assert_eq!(
        (source.name.as_str(), source.built_in),
        ("Folder", built_in)
    );
}

/// Folder in both styles, Folder Open in regular only, and an index entry whose SVG is missing.
fn small_library(folder: &Path) -> BuiltInLibrary {
    let path = folder.join("icons.zip");
    let mut archive = ZipWriter::new(File::create(&path).unwrap());
    let index = r#"{"icons":[
        {"id":"folder","name":"Folder","description":"Used to represent collections of files.","keywords":["analog","collection"],"styles":["regular","filled"]},
        {"id":"folder_open","name":"Folder Open","description":"","keywords":["files"],"styles":["regular","filled"]},
        {"id":"ghost","name":"Ghost","description":"","keywords":[],"styles":["regular"]}
    ]}"#;
    for (name, content) in [
        ("index.json", index),
        ("icons/folder_regular.svg", SQUARE),
        ("icons\\folder_filled.svg", SQUARE),
        ("icons/folder_open_regular.svg", SQUARE),
    ] {
        archive
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap();
    BuiltInLibrary::new(fs::read(path).unwrap())
}

#[test]
fn built_in_icons_are_found_by_name_description_and_keywords() {
    let folder = tempfile::tempdir().unwrap();
    let library = small_library(folder.path());
    let (regular, filled) = (BuiltInIconStyle::Regular, BuiltInIconStyle::Filled);
    let search = |query: &str, style| -> Vec<&str> {
        let found = library.search(query, style);
        found.into_iter().map(|icon| icon.name.as_str()).collect()
    };

    assert_eq!(library.icons().len(), 2);
    assert_eq!(search("fold", regular), ["Folder", "Folder Open"]);
    assert_eq!(search("fold", filled), ["Folder"]);
    assert_eq!(search("COLLECTION", regular), ["Folder"]);
    assert_eq!(search("open files", regular), ["Folder Open"]);
    assert_eq!(search("  ", regular).len(), 2);
    assert!(library.read_svg("folder", filled).is_some());
    assert_eq!(library.read_svg("folder_open", filled), None);
    assert_eq!(library.find("ghost"), None);
}

#[test]
fn built_in_icons_are_read_from_many_threads() {
    let folder = tempfile::tempdir().unwrap();
    let library = small_library(folder.path());

    std::thread::scope(|scope| {
        for index in 0..32 {
            let library = &library;
            scope.spawn(move || {
                let id = ["folder", "folder_open"][index % 2];
                for _ in 0..8 {
                    let svg = library.read_svg(id, BuiltInIconStyle::Regular).unwrap();
                    assert_eq!(svg, SQUARE.as_bytes());
                }
            });
        }
    });
}

#[test]
fn damaged_built_in_set_is_empty() {
    let library = BuiltInLibrary::new(b"not a zip".to_vec());

    assert!(library.icons().is_empty());
    assert_eq!(library.read_svg("folder", BuiltInIconStyle::Regular), None);
}

#[test]
fn shipped_built_in_set_has_every_icon_it_lists() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"..\assets");
    let library = BuiltInLibrary::new(fs::read(assets.join("FluentIcons.zip")).unwrap());

    assert!(library.icons().len() > 2000);
    for icon in library.icons() {
        for style in &icon.styles {
            let svg = library.read_svg(&icon.id, *style).unwrap();
            assert!(SvgFile::parse(&svg).is_some(), "{} {style:?}", icon.id);
        }
    }
    let regular = BuiltInIconStyle::Regular;
    assert!(!library.search("music", regular).is_empty());
    let folder = library.read_svg("folder", regular).unwrap();
    assert!(has_visible_pixels(&SvgFile::parse(&folder).unwrap()));
}
