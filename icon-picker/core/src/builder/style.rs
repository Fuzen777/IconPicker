//! How a built icon looks.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::readability::{LEAST_CONTRAST, contrast_with_white, emblem_shade};

pub const MINIMUM_SCALE: f64 = 0.4;
pub const MAXIMUM_SCALE: f64 = 1.0;
pub const MINIMUM_FILL_ZOOM: f64 = 1.0;
pub const MAXIMUM_FILL_ZOOM: f64 = 3.0;
pub const MAXIMUM_OUTLINE_THICKNESS: f64 = 0.1;

/// A glyph can be a small badge on a folder.
const MINIMUM_FOLDER_SCALE: f64 = 0.25;

/// The front of Windows' own folder.
pub const FOLDER_YELLOW: &str = "#FFD75E";

/// How far down the folder the glyph's center sits until it is moved: the middle of its front panel.
pub(super) const FOLDER_EMBLEM_CENTER: f64 = 0.58;

/// What a built icon's glyph sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum IconShape {
    #[default]
    None,
    Square,
    Rounded,
    Circle,
    /// Windows' own folder, with the glyph on its front as an emblem. It has a color of its own.
    Folder,
}

impl IconShape {
    /// The glyph fills the icon with no background, and sits well inside a shape or on the folder's front.
    pub fn default_scale(self) -> f64 {
        match self {
            Self::None => 1.0,
            Self::Folder => 0.55,
            Self::Square | Self::Rounded | Self::Circle => 0.6,
        }
    }

    /// The smallest the glyph can be on it.
    pub fn minimum_scale(self) -> f64 {
        match self {
            Self::Folder => MINIMUM_FOLDER_SCALE,
            Self::None | Self::Square | Self::Rounded | Self::Circle => MINIMUM_SCALE,
        }
    }

    /// Whether the background color is used. The outline and Fill Shape need it too.
    pub fn uses_background_color(self) -> bool {
        !matches!(self, Self::None | Self::Folder)
    }
}

/// A glyph's color, the shape behind it, how much of the shape the glyph fills, and the shape's outline. Colors are #RRGGBB.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct IconStyle {
    /// The color an SVG drawn in one color is recolored to, or none to keep its colors.
    pub icon_color: Option<String>,
    pub shape: IconShape,
    pub background_color: String,
    /// How much of the icon the glyph fills, from the shape's `minimum_scale` to `MAXIMUM_SCALE`.
    pub icon_scale: f64,
    /// Whether the glyph covers the shape instead, clipped to it (cropped, centered, keeping its proportions).
    pub fill_shape: bool,
    /// With `fill_shape`, how far the glyph is zoomed in: 1 just covers the shape, up to `MAXIMUM_FILL_ZOOM`.
    pub fill_zoom: f64,
    pub outline_color: String,
    /// As a share of the icon's side, up to `MAXIMUM_OUTLINE_THICKNESS`; 0 draws none.
    pub outline_thickness: f64,
    /// With `fill_shape`, how far the glyph is moved right from the center (left when negative), as a share of the shape's
    /// side; kept within `fill_pan_limits` so it always covers the shape.
    pub fill_offset_x: f64,
    /// The same, downward.
    pub fill_offset_y: f64,
    /// The folder's color, or none for Windows' yellow.
    pub folder_color: Option<String>,
    /// How far the glyph is moved right from its place on the folder (left when negative), as a share of the icon's side. Drawn
    /// within `with_clamped_folder_offset`.
    pub folder_offset_x: f64,
    /// The same, downward.
    pub folder_offset_y: f64,
}

impl Default for IconStyle {
    fn default() -> Self {
        Self {
            icon_color: None,
            shape: IconShape::None,
            background_color: "#0078D4".to_owned(),
            icon_scale: IconShape::None.default_scale(),
            fill_shape: false,
            fill_zoom: MINIMUM_FILL_ZOOM,
            outline_color: "#FFFFFF".to_owned(),
            outline_thickness: 0.0,
            fill_offset_x: 0.0,
            fill_offset_y: 0.0,
            folder_color: None,
            folder_offset_x: 0.0,
            folder_offset_y: 0.0,
        }
    }
}

