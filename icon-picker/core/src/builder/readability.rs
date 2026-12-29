//! Whether a glyph can be seen on what is behind it, and the shades that make sure it can.

use super::glyph::Glyph;
use crate::colors::{Rgb, contrast, distance, format, ok_lab, parse};

/// The least contrast the WCAG asks of shapes, which keeps white on Windows' blue.
pub(super) const LEAST_CONTRAST: f64 = 3.0;

/// The contrast aimed at for a glyph given a shade of what is behind it, the WCAG's for text.
const EMBLEM_CONTRAST: f64 = 4.5;

/// How far apart two colors must be, in OKLab, to be told apart whatever their contrast: orange on blue shows.
const LEAST_COLOR_DISTANCE: f64 = 0.25;

/// A glyph hardly shows when less of it than this can be seen.
const LEAST_SHOWN_SHARE: f64 = 0.1;

/// How much of a glyph a background chosen for it has to show.
const WANTED_SHOWN_SHARE: f64 = 0.5;

/// How much of a glyph's visible part must be opaque for it to hide what it covers.
const OPAQUE_SHARE: f64 = 0.95;

/// How far from gray a color must be, in OKLab, to have shades of its own.
const LEAST_CHROMA: f64 = 0.04;

/// The size glyphs are drawn at to look at their colors.
const SAMPLE_SIZE: u32 = 48;

/// How much darker or lighter each shade tried is than the one before.
const SHADE_STEP: f64 = 0.05;

/// A glyph's own colors, as a small drawing of it shows them.
#[derive(Debug, Clone, Default)]
pub struct GlyphTones {
    /// Each visible pixel's color, and how opaque it is.
    pixels: Vec<(Rgb, f64)>,
    /// It has no holes to see through, as a photo.
    is_opaque: bool,
}

impl GlyphTones {
    /// Nothing when it can't be drawn.
    pub fn measure(glyph: &dyn Glyph) -> Self {
        let Some(drawing) = glyph.render(SAMPLE_SIZE) else {
            return Self::default();
        };
        let width = drawing.width() as usize;
        let (mut left, mut right, mut top, mut bottom) = (width, 0, usize::MAX, 0);
        let mut pixels = Vec::new();
        for (index, pixel) in drawing.pixels().iter().enumerate() {
            if pixel.alpha() < 16 {
                continue;
            }
            let (x, y) = (index % width, index / width);
            (left, right) = (left.min(x), right.max(x + 1));
            (top, bottom) = (top.min(y), bottom.max(y + 1));
            let color = pixel.demultiply();
            let rgb =
                [color.red(), color.green(), color.blue()].map(|part| f64::from(part) / 255.0);
            pixels.push((rgb, f64::from(pixel.alpha()) / 255.0));
        }
        let area = right.saturating_sub(left) * bottom.saturating_sub(top);
        let covered: f64 = pixels.iter().map(|(_, alpha)| alpha).sum();
        Self {
            is_opaque: area > 0 && covered >= area as f64 * OPAQUE_SHARE,
            pixels,
        }
    }

    pub fn is_opaque(&self) -> bool {
        self.is_opaque
    }

    fn average(&self) -> Rgb {
        let total: f64 = self.pixels.iter().map(|(_, alpha)| alpha).sum();
        let mut sum = [0.0; 3];
        for (color, alpha) in &self.pixels {
            for (sum, part) in sum.iter_mut().zip(color) {
                *sum += part * alpha;
            }
        }
        sum.map(|part| part / total.max(f64::EPSILON))
    }
}

/// What a glyph is drawn with.
pub(super) enum Ink<'a> {
    /// The one color it was given.
    Color(&'a str),
    Own(&'a GlyphTones),
}

impl Ink<'_> {
    /// How much of the glyph can be seen on a color, from 0 to 1. All of one with nothing visible.
    fn shown_share(&self, ground: Rgb) -> f64 {
        match self {
            Self::Color(color) => {
                let shows = contrast(parse(color), ground) >= LEAST_CONTRAST;
                f64::from(u8::from(shows))
            }
            Self::Own(tones) => {
                let ground_lab = ok_lab(ground);
                let (mut shown, mut total) = (0.0, 0.0);
                for &(color, alpha) in &tones.pixels {
                    total += alpha;
                    if contrast(color, ground) >= LEAST_CONTRAST
                        || distance(ok_lab(color), ground_lab) >= LEAST_COLOR_DISTANCE
                    {
                        shown += alpha;
                    }
                }
                if total == 0.0 { 1.0 } else { shown / total }
            }
        }
    }

    pub fn hardly_shows_on(&self, ground: &str) -> bool {
        self.shown_share(parse(ground)) < LEAST_SHOWN_SHARE
    }

    /// The color for the glyph to show on a ground: the nearest darker or lighter shade of its own, or a shade of the ground for
    /// a white, a gray or a black one, whose shades would only be grays.
    pub fn readable_color(&self, ground: &str) -> String {
        let own = match self {
            Self::Color(color) => parse(color),
            Self::Own(tones) => tones.average(),
        };
        let [_, green_red, blue_yellow] = ok_lab(own);
        if green_red.hypot(blue_yellow) < LEAST_CHROMA {
            return emblem_shade(ground);
        }
        let ground_color = parse(ground);
        let mut readable =
            shades(own).filter(|shade| contrast(*shade, ground_color) >= LEAST_CONTRAST);
        readable.next().map_or_else(|| emblem_shade(ground), format)
    }

    /// The nearest darker or lighter shade of a color the glyph shows on, or the best there is.
    pub fn readable_ground(&self, ground: &str) -> String {
        let ground = parse(ground);
        let mut best = (self.shown_share(ground), ground);
        for shade in shades(ground) {
            let share = self.shown_share(shade);
            if share > best.0 {
                best = (share, shade);
            }
            if share >= WANTED_SHOWN_SHARE {
                break;
            }
        }
        format(best.1)
    }
}

