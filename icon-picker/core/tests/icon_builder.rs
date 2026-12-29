//! What each change made in the builder does to the icon, without its window.

mod common;

use std::fs;
use std::path::Path;

use common::{copy_icon_exe, write_file, write_picture};
use icon_picker_core::builder::{
    BuilderChange, BuilderProblem, BuilderView, BuiltInIconStyle, BuiltInLibrary, BuiltOrigin,
    GlyphFile, GlyphSource, IconBuilder, IconShape, IconStyle, MyIconsStore, canvas_pixels,
    read_glyph_file, used_colors,
};
use icon_picker_core::picker::{IconBadge, IconOrigin, IconPicker, PickerIcon};
use icon_picker_core::progress::TaskProgress;
use icon_picker_core::storage::RecentIconStore;

const ONE_COLOR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 1h8v8H1z" fill="#123456"/></svg>"##;
const TWO_COLORS: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 1h4v8H1z" fill="#ff0000"/><path d="M5 1h4v8H5z" fill="#00ff00"/></svg>"##;
const NOTHING: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1 1h8v8H1z" fill="none"/></svg>"#;

fn view(builder: &IconBuilder) -> BuilderView {
    builder.view(&BuiltInLibrary::new(Vec::new()), &[])
}

fn set(builder: &mut IconBuilder, change: BuilderChange) -> BuilderView {
    builder.change(change);
    view(builder)
}

fn glyph(folder: &Path, name: &str, svg: &str) -> GlyphSource {
    let path = folder.join(name);
    fs::write(&path, svg).unwrap();
    match read_glyph_file(&path) {
        GlyphFile::Glyph(source) => source,
        _ => panic!("{name} gives no glyph"),
    }
}

fn built_in(folder: &Path, name: &str) -> GlyphSource {
    GlyphSource {
        built_in: Some((name.to_lowercase(), BuiltInIconStyle::Regular)),
        ..glyph(folder, &format!("{name}.svg"), ONE_COLOR)
    }
}

#[test]
fn new_icon_has_nothing_to_lose() {
    let mut builder = IconBuilder::default();

    let changed = set(&mut builder, BuilderChange::Outline { percent: 5.0 });

    assert_eq!(changed.source, None);
    assert!(!changed.is_dirty);
    assert!(builder.snapshot().is_none());
}

#[test]
fn built_in_icon_starts_white_on_a_shape_and_keeps_the_look_when_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));

    let first = view(&builder);
    assert_eq!(
        (first.icon_color.as_str(), first.shape),
        ("#FFFFFF", IconShape::Rounded)
    );
    assert_eq!(
        (first.background_color.as_str(), first.icon_size),
        ("#0078D4", 60.0)
    );
    assert_eq!(first.name, "Folder");
    assert!(first.is_dirty && first.is_recolored);

    builder.change(BuilderChange::BackgroundColor {
        color: "#107c10".into(),
    });
    builder.take_built_in(built_in(folder.path(), "Star"));

    let second = view(&builder);
    assert_eq!(second.background_color, "#107C10");
    assert_eq!(second.name, "Star");
}

#[test]
fn file_starts_as_it_is_and_the_next_one_keeps_the_look_and_a_typed_name() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    let first = glyph(folder.path(), "first.svg", ONE_COLOR);
    builder.take_file(GlyphFile::Glyph(first));
    let opened = view(&builder);
    assert_eq!((opened.shape, opened.icon_size), (IconShape::None, 100.0));
    assert!(!opened.is_recolored && opened.can_recolor);

    builder.change(BuilderChange::Shape {
        shape: IconShape::Circle,
    });
    builder.change(BuilderChange::Name {
        name: "Mine".into(),
    });
    let several = glyph(folder.path(), "second.svg", TWO_COLORS);
    builder.take_file(GlyphFile::Glyph(several));

    let replaced = view(&builder);
    assert_eq!(
        (replaced.shape, replaced.name.as_str()),
        (IconShape::Circle, "Mine")
    );
    assert_eq!(replaced.source.as_deref(), Some("second"));
    assert!(replaced.has_several_colors && !replaced.can_recolor);
}

