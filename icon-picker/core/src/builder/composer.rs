//! Draws a glyph on its background shape, at every size of an .ico.

use std::sync::Arc;

use resvg::tiny_skia::{
    BlendMode, Color, ColorU8, FillRule, FilterQuality, Mask, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, Rect, Stroke, Transform,
};

use super::cache::{GlyphRenderCache, RenderedGlyph};
use super::glyph::Glyph;
use super::style::{FOLDER_EMBLEM_CENTER, FOLDER_YELLOW, IconShape, IconStyle, MAXIMUM_FILL_ZOOM};
use crate::icons::{ICON_SIZES, IcoImage, build_ico, render_standard_folder};
use crate::progress::{Cancelled, TaskProgress};

/// The rounded square's corner radius, as a share of its side: close to Windows' own app tiles.
const CORNER_RADIUS_RATIO: f32 = 0.22;

/// Shapes keep a thin margin, like Windows' own icons, so neighboring icons don't touch.
const SHAPE_MARGIN_RATIO: f32 = 0.04;

/// How a folder's darker and lighter parts are carried over to another color: by its shadows' strength and its highlights'.
const FOLDER_SHADOW_POWER: f32 = 1.3;
const FOLDER_HIGHLIGHT_STRENGTH: f32 = 1.6;

/// The size a glyph covering its shape is first drawn at, to find where its visible part lies.
const COVER_PROBE_SIZE: u32 = 256;

/// The largest a glyph covering its shape is drawn before being placed, which bounds memory when zooming far into a small
/// glyph.
const MAXIMUM_COVER_RENDER_SIZE: u32 = 2048;

/// How far a cubic curve's handles reach, as a share of the radius, to draw a quarter circle.
const ARC_HANDLE_RATIO: f32 = 0.552_284_8;

/// A finished built icon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltIcon {
    /// The .ico file, with every size of `ICON_SIZES`.
    pub icon_file: Vec<u8>,
    /// The 256 px image, for lists.
    pub preview_png: Vec<u8>,
}

/// The icon at every size, each drawn afresh so small sizes stay sharp, or none when the glyph can't be drawn.
pub fn build_icon(
    glyph: &Arc<dyn Glyph>,
    style: &IconStyle,
    cache: Option<&GlyphRenderCache>,
    progress: &TaskProgress,
) -> Result<Option<BuiltIcon>, Cancelled> {
    let mut images = Vec::with_capacity(ICON_SIZES.len());
    for size in ICON_SIZES {
        progress.step()?;
        let png = compose_icon(glyph, style, size, cache).and_then(|icon| icon.encode_png().ok());
        let Some(png) = png else {
            return Ok(None);
        };
        images.push(IcoImage::from_png(size, png));
    }
    Ok(Some(BuiltIcon {
        icon_file: build_ico(&images),
        preview_png: images.swap_remove(0).data,
    }))
}

/// The icon in a square of `size` pixels, or none when the glyph can't be drawn. The cache keeps the glyph's renders between
/// calls, so a redraw changing only the glyph's place reuses them.
pub fn compose_icon(
    glyph: &Arc<dyn Glyph>,
    style: &IconStyle,
    size: u32,
    cache: Option<&GlyphRenderCache>,
) -> Option<Pixmap> {
    compose(&DrawnGlyph::new(glyph, style, cache), style, size, false)
}

/// The icon for a preview following the pointer: a glyph covering its shape may be scaled from a larger kept render instead of
/// drawn at its exact size, and is drawn large enough for the highest zoom when none is kept, so zooming doesn't draw it again.
pub fn compose_quick_preview(
    glyph: &Arc<dyn Glyph>,
    style: &IconStyle,
    size: u32,
    cache: &GlyphRenderCache,
) -> Option<Pixmap> {
    compose(
        &DrawnGlyph::new(glyph, style, Some(cache)),
        style,
        size,
        true,
    )
}

/// The shape's side as a share of the icon's at that size, the margin taken off: how a drag across a preview maps to a fill
/// offset.
pub fn shape_side_share(size: u32) -> f64 {
    f64::from(size as f32 - 2.0 * shape_margin(size)) / f64::from(size)
}