/// A darker shade of a color that shows on it, or a lighter one when it is dark itself.
pub(super) fn emblem_shade(ground: &str) -> String {
    let ground = parse(ground);
    let is_dark = contrast([0.0; 3], ground) < EMBLEM_CONTRAST;
    // A yellow only made darker turns olive, where a stronger one gives a brown.
    let strongest = ground.into_iter().fold(0.0, f64::max).max(0.01);
    let vivid = ground.map(|part| part * part / strongest);
    let shade = (1..=20).map(|step| {
        let amount = f64::from(step) * SHADE_STEP;
        if is_dark {
            lighter(ground, amount)
        } else {
            darker(vivid, amount)
        }
    });
    let end = if is_dark { [1.0; 3] } else { [0.0; 3] };
    let mut readable =
        shade.filter(|shade| contrast(readable_digits(*shade), ground) >= EMBLEM_CONTRAST);
    format(readable.next().unwrap_or(end))
}

/// The contrast between a color and white.
pub(super) fn contrast_with_white(color: &str) -> f64 {
    contrast([1.0; 3], parse(color))
}

/// A color's shades, the nearest first.
fn shades(color: Rgb) -> impl Iterator<Item = Rgb> {
    (1..=20).flat_map(move |step| {
        let amount = f64::from(step) * SHADE_STEP;
        [darker(color, amount), lighter(color, amount)].map(readable_digits)
    })
}

fn darker(color: Rgb, amount: f64) -> Rgb {
    color.map(|part| part * (1.0 - amount))
}

fn lighter(color: Rgb, amount: f64) -> Rgb {
    color.map(|part| part + (1.0 - part) * amount)
}

/// The color as its #RRGGBB says it, so rounding can't take it under a contrast it was chosen for.
fn readable_digits(color: Rgb) -> Rgb {
    color.map(|part| (part * 255.0).round() / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::relative_luminance;

    #[test]
    fn emblem_is_a_shade_that_shows_on_its_ground() {
        for ground in [
            "#FFD75E", "#3B8EE0", "#8E63C7", "#000000", "#FFFFFF", "#767676",
        ] {
            let shade = emblem_shade(ground);
            let reached = contrast(parse(&shade), parse(ground));
            assert!(reached >= LEAST_CONTRAST, "{shade} on {ground}: {reached}");
        }
        let on_yellow = parse(&emblem_shade("#FFD75E"));
        assert!(
            on_yellow[0] > on_yellow[2] * 2.0,
            "still a yellow: {on_yellow:?}"
        );
        assert!(relative_luminance(parse(&emblem_shade("#202020"))) > 0.1);
    }

    #[test]
    fn readable_ground_is_the_nearest_shade() {
        let white = Ink::Color("#FFFFFF");
        assert!(white.hardly_shows_on("#F5E9C8") && !white.hardly_shows_on("#0078D4"));
        assert_eq!(white.readable_ground("#0078D4"), "#0078D4");
        let ground = white.readable_ground("#F5E9C8");
        let reached = contrast(parse(&ground), [1.0; 3]);
        assert!((3.0..3.7).contains(&reached), "{ground}: {reached}");
        let black = Ink::Color("#000000");
        assert!(!black.hardly_shows_on(&black.readable_ground("#101010")));
    }

    #[test]
    fn icon_is_given_a_shade_of_its_own_color_or_of_its_ground() {
        for (color, ground) in [
            ("#2B88D8", "#0078D4"),
            ("#FFFFFF", "#F5E9C8"),
            ("#000000", "#101010"),
        ] {
            let fixed = Ink::Color(color).readable_color(ground);
            assert!(
                !Ink::Color(&fixed).hardly_shows_on(ground),
                "{color} on {ground}: {fixed}"
            );
        }
        let blue = parse(&Ink::Color("#2B88D8").readable_color("#0078D4"));
        assert!(blue[2] > blue[0], "still a blue: {blue:?}");
        assert_eq!(
            Ink::Color("#FFFFFF").readable_color("#F5E9C8"),
            emblem_shade("#F5E9C8")
        );
    }

    #[test]
    fn pictures_show_by_contrast_or_by_color() {
        let tones = |pixels: &[(&str, f64)]| GlyphTones {
            pixels: pixels
                .iter()
                .map(|(color, alpha)| (parse(color), *alpha))
                .collect(),
            is_opaque: false,
        };
        let orange = tones(&[("#FF8C00", 1.0)]);
        assert!(!Ink::Own(&orange).hardly_shows_on("#0078D4"));
        let pale = tones(&[("#FFFFFF", 1.0), ("#F0F0F0", 0.5)]);
        assert!(Ink::Own(&pale).hardly_shows_on("#FFFFFF"));
        let outlined = tones(&[("#FFFFFF", 4.0), ("#000000", 1.0)]);
        assert!(!Ink::Own(&outlined).hardly_shows_on("#FFFFFF"));
        assert!(!Ink::Own(&tones(&[])).hardly_shows_on("#FFFFFF"));
    }
}