/// A yellow circle, with nothing said of the glyph's color.
fn yellow_circle() -> IconStyle {
    IconStyle {
        shape: IconShape::Circle,
        background_color: "#FFB900".into(),
        icon_scale: 0.7,
        ..IconStyle::default()
    }
}

#[test]
fn new_icons_of_every_kind_start_with_the_default_look() {
    let folder = tempfile::tempdir().unwrap();
    let new = || IconBuilder::new(Some(yellow_circle()));
    let look = |builder: &IconBuilder| {
        let view = view(builder);
        (view.shape, view.background_color, view.icon_size)
    };
    let expected = (IconShape::Circle, "#FFB900".to_owned(), 70.0);

    let empty = new();
    assert_eq!(look(&empty), expected);
    assert!(!view(&empty).is_dirty && view(&empty).is_default_style);

    let mut from_built_in = new();
    from_built_in.take_built_in(built_in(folder.path(), "Star"));
    assert_eq!(look(&from_built_in), expected);
    let shown = view(&from_built_in);
    assert_eq!(shown.icon_color, "#000000", "white wouldn't show on yellow");
    assert!(shown.is_recolored && shown.is_default_style);

    let mut from_file = new();
    let file = glyph(folder.path(), "file.svg", ONE_COLOR);
    from_file.take_file(GlyphFile::Glyph(file.clone()));
    assert_eq!(look(&from_file), expected);
    assert!(!view(&from_file).is_recolored, "a file keeps its colors");

    let customized = IconBuilder::customize(file, Some(yellow_circle()));
    assert_eq!(look(&customized), expected);
}

#[test]
fn default_icon_color_goes_to_every_glyph_that_can_take_it() {
    let folder = tempfile::tempdir().unwrap();
    let default = IconStyle {
        icon_color: Some("#C42B1C".into()),
        ..yellow_circle()
    };
    let one = glyph(folder.path(), "one.svg", ONE_COLOR);
    let several = glyph(folder.path(), "several.svg", TWO_COLORS);
    let color_of = |glyph| {
        let mut builder = IconBuilder::new(Some(default.clone()));
        builder.take_file(GlyphFile::Glyph(glyph));
        assert!(view(&builder).is_default_style);
        builder.current_style().icon_color
    };
    assert_eq!(color_of(one).as_deref(), Some("#C42B1C"));
    assert_eq!(color_of(several), None);
}

#[test]
fn default_look_never_changes_an_icon_already_there() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::new(Some(yellow_circle()));
    builder.take_file(GlyphFile::Glyph(glyph(folder.path(), "a.svg", ONE_COLOR)));
    builder.change(BuilderChange::Shape {
        shape: IconShape::Square,
    });
    assert!(!view(&builder).is_default_style);
    builder.take_built_in(built_in(folder.path(), "Star"));
    assert_eq!(view(&builder).shape, IconShape::Square);
    builder.set_default_style(Some(IconStyle::default()));
    assert_eq!(view(&builder).shape, IconShape::Square);
}

#[test]
fn look_becomes_the_default_without_what_only_suits_its_glyph() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    assert!(!view(&builder).is_default_style, "none was chosen yet");
    builder.take_built_in(built_in(folder.path(), "Star"));
    builder.change(BuilderChange::FillShape { is_on: true });
    builder.change(BuilderChange::FillZoom { percent: 200.0 });
    builder.change(BuilderChange::Pan { x: 0.2, y: 0.1 });

    let style = builder.style_as_default();
    assert_eq!((style.fill_offset_x, style.fill_offset_y), (0.0, 0.0));
    assert_eq!((style.fill_shape, style.fill_zoom), (true, 2.0));
    assert_eq!(style.icon_color, None, "white is what it would get anyway");
    builder.change(BuilderChange::IconColor {
        color: "#FFB900".into(),
    });
    let style = builder.style_as_default();
    assert_eq!(style.icon_color.as_deref(), Some("#FFB900"));

    // A glyph that can't be recolored says nothing of the color chosen before.
    let mut builder = IconBuilder::new(Some(style.clone()));
    let several = glyph(folder.path(), "several.svg", TWO_COLORS);
    builder.take_file(GlyphFile::Glyph(several));
    assert_eq!(builder.style_as_default().icon_color, style.icon_color);
}