/// What a new icon is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartingLook {
    /// One of the built-in icons: white on a colored rounded square.
    BuiltIn,
    /// Any file: as it is, on no background.
    File,
    /// An icon picked for a folder: its own colors, on a colored rounded square.
    Customized,
}

impl IconStyle {
    /// How a new icon looks before anything is changed.
    pub fn starting(look: StartingLook) -> Self {
        let on_rounded_square = Self {
            shape: IconShape::Rounded,
            icon_scale: IconShape::Rounded.default_scale(),
            ..Self::default()
        };
        match look {
            StartingLook::BuiltIn => Self {
                icon_color: Some("#FFFFFF".to_owned()),
                ..on_rounded_square
            },
            StartingLook::File => Self::default(),
            StartingLook::Customized => on_rounded_square,
        }
    }

    /// The color a one-color glyph gets when none was chosen: white, or black where white would hardly show. On a folder, a
    /// darker or lighter shade of it.
    pub fn automatic_icon_color(&self) -> String {
        let color = match self.shape {
            IconShape::Folder => return emblem_shade(self.shown_folder_color()),
            IconShape::None => "#FFFFFF",
            IconShape::Square | IconShape::Rounded | IconShape::Circle => {
                if contrast_with_white(&self.background_color) < LEAST_CONTRAST {
                    "#000000"
                } else {
                    "#FFFFFF"
                }
            }
        };
        color.to_owned()
    }

    /// The folder's color, Windows' yellow unless another was chosen.
    pub fn shown_folder_color(&self) -> &str {
        self.folder_color.as_deref().unwrap_or(FOLDER_YELLOW)
    }

    /// The color behind the glyph, or none when it has no background.
    pub fn ground_color(&self) -> Option<&str> {
        match self.shape {
            IconShape::None => None,
            IconShape::Folder => Some(self.shown_folder_color()),
            IconShape::Square | IconShape::Rounded | IconShape::Circle => {
                Some(&self.background_color)
            }
        }
    }

    /// The style with another color behind the glyph.
    pub fn with_ground_color(self, color: String) -> Self {
        match self.shape {
            IconShape::None => self,
            IconShape::Folder => Self {
                folder_color: Some(color),
                ..self
            },
            IconShape::Square | IconShape::Rounded | IconShape::Circle => Self {
                background_color: color,
                ..self
            },
        }
    }

    /// The style with its place on the folder kept where the glyph stays whole within the icon. A larger glyph has less room,
    /// so this only counts for its size now.
    pub fn with_clamped_folder_offset(self) -> Self {
        let half = self.clamped_scale() / 2.0;
        let clamp =
            |offset: f64, center: f64| (center + finite_or(offset, 0.0)).clamp(half, 1.0 - half);
        Self {
            folder_offset_x: clamp(self.folder_offset_x, 0.5) - 0.5,
            folder_offset_y: clamp(self.folder_offset_y, FOLDER_EMBLEM_CENTER)
                - FOLDER_EMBLEM_CENTER,
            ..self
        }
    }

    /// The style without where a glyph covering its shape was moved to, which only suits that glyph. A place on the folder suits
    /// any.
    pub fn centered(self) -> Self {
        Self {
            fill_offset_x: 0.0,
            fill_offset_y: 0.0,
            ..self
        }
    }

    /// Whether both look the same, whatever digits a file rounded.
    pub fn looks_like(&self, other: &Self) -> bool {
        let numbers = |style: &Self| {
            [
                style.icon_scale,
                style.fill_zoom,
                style.outline_thickness,
                style.fill_offset_x,
                style.fill_offset_y,
                style.folder_offset_x,
                style.folder_offset_y,
            ]
        };
        let pairs = numbers(self).into_iter().zip(numbers(other));
        self.icon_color == other.icon_color
            && self.shape == other.shape
            && self.background_color == other.background_color
            && self.fill_shape == other.fill_shape
            && self.outline_color == other.outline_color
            && self.folder_color == other.folder_color
            && pairs
                .into_iter()
                .all(|(own, other)| (own - other).abs() < 1e-6)
    }

    pub fn clamped_scale(&self) -> f64 {
        finite_or(self.icon_scale, 1.0).clamp(self.shape.minimum_scale(), MAXIMUM_SCALE)
    }

