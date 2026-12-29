//! What goes behind an icon where the app shows it, so its outer edge can be seen in the light theme and in the dark one. Only
//! the app's own window changes, never the icon.

use resvg::tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, PremultipliedColorU8, Transform,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::source::IconSourceError;
use crate::colors::{Rgb, contrast, ok_lab};

/// What the page shows icons on: `card` in `src/index.css`, over what is under it.
const LIGHT_CARD: Rgb = [0.988; 3];
const DARK_CARD: Rgb = [0.106; 3];
/// What it shows an icon on that would vanish there: `backdrop-light`, `backdrop-dark` and `backdrop-gray`.
const LIGHT: Rgb = [0.953; 3];
const DARK: Rgb = [0.125; 3];
const GRAY: Rgb = [0.502; 3];

/// An edge can be told from what is behind it from this contrast on, less than the WCAG's 3 for shapes: a light gray icon on
/// white is pale, but there.
const VISIBLE_CONTRAST: f64 = 2.0;
/// With a clearly different color, less is enough: a yellow folder on white.
const VISIBLE_COLOR_CONTRAST: f64 = 1.2;
const VISIBLE_COLOR_DISTANCE: f64 = 0.1;

/// How much of the edge has to be seen for the theme's own card to stay.
const ENOUGH_OF_EDGE: f64 = 0.6;
/// How much of it the opposite theme's has to show, or gray is tried too.
const MOST_OF_EDGE: f64 = 0.85;
/// How much more another backdrop has to show to be worth it.
const WORTH_CHANGING: f64 = 0.15;

/// The least opaque a pixel can be to count, in a picture with nothing more solid.
const FAINT_ALPHA: u8 = 16;

/// How much of its plate an icon takes, and how round the plate's corners are, as shares of its side.
const PLATE_ICON_SHARE: f32 = 0.84;
const PLATE_RADIUS_SHARE: f32 = 0.14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Backdrop {
    /// The theme's own card: the icon shows on it.
    #[default]
    Own,
    /// The other theme's.
    Opposite,
    /// Where both the light and the dark parts of an edge show.
    Gray,
}

/// What an icon is shown on, in each theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Backdrops {
    pub in_light: Backdrop,
    pub in_dark: Backdrop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Backdrops {
    /// The ones an icon's outer edge shows on: its outline when it has one, or else its shape, or the glyph itself without any.
    pub fn of(icon: &Pixmap) -> Self {
        let edge = outer_edge(icon);
        Self {
            in_light: choose(&edge, LIGHT_CARD, DARK),
            in_dark: choose(&edge, DARK_CARD, LIGHT),
        }
    }

    /// The theme's own for a PNG that can't be read.
    pub fn of_png(png: &[u8]) -> Self {
        let icon = Pixmap::decode_png(png);
        icon.as_ref().map(Self::of).unwrap_or_default()
    }

    pub fn within(self, theme: Theme) -> Backdrop {
        match theme {
            Theme::Light => self.in_light,
            Theme::Dark => self.in_dark,
        }
    }

    /// As two bytes, light then dark, for the page to read after a picture's pixels.
    pub fn to_bytes(self) -> [u8; 2] {
        [self.in_light as u8, self.in_dark as u8]
    }
}

/// An icon's PNG, drawn by `render` within a number of pixels, on a small plate when it would vanish in that theme.
pub fn render_on_plate(
    size: u32,
    theme: Theme,
    render: impl Fn(u32) -> Result<Vec<u8>, IconSourceError>,
) -> Result<Vec<u8>, IconSourceError> {
    let png = render(size)?;
    let Ok(icon) = Pixmap::decode_png(&png) else {
        return Ok(png);
    };
    let plate = match (Backdrops::of(&icon).within(theme), theme) {
        (Backdrop::Own, _) => return Ok(png),
        (Backdrop::Opposite, Theme::Light) => DARK,
        (Backdrop::Opposite, Theme::Dark) => LIGHT,
        (Backdrop::Gray, _) => GRAY,
    };
    // Drawn again smaller rather than shrunk, so it stays sharp.
    let smaller = render(((size as f32 * PLATE_ICON_SHARE) as u32).max(1))?;
    let plated = Pixmap::decode_png(&smaller)
        .ok()
        .and_then(|icon| put_on_plate(&icon, plate)?.encode_png().ok());
    Ok(plated.unwrap_or(png))
}