#[test]
fn default_look_is_changed_on_its_own() {
    let mut builder = IconBuilder::of_default_style(None);
    let first = view(&builder);
    assert_eq!(first.shape, IconShape::Rounded);
    assert!(!first.is_default_style && !first.is_recolored);

    builder.change(BuilderChange::BackgroundColor {
        color: "#107C10".into(),
    });
    let style = builder.edited_default_style();
    assert_eq!(style.background_color, "#107C10");
    assert_eq!(style.icon_color, None);
    builder.change(BuilderChange::Recolor { is_on: true });
    let style = builder.edited_default_style();
    assert_eq!(style.icon_color.as_deref(), Some("#FFFFFF"));
    builder.set_default_style(Some(style.clone()));
    assert!(view(&builder).is_default_style);
    let reopened = IconBuilder::of_default_style(Some(style.clone()));
    assert_eq!(reopened.edited_default_style(), style);
}

#[test]
fn size_follows_the_shape_until_it_is_changed_by_hand() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_file(GlyphFile::Glyph(glyph(folder.path(), "a.svg", ONE_COLOR)));
    let shape = |shape| BuilderChange::Shape { shape };

    assert_eq!(set(&mut builder, shape(IconShape::Folder)).icon_size, 55.0);
    assert_eq!(
        set(&mut builder, BuilderChange::NudgeSize { steps: 2 }).icon_size,
        65.0
    );
    assert_eq!(set(&mut builder, shape(IconShape::Square)).icon_size, 65.0);
    assert_eq!(set(&mut builder, BuilderChange::ResetSize).icon_size, 60.0);
    assert_eq!(set(&mut builder, shape(IconShape::None)).icon_size, 100.0);
    assert_eq!(
        set(&mut builder, BuilderChange::NudgeSize { steps: -50 }).icon_size,
        40.0
    );
}

#[test]
fn icon_on_a_folder_moves_and_its_place_is_part_of_the_default_look() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Star"));
    assert!(!view(&builder).can_move);
    let shape = IconShape::Folder;
    assert!(set(&mut builder, BuilderChange::Shape { shape }).can_move);
    builder.change(BuilderChange::IconSize { percent: 10.0 });
    assert_eq!(view(&builder).icon_size, 25.0);

    builder.change(BuilderChange::Pan { x: 0.1, y: 0.0 });
    let moved = builder.current_style();
    assert!((moved.folder_offset_x - 0.1 * 236.0 / 256.0).abs() < 1e-9);
    // Past the edge, then back: the way back counts at once.
    builder.change(BuilderChange::Pan { x: 9.0, y: 9.0 });
    let corner = builder.current_style();
    assert!((corner.folder_offset_x - 0.375).abs() < 1e-9, "{corner:?}");
    assert!((corner.folder_offset_y - 0.295).abs() < 1e-9, "{corner:?}");

    let default = builder.style_as_default();
    assert_eq!(default.folder_offset_x, corner.folder_offset_x);
    let mut next = IconBuilder::new(Some(default));
    next.take_built_in(built_in(folder.path(), "Folder"));
    assert_eq!(next.current_style().folder_offset_x, corner.folder_offset_x);

    builder.change(BuilderChange::Center);
    let centered = builder.current_style();
    assert_eq!(
        (centered.folder_offset_x, centered.folder_offset_y),
        (0.0, 0.0)
    );
    let shape = IconShape::Circle;
    assert_eq!(
        set(&mut builder, BuilderChange::Shape { shape }).icon_size,
        40.0
    );
}

#[test]
fn built_in_icon_follows_the_folders_color_until_one_is_chosen() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Star"));
    let to = |shape| BuilderChange::Shape { shape };
    let color = |color: &str| BuilderChange::FolderColor {
        color: Some(color.into()),
    };

    let on_yellow = set(&mut builder, to(IconShape::Folder));
    assert!(!on_yellow.is_folder_colored && !on_yellow.hardly_shows);
    assert_ne!(on_yellow.icon_color, "#FFFFFF");
    let on_blue = set(&mut builder, color("#3b8ee0"));
    assert_eq!(on_blue.folder_color, "#3B8EE0");
    assert_ne!(on_blue.icon_color, on_yellow.icon_color);
    assert!(!on_blue.hardly_shows);
    assert_eq!(used_colors(&builder.current_style())[0], "#3B8EE0");
    assert_eq!(
        set(&mut builder, to(IconShape::Rounded)).icon_color,
        "#FFFFFF"
    );

    builder.change(to(IconShape::Folder));
    builder.change(BuilderChange::IconColor {
        color: "#C42B1C".into(),
    });
    assert_eq!(set(&mut builder, color("#107C10")).icon_color, "#C42B1C");
    let back = set(&mut builder, BuilderChange::FolderColor { color: None });
    assert!(!back.is_folder_colored);
}

