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
    builder.change(BuilderChange::CenterFill);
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