    pub fn clamped_fill_zoom(&self) -> f64 {
        finite_or(self.fill_zoom, MINIMUM_FILL_ZOOM).clamp(MINIMUM_FILL_ZOOM, MAXIMUM_FILL_ZOOM)
    }

    pub fn clamped_outline_thickness(&self) -> f64 {
        finite_or(self.outline_thickness, 0.0).clamp(0.0, MAXIMUM_OUTLINE_THICKNESS)
    }

    /// Whether the glyph covers the shape: asked for, and the shape takes a background color.
    pub fn fills_shape(&self) -> bool {
        self.fill_shape && self.shape.uses_background_color()
    }

    /// Whether an outline is drawn: thicker than 0, and the shape takes a background color.
    pub fn has_outline(&self) -> bool {
        self.shape.uses_background_color() && self.clamped_outline_thickness() > 0.0
    }

    /// How far a glyph covering its shape can move each way from the center, across and down, as shares of the shape's side,
    /// before it would leave a gap. It depends on the zoom and on the proportions of the glyph's visible part (width over
    /// height): one that just covers the shape only moves along its longer side.
    pub fn fill_pan_limits(&self, content_aspect: f64) -> (f64, f64) {
        let is_usable = content_aspect.is_finite() && content_aspect > 0.0;
        let aspect = if is_usable { content_aspect } else { 1.0 };
        let zoom = self.clamped_fill_zoom();
        let (width, height) = (zoom * aspect.max(1.0), zoom / aspect.min(1.0));
        ((width - 1.0) / 2.0, (height - 1.0) / 2.0)
    }

    /// The style with its fill offset kept within `fill_pan_limits`.
    pub fn with_clamped_fill_offset(self, content_aspect: f64) -> Self {
        let (limit_x, limit_y) = self.fill_pan_limits(content_aspect);
        Self {
            fill_offset_x: finite_or(self.fill_offset_x, 0.0).clamp(-limit_x, limit_x),
            fill_offset_y: finite_or(self.fill_offset_y, 0.0).clamp(-limit_y, limit_y),
            ..self
        }
    }

    /// The style zoomed around a point, given from the shape's center as shares of its side: the part of the glyph under that
    /// point stays there, as far as it can without leaving a gap. Without the glyph's proportions, not known yet, the offset
    /// isn't clamped.
    pub fn zoom_fill_at(self, zoom: f64, point: (f64, f64), content_aspect: Option<f64>) -> Self {
        let old_zoom = self.clamped_fill_zoom();
        let zoomed = Self {
            fill_zoom: zoom,
            ..self
        };
        let ratio = zoomed.clamped_fill_zoom() / old_zoom;
        let moved = Self {
            fill_offset_x: point.0 - (point.0 - zoomed.fill_offset_x) * ratio,
            fill_offset_y: point.1 - (point.1 - zoomed.fill_offset_y) * ratio,
            ..zoomed
        };
        match content_aspect {
            Some(aspect) => moved.with_clamped_fill_offset(aspect),
            None => moved,
        }
    }
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled(shape: IconShape) -> IconStyle {
        IconStyle {
            shape,
            fill_shape: true,
            ..IconStyle::default()
        }
    }

    #[test]
    fn automatic_icon_color_shows_on_its_background() {
        let color = |shape, background: &str| {
            let style = IconStyle {
                shape,
                background_color: background.to_owned(),
                ..IconStyle::default()
            };
            style.automatic_icon_color()
        };
        for dark in ["#0078D4", "#000000", "#C42B1C", "#767676"] {
            assert_eq!(color(IconShape::Rounded, dark), "#FFFFFF", "{dark}");
        }
        for light in ["#FFFFFF", "#FFB900", "#00FF00"] {
            assert_eq!(color(IconShape::Circle, light), "#000000", "{light}");
        }
        assert_eq!(
            color(IconShape::Folder, "#000000"),
            emblem_shade(FOLDER_YELLOW)
        );
        assert_eq!(color(IconShape::None, "#FFFFFF"), "#FFFFFF");
    }