#[test]
fn new_icon_starts_on_a_background_it_shows_on() {
    let folder = tempfile::tempdir().unwrap();
    let white = ONE_COLOR.replace("#123456", "#ffffff");
    let white = glyph(folder.path(), "white.svg", &white);
    let on_white = IconStyle {
        background_color: "#FFFFFF".into(),
        ..yellow_circle()
    };
    let mut builder = IconBuilder::new(Some(on_white.clone()));
    builder.take_file(GlyphFile::Glyph(white.clone()));
    let started = view(&builder);
    assert_ne!(started.background_color, "#FFFFFF");
    assert!(!started.hardly_shows);
    let customized = IconBuilder::customize(white.clone(), Some(on_white));
    assert_eq!(view(&customized).background_color, started.background_color);

    // One chosen by hand stays, until the fix is asked for.
    let color = "#F5E9C8".to_owned();
    let chosen = set(&mut builder, BuilderChange::BackgroundColor { color });
    assert_eq!(chosen.background_color, "#F5E9C8");
    assert!(chosen.hardly_shows);
    let fixed = set(&mut builder, BuilderChange::FixBackground);
    assert!(!fixed.hardly_shows && fixed.background_color != "#F5E9C8");

    // Or its icon is fixed instead, which only one in a single color can be.
    let color = "#F5E9C8".to_owned();
    assert!(set(&mut builder, BuilderChange::BackgroundColor { color }).can_fix_icon);
    let fixed = set(&mut builder, BuilderChange::FixIcon);
    assert!(fixed.is_recolored && !fixed.hardly_shows && !fixed.can_fix_icon);
    assert_eq!(fixed.background_color, "#F5E9C8");
    let pale = TWO_COLORS
        .replace("#ff0000", "#ffffff")
        .replace("#00ff00", "#fff8e0");
    builder.take_file(GlyphFile::Glyph(glyph(folder.path(), "pale.svg", &pale)));
    let several = view(&builder);
    assert!(several.hardly_shows && !several.can_fix_icon);
    let look = builder.look();
    builder.change(BuilderChange::FixIcon);
    assert_eq!(builder.look(), look);

    // Nothing is known of what is behind an icon without a background.
    let shape = IconShape::None;
    assert!(!set(&mut builder, BuilderChange::Shape { shape }).hardly_shows);
}

#[test]
fn outline_moves_by_half_percents_within_its_range() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));

    let nudge = |steps| BuilderChange::NudgeOutline { steps };
    assert_eq!(set(&mut builder, nudge(3)).outline, 1.5);
    assert_eq!(set(&mut builder, nudge(-9)).outline, 0.0);
    assert_eq!(set(&mut builder, nudge(90)).outline, 10.0);
    assert_eq!(
        used_colors(&builder.current_style()),
        ["#0078D4", "#FFFFFF", "#FFFFFF"]
    );
    assert_eq!(set(&mut builder, BuilderChange::ResetOutline).outline, 0.0);
}

