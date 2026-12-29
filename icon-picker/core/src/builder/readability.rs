//! Whether a glyph can be seen on what is behind it, and the shades that make sure it can.

use super::glyph::Glyph;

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

/// The size glyphs are drawn at to look at their colors.
const SAMPLE_SIZE: u32 = 48;

/// How much darker or lighter each shade tried is than the one before.
const SHADE_STEP: f64 = 0.05;

type Rgb = [f64; 3];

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

/// The WCAG's contrast between two colors, from 1 to 21.
fn contrast(one: Rgb, other: Rgb) -> f64 {
    let (one, other) = (relative_luminance(one), relative_luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// How much light a color gives off, from 0 for black to 1 for white, as the WCAG defines it.
fn relative_luminance(color: Rgb) -> f64 {
    let [red, green, blue] = color.map(linear);
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn linear(part: f64) -> f64 {
    if part <= 0.04045 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

/// The color in OKLab, where distances are close to how different colors look.
fn ok_lab(color: Rgb) -> Rgb {
    let [red, green, blue] = color.map(linear);
    let long = (0.412_221_470_8 * red + 0.536_332_536_3 * green + 0.051_445_994_6 * blue).cbrt();
    let medium = (0.211_903_498_2 * red + 0.680_699_545_1 * green + 0.107_396_956_6 * blue).cbrt();
    let short = (0.088_302_461_9 * red + 0.281_718_837_6 * green + 0.629_978_700_5 * blue).cbrt();
    [
        0.210_454_255_3 * long + 0.793_617_785 * medium - 0.004_072_046_8 * short,
        1.977_998_495_1 * long - 2.428_592_205 * medium + 0.450_593_709_9 * short,
        0.025_904_037_1 * long + 0.782_771_766_2 * medium - 0.808_675_766 * short,
    ]
}

fn distance(one: Rgb, other: Rgb) -> f64 {
    let squares = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one - other).powi(2));
    squares.sum::<f64>().sqrt()
}

/// Black for one that isn't #RRGGBB.
fn parse(color: &str) -> Rgb {
    let digits = color.trim_start_matches('#');
    [0, 2, 4].map(|start| {
        let digits = digits.get(start..start + 2).unwrap_or("00");
        f64::from(u8::from_str_radix(digits, 16).unwrap_or(0)) / 255.0
    })
}

fn format(color: Rgb) -> String {
    let [red, green, blue] = color.map(|part| (part * 255.0).round() as u8);
    format!("#{red:02X}{green:02X}{blue:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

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
