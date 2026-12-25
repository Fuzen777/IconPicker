//! Drawing, cleaning and recoloring SVGs, ported from the WinUI app's SvgTests.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use icon_picker_core::icons::{
    IconSource, IconSourceKind, SvgBox, SvgColors, SvgFile, SvgRendering, analyze_colors,
    create_icon_file, has_visible_pixels, read_ico_image_sizes, render_svg,
};

const SIZE: u32 = 64;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn parse(svg: &str) -> SvgFile {
    SvgFile::parse(svg.trim().as_bytes()).expect("the test SVG parses")
}

/// An SVG with a 10 × 10 viewBox.
fn small_svg(content: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 10 10">{content}</svg>"#
    )
}

/// The red, green, blue and alpha of one pixel.
fn pixel(svg: &SvgFile, x: u32, y: u32) -> [u8; 4] {
    let SvgRendering::Drawn(pixmap) = render_svg(svg, SIZE) else {
        panic!("the SVG draws nothing");
    };
    let color = pixmap.pixel(x, y).unwrap().demultiply();
    [color.red(), color.green(), color.blue(), color.alpha()]
}

fn is_empty(svg: &SvgFile) -> bool {
    matches!(render_svg(svg, SIZE), SvgRendering::Empty)
}

fn file_uri(path: &Path) -> String {
    format!("file:///{}", path.display().to_string().replace('\\', "/"))
}

#[test]
fn wide_drawing_is_centered_with_transparent_padding() {
    let svg = parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect y="-100" width="200" height="300" fill="#ff0000"/></svg>"##,
    );

    assert_eq!(pixel(&svg, 32, 4)[3], 0);
    assert_eq!(pixel(&svg, 32, 32), RED);
    assert_eq!(pixel(&svg, 32, 60)[3], 0);
}

#[test]
fn recoloring_replaces_every_solid_paint() {
    for content in [
        r##"<rect width="10" height="10" fill="#ff0000"/>"##,
        r#"<rect width="10" height="10" style="fill: red; opacity: 1"/>"#,
        r#"<style>.shape { fill: #f00 }</style><rect class="shape" width="10" height="10"/>"#,
        r#"<rect width="10" height="10" fill="currentColor" color="red"/>"#,
        r#"<rect width="10" height="10"/>"#,
        r#"<rect width="10" height="10" fill="context-fill"/>"#,
    ] {
        let svg = parse(&small_svg(content)).recolor("#00ff00");

        assert_eq!(pixel(&svg, 32, 32), GREEN, "{content}");
    }
}

#[test]
fn recoloring_keeps_none_and_gradient_references() {
    let svg = parse(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10">
          <defs><linearGradient id="g"><stop offset="0" stop-color="#0000ff"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs>
          <rect width="10" height="10" fill="url(#g)"/>
          <rect x="10" width="10" height="10" fill="none" stroke="none"/>
        </svg>"##,
    )
    .recolor("#00ff00");

    // The gradient's stops are solid paints, so they are recolored; the empty half stays empty.
    assert_eq!(pixel(&svg, 16, 32), GREEN);
    assert_eq!(pixel(&svg, 48, 32)[3], 0);
}