#[test]
fn filled_glyph_moves_and_zooms_without_leaving_a_gap() {
    let folder = tempfile::tempdir().unwrap();
    let picture = write_picture(folder.path(), "wide.png", 200, 100);
    let mut builder = IconBuilder::default();
    builder.take_file(read_glyph_file(&picture));
    builder.change(BuilderChange::Shape {
        shape: IconShape::Square,
    });
    // Nothing covers the shape yet, so there is nothing to move.
    builder.change(BuilderChange::Pan { x: 0.2, y: 0.0 });
    assert_eq!(builder.current_style().fill_offset_x, 0.0);

    builder.change(BuilderChange::FillShape { is_on: true });
    assert!(builder.needs_measuring());
    let drawing = builder.drawing().unwrap();
    builder.set_content_aspect(&drawing, drawing.measure_content_aspect());
    assert!(!builder.needs_measuring());

    // Twice as wide as the shape: half the shape's side is hidden on each side, and nothing above or below.
    builder.change(BuilderChange::Pan { x: 3.0, y: 3.0 });
    let style = builder.current_style();
    assert!((style.fill_offset_x - 0.5).abs() < 0.02, "{style:?}");
    assert!(style.fill_offset_y.abs() < 0.001, "{style:?}");

    let zoomed = set(
        &mut builder,
        BuilderChange::ZoomAt {
            steps: 2,
            x: 0.5,
            y: 0.5,
        },
    );
    assert_eq!(zoomed.fill_zoom, 110.0);
    assert!(builder.current_style().fill_offset_y.abs() > 0.0);
    let reset = set(&mut builder, BuilderChange::ResetSize);
    assert_eq!(reset.fill_zoom, 100.0);
    assert!(builder.current_style().fill_offset_y.abs() < 0.001);
    builder.change(BuilderChange::Center);
    assert_eq!(builder.current_style().fill_offset_x, 0.0);
}

#[test]
fn numbers_and_colors_that_make_no_sense_are_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));
    let color = "red".to_owned();
    builder.change(BuilderChange::BackgroundColor { color });
    builder.change(BuilderChange::IconSize { percent: f64::NAN });
    builder.change(BuilderChange::FillShape { is_on: true });
    builder.change(BuilderChange::Pan {
        x: f64::NAN,
        y: f64::INFINITY,
    });

    let style = builder.current_style();
    assert_eq!(style.background_color, "#0078D4");
    assert_eq!(style.icon_scale, 0.4);
    assert_eq!((style.fill_offset_x, style.fill_offset_y), (0.0, 0.0));
}

#[test]
fn look_changes_only_when_the_icon_does() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));
    let look = builder.look();

    builder.change(BuilderChange::Name {
        name: "Other".into(),
    });
    builder.change(BuilderChange::Shape {
        shape: IconShape::Rounded,
    });
    assert_eq!(builder.look(), look);
    builder.change(BuilderChange::Shape {
        shape: IconShape::Circle,
    });
    assert_ne!(builder.look(), look);
}

#[test]
fn drawing_gives_every_preview_or_none_for_an_empty_svg() {
    let folder = tempfile::tempdir().unwrap();
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));
    let drawing = builder.drawing().unwrap();

    let previews = drawing.draw_previews(|| true).unwrap();
    let widths: Vec<u32> = previews.iter().map(|preview| preview.width()).collect();
    assert_eq!(widths, [256, 48, 32, 16]);
    let pixels = canvas_pixels(&previews[0]);
    assert_eq!(pixels.len(), 256 * 256 * 4);
    let center = (128 * 256 + 128) * 4;
    assert_eq!(pixels[center..center + 4], [255, 255, 255, 255]);
    assert!(drawing.draw_previews(|| false).is_none());

    builder.take_file(GlyphFile::Glyph(glyph(folder.path(), "empty.svg", NOTHING)));
    assert!(builder.drawing().unwrap().draw_previews(|| true).is_none());
    let built = builder.snapshot().unwrap().build(&TaskProgress::default());
    assert!(built.unwrap().is_none());
}

#[test]
fn saving_makes_it_the_edited_icon_and_later_changes_are_still_to_save() {
    let folder = tempfile::tempdir().unwrap();
    let mut store = MyIconsStore::new(folder.path());
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));
    builder.change(BuilderChange::Name { name: "  ".into() });

    let snapshot = builder.snapshot().unwrap();
    assert_eq!(snapshot.name, "Folder");
    let icon = snapshot.build(&TaskProgress::default()).unwrap().unwrap();
    let saved = store.save(&snapshot.source, snapshot.style(), &snapshot.name, &icon);
    let saved = saved.unwrap();
    builder.finish_save(&snapshot, saved.clone());
    assert!(!view(&builder).is_dirty);
    assert_eq!(view(&builder).edited_icon, Some(saved.id.clone()));

    // Changed while it was being saved.
    builder.change(BuilderChange::Shape {
        shape: IconShape::Circle,
    });
    builder.finish_save(&snapshot, saved.clone());
    assert!(view(&builder).is_dirty);

    let reopened = IconBuilder::edit(saved);
    assert!(!view(&reopened).is_dirty);
    assert_eq!(reopened.current_style(), *snapshot.style());
}