fn put_on_plate(icon: &Pixmap, color: Rgb) -> Option<Pixmap> {
    let side = (icon.width().max(icon.height()) as f32 / PLATE_ICON_SHARE).round();
    let mut plate = Pixmap::new(side as u32, side as u32)?;
    let radius = side * PLATE_RADIUS_SHARE;
    let mut path = PathBuilder::new();
    path.move_to(radius, 0.0);
    // Clockwise, each side then its corner.
    for (corner, end) in [
        ((side, 0.0), (side, radius)),
        ((side, side), (side - radius, side)),
        ((0.0, side), (0.0, side - radius)),
        ((0.0, 0.0), (radius, 0.0)),
    ] {
        let start = match corner {
            (x, y) if x > 0.0 && y == 0.0 => (side - radius, 0.0),
            (x, y) if x > 0.0 && y > 0.0 => (side, side - radius),
            (_, y) if y > 0.0 => (radius, side),
            _ => (0.0, radius),
        };
        path.line_to(start.0, start.1);
        path.quad_to(corner.0, corner.1, end.0, end.1);
    }
    path.close();
    let [red, green, blue] = color.map(|part| part as f32);
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba(red, green, blue, 1.0)?);
    let whole = Transform::identity();
    plate.fill_path(&path.finish()?, &paint, FillRule::Winding, whole, None);
    let room = |length: u32| ((side - length as f32) / 2.0).floor() as i32;
    let (left, top) = (room(icon.width()), room(icon.height()));
    plate.draw_pixmap(
        left,
        top,
        icon.as_ref(),
        &PixmapPaint::default(),
        whole,
        None,
    );
    Some(plate)
}

/// The colors of the solid pixels next to what is around an icon. Soft edges and shadows are looked past, holes left out, and a
/// picture with no transparency goes by its border.
fn outer_edge(icon: &Pixmap) -> Vec<PremultipliedColorU8> {
    let (width, height) = (icon.width() as usize, icon.height() as usize);
    let pixels = icon.pixels();
    let most = pixels.iter().map(|pixel| pixel.alpha()).max().unwrap_or(0);
    let solid = (most / 2).max(FAINT_ALPHA);
    let mut is_seen = vec![false; pixels.len()];
    let mut edge = Vec::new();
    let mut waiting = Vec::new();
    let mut reach = |index: usize, waiting: &mut Vec<usize>| {
        if std::mem::replace(&mut is_seen[index], true) {
            return;
        }
        if pixels[index].alpha() >= solid {
            edge.push(pixels[index]);
        } else {
            waiting.push(index);
        }
    };
    for x in 0..width {
        reach(x, &mut waiting);
        reach((height - 1) * width + x, &mut waiting);
    }
    for y in 0..height {
        reach(y * width, &mut waiting);
        reach(y * width + width - 1, &mut waiting);
    }
    while let Some(index) = waiting.pop() {
        let (x, y) = (index % width, index / width);
        if x > 0 {
            reach(index - 1, &mut waiting);
        }
        if x + 1 < width {
            reach(index + 1, &mut waiting);
        }
        if y > 0 {
            reach(index - width, &mut waiting);
        }
        if y + 1 < height {
            reach(index + width, &mut waiting);
        }
    }
    edge
}

fn choose(edge: &[PremultipliedColorU8], own: Rgb, opposite: Rgb) -> Backdrop {
    let on_own = seen_share(edge, own);
    if on_own >= ENOUGH_OF_EDGE {
        return Backdrop::Own;
    }
    let on_opposite = seen_share(edge, opposite);
    let on_gray = seen_share(edge, GRAY);
    let (best, share) = if on_opposite >= MOST_OF_EDGE || on_opposite >= on_gray {
        (Backdrop::Opposite, on_opposite)
    } else {
        (Backdrop::Gray, on_gray)
    };
    if share >= on_own + WORTH_CHANGING {
        best
    } else {
        Backdrop::Own
    }
}

