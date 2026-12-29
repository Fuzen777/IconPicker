//! How colors compare: the contrast the WCAG measures, and how different they look.

/// Red, green and blue, each from 0 to 1.
pub(crate) type Rgb = [f64; 3];

/// The WCAG's contrast between two colors, from 1 to 21.
pub(crate) fn contrast(one: Rgb, other: Rgb) -> f64 {
    let (one, other) = (relative_luminance(one), relative_luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// How much light a color gives off, from 0 for black to 1 for white, as the WCAG defines it.
pub(crate) fn relative_luminance(color: Rgb) -> f64 {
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
pub(crate) fn ok_lab(color: Rgb) -> Rgb {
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

pub(crate) fn distance(one: Rgb, other: Rgb) -> f64 {
    let squares = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one - other).powi(2));
    squares.sum::<f64>().sqrt()
}

/// Black for one that isn't #RRGGBB.
pub(crate) fn parse(color: &str) -> Rgb {
    let digits = color.trim_start_matches('#');
    [0, 2, 4].map(|start| {
        let digits = digits.get(start..start + 2).unwrap_or("00");
        f64::from(u8::from_str_radix(digits, 16).unwrap_or(0)) / 255.0
    })
}

pub(crate) fn format(color: Rgb) -> String {
    let [red, green, blue] = color.map(|part| (part * 255.0).round() as u8);
    format!("#{red:02X}{green:02X}{blue:02X}")
}