#[test]
fn pictures_and_drawings_in_other_files_are_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("picture.png");
    fs::write(&picture, common::png(10, [255, 0, 0])).unwrap();
    let other = folder.path().join("other.svg");
    fs::write(
        &other,
        small_svg(r#"<rect id="r" width="10" height="10"/>"#),
    )
    .unwrap();
    let links = [
        file_uri(&picture),
        picture.display().to_string(),
        file_uri(&other),
        other.display().to_string(),
    ];

    for link in links {
        for attribute in ["href", "xlink:href"] {
            let image = format!(r#"<image {attribute}="{link}" width="10" height="10"/>"#);
            assert!(is_empty(&parse(&small_svg(&image))), "{image}");
            let reuse = format!(r#"<use {attribute}="{link}#r"/>"#);
            assert!(is_empty(&parse(&small_svg(&reuse))), "{reuse}");
        }
    }
}

#[test]
fn picture_linked_from_an_embedded_svg_is_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let picture = folder.path().join("picture.png");
    fs::write(&picture, common::png(10, [255, 0, 0])).unwrap();
    let nested = small_svg(&format!(
        r#"<image href="{}" width="10" height="10"/>"#,
        picture.display()
    ));
    let nested = nested
        .replace('<', "%3C")
        .replace('"', "%22")
        .replace('#', "%23");

    let svg = parse(&small_svg(&format!(
        r#"<image href="data:image/svg+xml,{nested}" width="10" height="10"/>"#
    )));

    assert!(is_empty(&svg));
}

#[test]
fn embedded_picture_is_drawn() {
    use base64::Engine;
    let png = base64::engine::general_purpose::STANDARD.encode(common::png(10, [255, 0, 0]));

    let svg = parse(&small_svg(&format!(
        r#"<image href="data:image/png;base64,{png}" width="10" height="10"/>"#
    )));

    assert_eq!(pixel(&svg, 32, 32), RED);
}

#[test]
fn clip_path_in_another_file_is_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let clip = folder.path().join("clip.svg");
    fs::write(
        &clip,
        small_svg(r#"<clipPath id="c"><rect width="1" height="1"/></clipPath>"#),
    )
    .unwrap();

    let svg = parse(&small_svg(&format!(
        r##"<rect width="10" height="10" fill="#0000ff" clip-path="url({}#c)"/>"##,
        file_uri(&clip)
    )));

    // Loaded, the clip would leave only the top-left corner.
    assert_eq!(pixel(&svg, 48, 48), BLUE);
}

#[test]
fn stylesheets_in_other_files_are_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let stylesheet = folder.path().join("red.css");
    fs::write(&stylesheet, "rect { fill: #ff0000 !important; }").unwrap();
    let uri = file_uri(&stylesheet);

    let svg = parse(&format!(
        r##"<?xml-stylesheet type="text/css" href="{uri}"?>{}"##,
        small_svg(&format!(
            r##"<style>@import url("{uri}");</style><rect width="10" height="10" fill="#0000ff"/>"##
        ))
    ));

    assert_eq!(pixel(&svg, 32, 32), BLUE);
    assert!(!svg.to_xml().contains("red.css"));
}

#[test]
fn entity_in_another_file_is_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let entity = folder.path().join("entity.txt");
    fs::write(&entity, "secret").unwrap();
    let svg = format!(
        r#"<!DOCTYPE svg [<!ENTITY outside SYSTEM "{}">]>{}"#,
        file_uri(&entity),
        small_svg("<text>&outside;</text>")
    );

    let is_loaded =
        SvgFile::parse(svg.as_bytes()).is_some_and(|svg| svg.to_xml().contains("secret"));

    assert!(!is_loaded);
}

#[test]
fn web_fonts_scripts_and_event_handlers_are_removed() {
    let svg = parse(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)">
          <style>@font-face { font-family: Web; src: url(file:///C:/Windows/Fonts/arial.ttf); } text { font-family: Web; }</style>
          <script>alert(2)</script>
          <rect width="10" height="10" style="fill: url(http://example.com/paint.svg#p)"/>
        </svg>"#,
    );

    let xml = svg.to_xml();

    for removed in ["@font-face", "script", "onload", "example.com", "arial"] {
        assert!(!xml.contains(removed), "{removed}");
    }
}

#[test]
fn doctype_entities_are_expanded_and_the_doctype_removed() {
    let svg = parse(
        r##"<?xml version="1.0"?>
        <!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd" [
          <!ENTITY red "#ff0000">
        ]>
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="&red;"/></svg>"##,
    );

    assert_eq!(pixel(&svg, 32, 32), RED);
    assert!(!svg.to_xml().contains("DOCTYPE"));
}

