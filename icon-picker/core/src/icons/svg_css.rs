//! Rewrites the CSS resvg doesn't read into what it does: `var(--name, fallback)`, which many apps' drawings
//! use, and `color(display-p3 …)`, which Figma exports. Left as they are, both draw black.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::LazyLock;

use regex::{Captures, Regex};

/// `var()` can hold another one as its fallback, up to this many deep.
const MAXIMUM_VARIABLE_DEPTH: usize = 8;

/// Longer values aren't colors or lengths, and copying them at every use could fill the memory.
const MAXIMUM_VARIABLE_LENGTH: usize = 100;

/// Its fallback can hold functions, such as `rgb()` or another `var()`.
static VARIABLE_USE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"var\(\s*(--[\w-]+)\s*(?:,((?:[^()]|\([^()]*\))*))?\)"));
static VARIABLE_DEFINITION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(--[\w-]+)\s*:\s*([^;{}"]+)"#));
static UNDEFINED_DECLARATION: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"[\w-]+\s*:[^;{}]*var\([^;{}]*;?"));
static COLOR_FUNCTION: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?i)color\(\s*(display-p3|srgb)\s+([\d.e+-]+%?)\s+([\d.e+-]+%?)\s+([\d.e+-]+%?)\s*(?:/\s*([\d.e+-]+%?)\s*)?\)",
    )
});

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the pattern is valid")
}

/// The custom properties a document defines, by name. The first definition wins, whatever it applies to.
#[derive(Default)]
pub(super) struct CssVariables<'a>(HashMap<&'a str, &'a str>);

impl<'a> CssVariables<'a> {
    pub(super) fn collect(&mut self, css: &'a str) {
        if !css.contains("--") {
            return;
        }
        for definition in VARIABLE_DEFINITION.captures_iter(css) {
            let (_, [name, value]) = definition.extract();
            let value = value.trim();
            if value.len() <= MAXIMUM_VARIABLE_LENGTH && !value.contains("var(") {
                self.0.entry(name).or_insert(value);
            }
        }
    }

    /// An attribute's value in terms resvg reads, or none when it uses a variable nothing defines: a browser then ignores
    /// the attribute.
    pub(super) fn simplify_attribute<'t>(&self, value: &'t str) -> Option<Cow<'t, str>> {
        Some(self.simplify(value)).filter(|value| !value.contains("var("))
    }

    /// Rules or declarations in terms resvg reads, without those that use a variable nothing defines.
    pub(super) fn simplify_css<'t>(&self, css: &'t str) -> Cow<'t, str> {
        let simplified = self.simplify(css);
        if simplified.contains("var(") {
            Cow::Owned(
                UNDEFINED_DECLARATION
                    .replace_all(&simplified, "")
                    .into_owned(),
            )
        } else {
            simplified
        }
    }

    fn simplify<'t>(&self, css: &'t str) -> Cow<'t, str> {
        let mut simplified = Cow::Borrowed(css);
        for _ in 0..MAXIMUM_VARIABLE_DEPTH {
            if !simplified.contains("var(") {
                break;
            }
            let replaced = VARIABLE_USE.replace_all(&simplified, |variable: &Captures<'_>| {
                let fallback = variable.get(2).map(|fallback| fallback.as_str().trim());
                let value = self.0.get(&variable[1]).copied().or(fallback);
                value.unwrap_or(&variable[0]).to_owned()
            });
            simplified = Cow::Owned(replaced.into_owned());
        }
        if simplified.contains("color(") {
            let replaced = COLOR_FUNCTION.replace_all(&simplified, |color: &Captures<'_>| {
                to_srgb(color).unwrap_or_else(|| color[0].to_owned())
            });
            simplified = Cow::Owned(replaced.into_owned());
        }
        simplified
    }
}

/// A `color()` as `rgba()`, clipped to what sRGB can show, as a browser does on an ordinary screen.
fn to_srgb(color: &Captures<'_>) -> Option<String> {
    let number = |group: usize| -> Option<f32> {
        let text = color.get(group)?.as_str();
        match text.strip_suffix('%') {
            Some(percentage) => Some(percentage.parse::<f32>().ok()? / 100.0),
            None => text.parse().ok(),
        }
    };
    let mut channels = [number(2)?, number(3)?, number(4)?];
    let alpha = if color.get(5).is_some() {
        number(5)?
    } else {
        1.0
    };
    if color[1].eq_ignore_ascii_case("display-p3") {
        let [red, green, blue] = channels.map(decode_gamma);
        channels = [
            1.224_940_2 * red - 0.224_940_2 * green,
            -0.042_056_95 * red + 1.042_056_9 * green,
            -0.019_637_55 * red - 0.078_636_05 * green + 1.098_273_6 * blue,
        ]
        .map(encode_gamma);
    }
    let [red, green, blue] = channels.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round());
    Some(format!(
        "rgba({red},{green},{blue},{})",
        alpha.clamp(0.0, 1.0)
    ))
}

/// Display P3 and sRGB share this curve.
fn decode_gamma(value: f32) -> f32 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encode_gamma(value: f32) -> f32 {
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simplify(definitions: &str, css: &str) -> String {
        let mut variables = CssVariables::default();
        variables.collect(definitions);
        variables.simplify(css).into_owned()
    }

    #[test]
    fn variables_take_their_definition_or_else_their_fallback() {
        let definitions = ":root { --accent: #ff0000; --chained: var(--accent) }";
        for (css, expected) in [
            ("var(--accent, blue)", "#ff0000"),
            (
                "fill:var( --gone , rgb(1, 2, 3) );x:y",
                "fill:rgb(1, 2, 3);x:y",
            ),
            ("var(--gone, var(--also-gone, #123456))", "#123456"),
            ("var(--chained, green)", "green"),
            ("var(--gone)", "var(--gone)"),
        ] {
            assert_eq!(simplify(definitions, css), expected, "{css}");
        }
    }

    #[test]
    fn declarations_using_an_undefined_variable_are_left_out() {
        let variables = CssVariables::default();

        let css =
            variables.simplify_css(".a { fill: var(--gone); stroke: red } .b{color:var(--x)}");

        assert_eq!(css, ".a {  stroke: red } .b{}");
        assert_eq!(variables.simplify_attribute("var(--gone)"), None);
    }

    #[test]
    fn wide_colors_become_srgb() {
        for (css, expected) in [
            ("color(display-p3 1 1 1)", "rgba(255,255,255,1)"),
            ("color(display-p3 0 0 0 / 0.5)", "rgba(0,0,0,0.5)"),
            ("color(display-p3 1.0000 0.0000 0.0000)", "rgba(255,0,0,1)"),
            ("color(srgb 50% 0 1 / 20%)", "rgba(128,0,255,0.2)"),
            ("color(display-p3 a b c)", "color(display-p3 a b c)"),
        ] {
            assert_eq!(simplify("", css), expected, "{css}");
        }
    }
}