#[test]
fn renaming_in_the_list_reaches_the_builder_unless_another_name_was_typed() {
    let folder = tempfile::tempdir().unwrap();
    let mut store = MyIconsStore::new(folder.path());
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder.path(), "Folder"));
    let snapshot = builder.snapshot().unwrap();
    let icon = snapshot.build(&TaskProgress::default()).unwrap().unwrap();
    let saved = store
        .save(&snapshot.source, snapshot.style(), "One", &icon)
        .unwrap();
    let mut builder = IconBuilder::edit(saved.clone());

    let renamed = store.rename(&saved, "Two").unwrap();
    builder.follow_rename(&renamed);
    assert_eq!(view(&builder).name, "Two");
    assert!(!view(&builder).is_dirty);

    builder.change(BuilderChange::Name {
        name: "Typed".into(),
    });
    builder.follow_rename(&store.rename(&renamed, "Three").unwrap());
    assert_eq!(view(&builder).name, "Typed");
}

#[test]
fn saved_icon_without_its_source_says_so() {
    let origin = BuiltOrigin {
        source: None,
        style: IconStyle::default(),
        name: "Lost".into(),
        saved_icon: None,
    };
    let builder = IconBuilder::reopen(&origin, None);

    assert_eq!(
        view(&builder).problem,
        Some(BuilderProblem::UnreadableSource)
    );
    assert!(!view(&builder).is_dirty);
}

#[test]
fn files_give_a_glyph_a_choice_or_a_problem() {
    let folder = tempfile::tempdir().unwrap();
    let exe = copy_icon_exe(folder.path(), "tool.exe");
    let text = write_file(folder.path(), "notes.txt", "text");
    let broken = write_file(folder.path(), "broken.svg", "not a drawing");

    let mut builder = IconBuilder::default();
    builder.take_file(read_glyph_file(&text));
    let file = "notes.txt".to_owned();
    assert_eq!(
        view(&builder).problem,
        Some(BuilderProblem::NoIcon { file })
    );
    builder.take_file(read_glyph_file(&broken));
    assert!(view(&builder).problem.is_some());
    match read_glyph_file(&exe) {
        GlyphFile::Glyph(source) => assert_eq!(source.name, "tool"),
        GlyphFile::Module { name, icons } => {
            assert_eq!(name, "tool.exe");
            assert!(icons.len() > 1);
        }
        GlyphFile::Problem(problem) => panic!("{problem:?}"),
    }
}

#[test]
fn built_icon_is_offered_under_its_own_name() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("0123.ico");
    copy_built_icon(&file, folder.path());
    let origin = |saved_icon: Option<String>| BuiltOrigin {
        source: None,
        style: IconStyle::default(),
        name: "Blue Star".into(),
        saved_icon,
    };
    let mut picker = IconPicker::new(folder.path().to_path_buf(), true);
    picker.pick_from_elsewhere(PickerIcon::from_built(file.clone(), origin(None)));

    let tile = &picker.view().icons[0];
    assert_eq!(
        (tile.name.as_str(), tile.badge),
        ("Blue Star", IconBadge::Mine)
    );
    assert_eq!(tile.origin, IconOrigin::Built { is_saved: false });
    let saved = PickerIcon::from_built(file, origin(Some("a1".into())));
    assert_eq!(saved.view().origin, IconOrigin::Built { is_saved: true });

    let recent_icons = RecentIconStore::new(folder.path());
    saved.remember(&recent_icons).unwrap();
    let recent = &recent_icons.list()[0];
    assert_eq!(
        (recent.name.as_str(), &recent.source_path),
        ("Blue Star", &None)
    );
}

fn copy_built_icon(target: &Path, folder: &Path) {
    let mut builder = IconBuilder::default();
    builder.take_built_in(built_in(folder, "Folder"));
    let snapshot = builder.snapshot().unwrap();
    let icon = snapshot.build(&TaskProgress::default()).unwrap().unwrap();
    fs::write(target, icon.icon_file).unwrap();
}