#[test]
fn files_in_other_encodings_are_read() {
    let content = |encoding: &str| {
        format!(
            r##"<?xml version="1.0" encoding="{encoding}"?>{}"##,
            small_svg(r##"<title>Créé</title><rect width="10" height="10" fill="#ff0000"/>"##)
        )
    };
    let utf16: Vec<u8> = format!("\u{FEFF}{}", content("utf-16"))
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let latin: Vec<u8> = content("ISO-8859-1")
        .chars()
        .map(|character| character as u8)
        .collect();

    for bytes in [utf16, latin] {
        let svg = SvgFile::parse(&bytes).expect("the encoding is read");
        assert!(svg.to_xml().contains("Créé"));
        assert_eq!(pixel(&svg, 32, 32), RED);
    }
}

#[test]
fn svg_without_a_namespace_is_drawn() {
    let svg =
        parse(r##"<svg viewBox="0 0 10 10"><rect width="10" height="10" fill="#ff0000"/></svg>"##);

    assert_eq!(pixel(&svg, 32, 32), RED);
}

#[test]
fn single_and_several_colors_are_told_apart() {
    let colors = |content: &str| analyze_colors(&parse(&small_svg(content)));

    assert_eq!(
        colors(
            r##"<circle cx="5" cy="5" r="4" fill="#336699"/><rect width="3" height="3" fill="#336699"/>"##
        ),
        SvgColors::Single
    );
    assert_eq!(
        colors(r##"<rect width="10" height="10"/><circle cx="5" cy="5" r="2" fill="#ffffff"/>"##),
        SvgColors::Several
    );
    assert_eq!(
        colors(r#"<rect width="10" height="10" fill="context-fill"/>"#),
        SvgColors::Single
    );
    let mask = r##"<mask id="m"><rect width="10" height="10" fill="white"/><circle cx="5" cy="5" r="3" fill="black"/></mask><rect width="10" height="10" fill="#000" mask="url(#m)"/>"##;
    assert!(parse(&small_svg(mask)).has_mask());
    assert_eq!(colors(mask), SvgColors::Several);
}

#[test]
fn unreadable_files_give_none() {
    for content in [
        "not an svg at all",
        "<html><body/></html>",
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect></svg>"#,
        "",
    ] {
        assert!(SvgFile::parse(content.as_bytes()).is_none(), "{content}");
    }
}

#[test]
fn sprite_sheets_and_invalid_values_draw_nothing() {
    let sprites = parse(
        r#"<svg xmlns="http://www.w3.org/2000/svg"><defs><symbol id="a" viewBox="0 0 10 10"><rect width="10" height="10"/></symbol></defs></svg>"#,
    );
    let invalid = parse(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1e999999" height="-5" viewBox="a b c d"><path d="M 0 0 L x y Z q" stroke-width="NaN" transform="rotate(nope)"/></svg>"#,
    );

    assert!(!has_visible_pixels(&sprites));
    assert!(!has_visible_pixels(&invalid));
}

#[test]
fn documents_too_deep_or_too_large_to_draw_are_unreadable() {
    let nested = |depth: usize, content: &str| {
        small_svg(&format!(
            "{}{content}{}",
            "<g>".repeat(depth),
            "</g>".repeat(depth)
        ))
    };
    let rect = r#"<rect id="r" width="10" height="10"/>"#;
    let chain: String = (1..=2000)
        .map(|index| format!(r##"<use id="a{index}" href="#a{}"/>"##, index - 1))
        .collect();
    let chain = small_svg(&format!(
        r##"<defs><rect id="a0" width="10" height="10"/>{chain}</defs><use href="#a2000"/>"##
    ));
    // Ten copies of ten copies…: a few hundred bytes drawing ten million rectangles.
    let expanding = |copy: fn(usize) -> String, last: &str| {
        let levels: String = (1..=7)
            .map(|level| format!(r#"<g id="a{level}">{}</g>"#, copy(level - 1).repeat(10)))
            .collect();
        small_svg(&format!(
            r#"<defs><rect id="a0" width="1" height="1"/>{levels}</defs>{last}"#
        ))
    };
    let expanding_uses = expanding(
        |level| format!(r##"<use href="#a{level}"/>"##),
        r##"<use href="#a7"/>"##,
    );
    let looped = small_svg(r##"<g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g>"##);

    for svg in [nested(2000, rect), chain, expanding_uses, looped] {
        assert!(SvgFile::parse(svg.as_bytes()).is_none());
    }
    // As deep as is allowed, on a test thread's 2 MB stack.
    for depth in [100, 250] {
        let reasonable = nested(
            depth,
            &format!(r##"{rect}<use href="#r"/><use href="#r"/>"##),
        );
        let is_drawn = SvgFile::parse(reasonable.as_bytes()).map(|svg| has_visible_pixels(&svg));
        assert!(is_drawn.unwrap_or(depth > 250), "{depth}");
    }
}

#[test]
fn chained_patterns_and_masks_never_take_long() {
    let chained = |element: &str, property: &str| {
        let levels: String = (1..=8)
            .map(|level| {
                let shape = format!(
                    r##"<rect width="10" height="10" {property}="url(#a{})"/>"##,
                    level - 1
                );
                format!(
                    r#"<{element} id="a{level}" width="1" height="1">{}</{element}>"#,
                    shape.repeat(10)
                )
            })
            .collect();
        small_svg(&format!(
            r##"<defs><{element} id="a0" width="1" height="1"><rect width="10" height="10" fill="red"/></{element}>{levels}</defs><rect width="10" height="10" {property}="url(#a8)"/>"##
        ))
    };

    for svg in [chained("pattern", "fill"), chained("mask", "mask")] {
        let start = Instant::now();
        if let Some(svg) = SvgFile::parse(svg.as_bytes()) {
            render_svg(&svg, 256);
        }
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}

#[test]
fn view_box_or_size_is_read() {
    let view_box = |attributes: &str| {
        parse(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}/>"#
        ))
        .view_box()
    };
    let size = |width, height| SvgBox { width, height };

    assert_eq!(
        view_box(r#"width="10" height="10" viewBox="0 0 48 24""#),
        Some(size(48.0, 24.0))
    );
    assert_eq!(
        view_box(r#"width="1in" height="48pt""#),
        Some(size(96.0, 64.0))
    );
    assert_eq!(view_box(r#"width="100%""#), None);
    assert!(size(100.0, 97.0).is_nearly_square());
    assert!(!size(48.0, 24.0).is_nearly_square());
}

#[test]
fn conversion_gives_every_size_and_refuses_empty_svgs() {
    let folder = tempfile::tempdir().unwrap();
    let source = |name: &str, content: &str| {
        let path = folder.path().join(name);
        fs::write(&path, small_svg(content)).unwrap();
        IconSource {
            path,
            kind: IconSourceKind::Vector,
            icon_index: 0,
        }
    };

    let icon = create_icon_file(&source("logo.svg", r#"<rect width="10" height="10"/>"#)).unwrap();

    let sizes = [256, 128, 64, 48, 32, 24, 16].map(|size| (size, size));
    assert_eq!(read_ico_image_sizes(&icon).unwrap(), sizes);
    assert!(create_icon_file(&source("empty.svg", "")).is_err());
}

#[test]
fn variables_and_wide_colors_are_drawn() {
    for content in [
        r#"<rect width="10" height="10" fill="var(--gone, #ff0000)"/>"#,
        r#"<style>:root { --shape: #ff0000 }</style><rect width="10" height="10" style="fill: var(--shape)"/>"#,
        r##"<g fill="#ff0000"><rect width="10" height="10" fill="var(--gone)"/></g>"##,
        r#"<rect width="10" height="10" fill="blue" style="fill:blue;fill:color(display-p3 1 0 0);fill-opacity:1"/>"#,
    ] {
        let svg = parse(&small_svg(content));

        assert_eq!(pixel(&svg, 32, 32), RED, "{content}");
        assert_eq!(pixel(&svg.recolor("#00ff00"), 32, 32), GREEN, "{content}");
    }
}

#[test]
fn variable_holding_another_files_address_is_cleaned() {
    let svg = parse(&small_svg(
        r#"<rect width="10" height="10" fill="var(--gone, url(http://example.com/a.svg#p))"/>"#,
    ));

    assert!(!svg.to_xml().contains("example.com"));
}