/// How much of an edge can be seen on a color, from 0 to 1. All of an empty one.
fn seen_share(edge: &[PremultipliedColorU8], ground: Rgb) -> f64 {
    let ground_lab = ok_lab(ground);
    let is_seen = |pixel: &&PremultipliedColorU8| {
        let behind = 1.0 - f64::from(pixel.alpha()) / 255.0;
        let own = [pixel.red(), pixel.green(), pixel.blue()].map(|part| f64::from(part) / 255.0);
        let shown: Rgb = std::array::from_fn(|part| own[part] + ground[part] * behind);
        let reached = contrast(shown, ground);
        reached >= VISIBLE_CONTRAST
            || (reached >= VISIBLE_COLOR_CONTRAST && {
                let shown = ok_lab(shown);
                (shown[1] - ground_lab[1]).hypot(shown[2] - ground_lab[2]) >= VISIBLE_COLOR_DISTANCE
            })
    };
    if edge.is_empty() {
        return 1.0;
    }
    edge.iter().filter(is_seen).count() as f64 / edge.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons::{SvgFile, SvgRendering, render_svg};

    fn backdrops(drawing: &str) -> (Backdrop, Backdrop) {
        let of = Backdrops::of(&draw(drawing, 96));
        (of.in_light, of.in_dark)
    }

    fn draw(drawing: &str, size: u32) -> Pixmap {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">{drawing}</svg>"#
        );
        match render_svg(&SvgFile::parse(svg.as_bytes()).unwrap(), size) {
            SvgRendering::Drawn(picture) => picture,
            _ => panic!("{drawing} isn't drawn"),
        }
    }

    #[test]
    fn the_outline_counts_or_else_the_shape() {
        use Backdrop::{Gray, Opposite, Own};
        let outlined = r##"<rect x="7" y="7" width="86" height="86" rx="15" fill="#000" stroke="#fff" stroke-width="5"/>"##;
        assert_eq!(backdrops(outlined), (Opposite, Own));
        let black = r##"<rect x="4" y="4" width="92" height="92" rx="15" fill="#000"/>"##;
        assert_eq!(backdrops(black), (Own, Opposite));
        // What is inside doesn't matter, nor do holes.
        let inside = r##"<path d="M4 4h92v92H4zM30 30v40h40V30z" fill="#000"/><path d="M40 40h20v20H40z" fill="#fff"/>"##;
        assert_eq!(backdrops(inside), (Own, Opposite));
        let halves =
            r##"<path d="M4 4h46v92H4z" fill="#fff"/><path d="M50 4h46v92H50z" fill="#000"/>"##;
        assert_eq!(backdrops(halves), (Gray, Gray));
    }

    #[test]
    fn colors_and_grays_that_show_keep_the_themes_own() {
        let square = |color: &str| {
            backdrops(&format!(
                r#"<rect x="4" y="4" width="92" height="92" fill="{color}"/>"#
            ))
        };
        for color in [
            "#0078d4", "#c42b1c", "#107c10", "#808080", "#e8a33d", "#8764b8", "#ffe08a",
        ] {
            assert_eq!(square(color), (Backdrop::Own, Backdrop::Own), "{color}");
        }
        assert_eq!(square("#fafafa").0, Backdrop::Opposite);
        assert_eq!(square("#1b1b1b").1, Backdrop::Opposite);
    }

    #[test]
    fn soft_edges_are_looked_past_and_whole_pictures_go_by_their_border() {
        let shadow = r##"<rect width="100" height="100" fill="#000" fill-opacity=".2"/><rect x="20" y="20" width="60" height="60" fill="#fff"/>"##;
        assert_eq!(backdrops(shadow).0, Backdrop::Opposite);
        let photo = r##"<rect width="100" height="100" fill="#fff"/><rect x="20" y="20" width="60" height="60" fill="#000"/>"##;
        assert_eq!(backdrops(photo), (Backdrop::Opposite, Backdrop::Own));
        let faint =
            r##"<rect x="20" y="20" width="60" height="60" fill="#000" fill-opacity=".1"/>"##;
        assert_eq!(
            backdrops(faint).1,
            Backdrop::Own,
            "no backdrop shows it better"
        );
        let empty = Pixmap::new(16, 16).unwrap();
        assert_eq!(Backdrops::of(&empty), Backdrops::default());
    }

    #[test]
    fn plate_is_added_only_where_an_icon_would_vanish() {
        let white = r##"<circle cx="50" cy="50" r="48" fill="#fff"/>"##;
        let render = |size: u32| Ok(draw(white, size).encode_png().unwrap());
        let on = |theme| Pixmap::decode_png(&render_on_plate(64, theme, render).unwrap()).unwrap();
        assert_eq!(on(Theme::Dark).encode_png().unwrap(), render(64).unwrap());
        let plated = on(Theme::Light);
        assert!((62..=64).contains(&plated.width()), "{}", plated.width());
        let color = |x: u32, y: u32| plated.pixel(x, y).unwrap().demultiply();
        assert_eq!(color(0, 0).alpha(), 0, "round corners");
        assert_eq!((color(1, 32).red(), color(1, 32).alpha()), (32, 255));
        assert_eq!(color(32, 32).red(), 255);
    }
}