    #[test]
    fn values_are_kept_in_their_range() {
        assert_eq!(IconShape::None.default_scale(), 1.0);
        assert_eq!(IconShape::Circle.default_scale(), 0.6);
        assert_eq!(IconShape::Folder.default_scale(), 0.55);
        let style = |value: f64| IconStyle {
            icon_scale: value,
            fill_zoom: value,
            outline_thickness: value,
            ..IconStyle::default()
        };
        assert_eq!(style(0.1).clamped_scale(), MINIMUM_SCALE);
        assert_eq!(style(f64::NAN).clamped_scale(), MAXIMUM_SCALE);
        assert_eq!(
            style(1.0).clamped_outline_thickness(),
            MAXIMUM_OUTLINE_THICKNESS
        );
        assert_eq!(style(f64::NAN).clamped_outline_thickness(), 0.0);
        assert_eq!(style(0.2).clamped_fill_zoom(), MINIMUM_FILL_ZOOM);
        assert_eq!(style(10.0).clamped_fill_zoom(), MAXIMUM_FILL_ZOOM);
    }

    #[test]
    fn fill_and_outline_need_a_shape_with_a_background_color() {
        for (shape, expected) in [
            (IconShape::None, false),
            (IconShape::Square, true),
            (IconShape::Rounded, true),
            (IconShape::Circle, true),
            (IconShape::Folder, false),
        ] {
            let style = IconStyle {
                outline_thickness: 0.05,
                ..filled(shape)
            };
            assert_eq!(shape.uses_background_color(), expected, "{shape:?}");
            assert_eq!(style.fills_shape(), expected, "{shape:?}");
            assert_eq!(style.has_outline(), expected, "{shape:?}");
        }
        assert!(!filled(IconShape::Square).has_outline());
    }

    #[test]
    fn fill_offset_stays_where_the_glyph_covers_the_shape() {
        let style = filled(IconShape::Square);
        let zoomed = IconStyle {
            fill_zoom: 3.0,
            ..style.clone()
        };
        // Twice as wide as tall, just covering: it moves half the shape's side sideways, and not at all up or down.
        assert_eq!(style.fill_pan_limits(2.0), (0.5, 0.0));
        // Square at 300%: a side's worth each way.
        assert_eq!(zoomed.fill_pan_limits(1.0), (1.0, 1.0));
        // Taller than wide.
        assert_eq!(style.fill_pan_limits(0.5), (0.0, 0.5));

        let offset = |x, y, aspect| {
            let moved = IconStyle {
                fill_offset_x: x,
                fill_offset_y: y,
                ..style.clone()
            };
            let clamped = moved.with_clamped_fill_offset(aspect);
            (clamped.fill_offset_x, clamped.fill_offset_y)
        };
        assert_eq!(offset(2.0, -2.0, 2.0), (0.5, 0.0));
        assert_eq!(offset(f64::NAN, 0.3, f64::NAN), (0.0, 0.0));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let is_close = |first: f64, second: f64| (first - second).abs() < 1e-9;
        let place = |style: &IconStyle| (style.fill_zoom, style.fill_offset_x, style.fill_offset_y);
        let centered = filled(IconShape::Square);
        let style = IconStyle {
            fill_offset_x: 0.1,
            fill_offset_y: -0.05,
            ..centered.clone()
        };

        // Around the shape's center, a centered glyph stays centered.
        let zoomed = centered.zoom_fill_at(2.0, (0.0, 0.0), Some(1.0));
        assert_eq!(place(&zoomed), (2.0, 0.0, 0.0));

        // The glyph's point under the pointer, (point - offset) / zoom from its center, is the same after zooming.
        let zoomed = style.clone().zoom_fill_at(1.5, (0.3, 0.2), Some(1.0));
        assert!(is_close(0.3 - 0.1, (0.3 - zoomed.fill_offset_x) / 1.5));
        assert!(is_close(0.2 + 0.05, (0.2 - zoomed.fill_offset_y) / 1.5));

        // Zooming back out to just covering leaves no room to move.
        let covering = zoomed.zoom_fill_at(1.0, (0.4, 0.4), Some(1.0));
        assert_eq!(place(&covering), (1.0, 0.0, 0.0));

        // A zoom asked past the range stays in it, and without known proportions the offset isn't clamped.
        let too_far = style.zoom_fill_at(9.0, (0.5, 0.0), None);
        assert_eq!(too_far.clamped_fill_zoom(), MAXIMUM_FILL_ZOOM);
        assert!(is_close(too_far.fill_offset_x, 0.5 - (0.5 - 0.1) * 3.0));
    }
}