/// The proportions (width over height) of the glyph's visible part, as a glyph covering its shape measures them, or none when
/// it can't be drawn.
pub fn measure_content_aspect(
    glyph: &Arc<dyn Glyph>,
    cache: Option<&GlyphRenderCache>,
) -> Option<f64> {
    let style = IconStyle::default();
    let glyph = DrawnGlyph::new(glyph, &style, cache);
    Some(glyph.render(COVER_PROBE_SIZE)?.content_bounds().aspect())
}

fn compose(glyph: &DrawnGlyph, style: &IconStyle, size: u32, is_quick: bool) -> Option<Pixmap> {
    let bounds = shape_bounds(size)?;
    let mut icon = if style.shape == IconShape::Folder {
        let mut folder = render_standard_folder(size).or_else(|| Pixmap::new(size, size))?;
        if let Some(color) = style.folder_color.as_deref().and_then(parse_color) {
            tint_folder(&mut folder, color);
        }
        folder
    } else {
        Pixmap::new(size, size)?
    };
    let shape = create_shape(style.shape, bounds, 0.0)?;
    if style.shape.uses_background_color() {
        let color =
            parse_color(&style.background_color).unwrap_or(Color::from_rgba8(128, 128, 128, 255));
        icon.fill_path(
            &shape,
            &solid(color),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
    if style.fills_shape() {
        draw_cover(&mut icon, glyph, style, bounds, &shape, is_quick)?;
    } else {
        draw_glyph(&mut icon, glyph, style, size)?;
    }
    if style.has_outline() {
        draw_outline(&mut icon, style, bounds, size)?;
    }
    Some(icon)
}

/// Gives Windows' yellow folder another color, keeping its light and shade.
fn tint_folder(folder: &mut Pixmap, color: Color) {
    let brightness = |red: f32, green: f32, blue: f32| 0.3 * red + 0.59 * green + 0.11 * blue;
    let yellow = parse_color(FOLDER_YELLOW).unwrap_or(Color::WHITE);
    let front = brightness(yellow.red(), yellow.green(), yellow.blue());
    let wanted = [color.red(), color.green(), color.blue()];
    for pixel in folder.pixels_mut() {
        if pixel.alpha() == 0 {
            continue;
        }
        let old = pixel.demultiply();
        let [red, green, blue] =
            [old.red(), old.green(), old.blue()].map(|part| f32::from(part) / 255.0);
        let light = brightness(red, green, blue) / front;
        let [red, green, blue] = wanted.map(|part| {
            let shaded = if light < 1.0 {
                part * light.powf(FOLDER_SHADOW_POWER)
            } else {
                part + (1.0 - part) * ((light - 1.0) * FOLDER_HIGHLIGHT_STRENGTH).min(1.0)
            };
            (shaded * 255.0).round() as u8
        });
        *pixel = ColorU8::from_rgba(red, green, blue, old.alpha()).premultiply();
    }
}

/// The glyph as drawn: recolored when it can take the style's color, and through the cache when there is one.
struct DrawnGlyph<'a> {
    source: &'a Arc<dyn Glyph>,
    recolored: Option<Arc<dyn Glyph>>,
    /// The color it was given, if any.
    color: Option<&'a str>,
    cache: Option<&'a GlyphRenderCache>,
}

impl<'a> DrawnGlyph<'a> {
    fn new(
        source: &'a Arc<dyn Glyph>,
        style: &'a IconStyle,
        cache: Option<&'a GlyphRenderCache>,
    ) -> Self {
        let color = style.icon_color.as_deref();
        let recolored = color.and_then(|color| source.recolored(color));
        Self {
            source,
            color: color.filter(|_| recolored.is_some()),
            recolored,
            cache,
        }
    }

    fn render(&self, size: u32) -> Option<Arc<RenderedGlyph>> {
        let render = || self.recolored.as_ref().unwrap_or(self.source).render(size);
        match self.cache {
            Some(cache) => cache.get(self.source, self.color, size, render),
            None => Some(Arc::new(RenderedGlyph::new(render()?))),
        }
    }

    /// A render at least that wide: a kept one, or else drawn at that size.
    fn render_at_least(&self, size: u32) -> Option<Arc<RenderedGlyph>> {
        self.cache
            .and_then(|cache| cache.find_at_least(self.source, self.color, size))
            .or_else(|| self.render(size))
    }
}

/// Draws the glyph whole, centered, or where it was put on the folder.
fn draw_glyph(icon: &mut Pixmap, glyph: &DrawnGlyph, style: &IconStyle, size: u32) -> Option<()> {
    let glyph_size = round(f64::from(size) * style.clamped_scale()).max(1);
    let rendered = glyph.render(glyph_size.cast_unsigned())?;
    let room = size.cast_signed() - glyph_size;
    let (left, top) = if style.shape == IconShape::Folder {
        let side = f64::from(size);
        let place = style.clone().with_clamped_folder_offset();
        let center = (FOLDER_EMBLEM_CENTER + place.folder_offset_y) * side;
        (
            room / 2 + round(place.folder_offset_x * side),
            round(center - f64::from(glyph_size) / 2.0),
        )
    } else {
        (room / 2, room / 2)
    };
    // At its own size, so no resampling happens.
    icon.draw_pixmap(
        left.clamp(0, room),
        top.clamp(0, room),
        rendered.pixmap.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
    Some(())
}

/// Draws the glyph large enough that its visible part covers the shape (its shorter side across the shape's side, times the
/// zoom), centered, then moved by the style's fill offset as far as it can go without leaving a gap. It is first drawn at a
/// probe size to find that part, then again at the size it will be placed at, so it is barely resampled.
fn draw_cover(
    icon: &mut Pixmap,
    glyph: &DrawnGlyph,
    style: &IconStyle,
    bounds: Rect,
    shape: &Path,
    is_quick: bool,
) -> Option<()> {
    let probe = glyph.render(COVER_PROBE_SIZE)?;
    let probe_bounds = probe.content_bounds();
    let visible_share =
        f64::from(probe_bounds.width().min(probe_bounds.height())) / f64::from(COVER_PROBE_SIZE);
    let render_size = |zoom: f64| {
        let exact = (f64::from(bounds.width()) * zoom / visible_share).ceil();
        exact.clamp(1.0, f64::from(MAXIMUM_COVER_RENDER_SIZE)) as u32
    };
    let zoom = style.clamped_fill_zoom();
    let rendered = if is_quick {
        // Any zoom of this size is then scaled from one render, at most three times down.
        glyph.render_at_least(render_size(MAXIMUM_FILL_ZOOM))?
    } else if render_size(zoom) == COVER_PROBE_SIZE {
        probe
    } else {
        glyph.render(render_size(zoom))?
    };
    let content = rendered.content_bounds();
    let scale = f64::from(bounds.width()) * zoom / f64::from(content.width().min(content.height()));
    let offset = style.clone().with_clamped_fill_offset(content.aspect());
    // Where the picture's own corner goes, so that the middle of its visible part lands on the shape's, moved by the offset.
    let corner = |start: f32, first: u32, last: u32, offset: f64| {
        let side = f64::from(bounds.width());
        f64::from(start) + side / 2.0 - f64::from(first + last) / 2.0 * scale + offset * side
    };
    let left = corner(
        bounds.left(),
        content.left,
        content.right,
        offset.fill_offset_x,
    );
    let top = corner(
        bounds.top(),
        content.top,
        content.bottom,
        offset.fill_offset_y,
    );
    let mut clip = Mask::new(icon.width(), icon.height())?;
    clip.fill_path(shape, FillRule::Winding, true, Transform::identity());
    let mut scale = scale as f32;
    // A picture that is only moved would go to the nearest whole pixel, up to half a pixel off its place.
    #[expect(clippy::float_cmp, reason = "Only the exact value is drawn that way.")]
    if scale == 1.0 && (left.fract() != 0.0 || top.fract() != 0.0) {
        scale = scale.next_up();
    }
    icon.draw_pixmap(
        0,
        0,
        rendered.pixmap.as_ref(),
        &PixmapPaint {
            opacity: 1.0,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Bicubic,
        },
        Transform::from_row(scale, 0.0, 0.0, scale, left as f32, top as f32),
        Some(&clip),
    );
    Some(())
}

/// Draws the outline inside the shape's edge, so the icon's margin stays clear; at least a pixel thick so small sizes keep it.
fn draw_outline(icon: &mut Pixmap, style: &IconStyle, bounds: Rect, size: u32) -> Option<()> {
    let width = ((f64::from(size) * style.clamped_outline_thickness()) as f32).max(1.0);
    let inset = width / 2.0;
    let shape = create_shape(style.shape, bounds.inset(inset, inset)?, inset)?;
    let color = parse_color(&style.outline_color).unwrap_or(Color::WHITE);
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    icon.stroke_path(&shape, &solid(color), &stroke, Transform::identity(), None);
    Some(())
}

fn shape_margin(size: u32) -> f32 {
    (size as f32 * SHAPE_MARGIN_RATIO).round_ties_even()
}

/// Where a shape sits: the whole icon but a thin margin.
fn shape_bounds(size: u32) -> Option<Rect> {
    let (margin, side) = (shape_margin(size), size as f32);
    Rect::from_ltrb(margin, margin, side - margin, side - margin)
}

/// The shape within `bounds`. The rounded square's corners shrink by `radius_inset`, so an inset outline stays concentric.
fn create_shape(shape: IconShape, bounds: Rect, radius_inset: f32) -> Option<Path> {
    match shape {
        IconShape::Rounded => {
            let outer_side = bounds.width() + radius_inset * 2.0;
            let radius = (outer_side * CORNER_RADIUS_RATIO - radius_inset).max(0.0);
            create_rounded_square(bounds, radius)
        }
        IconShape::Circle => PathBuilder::from_oval(bounds),
        IconShape::None | IconShape::Square | IconShape::Folder => {
            Some(PathBuilder::from_rect(bounds))
        }
    }
}

fn create_rounded_square(bounds: Rect, radius: f32) -> Option<Path> {
    let (left, top, right, bottom) = (bounds.left(), bounds.top(), bounds.right(), bounds.bottom());
    // From where an arc's handle ends to the corner it rounds.
    let gap = radius * (1.0 - ARC_HANDLE_RATIO);
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - gap, top, right, top + gap, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - gap,
        right - gap,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + gap,
        bottom,
        left,
        bottom - gap,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(left, top + gap, left + gap, top, left + radius, top);
    path.close();
    path.finish()
}

fn solid(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    paint
}

/// A #RGB, #RRGGBB or #AARRGGBB color; the `#` may be missing.
fn parse_color(text: &str) -> Option<Color> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(digits, 16).ok()?;
    let [alpha, red, green, blue] = match digits.len() {
        3 => {
            let digit = |shift: u32| (value >> shift & 0xF) as u8 * 0x11;
            [255, digit(8), digit(4), digit(0)]
        }
        6 => (value | 0xFF00_0000).to_be_bytes(),
        8 => value.to_be_bytes(),
        _ => return None,
    };
    Some(Color::from_rgba8(red, green, blue, alpha))
}

/// Halves go to the even neighbor, as in the WinUI app.
fn round(value: f64) -> i32 {
    value.round_ties_even() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_read_in_every_length() {
        let rgba = |text: &str| parse_color(text).map(|color| color.to_color_u8());
        let color = |red, green, blue, alpha| {
            Some(Color::from_rgba8(red, green, blue, alpha).to_color_u8())
        };
        assert_eq!(rgba("#FF8000"), color(255, 128, 0, 255));
        assert_eq!(rgba("ff8000"), color(255, 128, 0, 255));
        assert_eq!(rgba("#F80"), color(255, 136, 0, 255));
        assert_eq!(rgba("#80FF8000"), color(255, 128, 0, 128));
        for text in ["", "red", "#12345", "#+12345"] {
            assert_eq!(rgba(text), None, "{text}");
        }
    }

    #[test]
    fn shape_side_leaves_the_margin_out() {
        assert_eq!(shape_side_share(256), 236.0 / 256.0);
    }
}
