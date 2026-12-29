//! What a built icon draws on its background.

use std::fs;
use std::sync::{Arc, OnceLock};

use resvg::tiny_skia::Pixmap;

use super::built_in::{BuiltInIcon, BuiltInIconStyle};
use super::readability::GlyphTones;
use crate::icons::{
    IconSource, IconSourceKind, SvgColors, SvgFile, SvgRendering, analyze_colors,
    extract_icon_file, has_visible_pixels, render_svg, render_to_fill,
};
use crate::search::split_file_name;

pub trait Glyph: Send + Sync {
    /// The glyph filling a square of `size` pixels, centered and keeping its proportions. None when it can't be drawn.
    fn render(&self, size: u32) -> Option<Pixmap>;

    /// The glyph in one color (#RRGGBB), or none when it can't take one: only an SVG drawn in one color can.
    fn recolored(&self, _color: &str) -> Option<Arc<dyn Glyph>> {
        None
    }

    fn can_recolor(&self) -> bool {
        false
    }

    fn is_vector(&self) -> bool {
        false
    }

    /// Whether it is an SVG with nothing visible in it.
    fn draws_nothing(&self) -> bool {
        false
    }
}

/// An SVG, drawn afresh at every size.
pub struct VectorGlyph {
    svg: SvgFile,
    colors: OnceLock<SvgColors>,
}

impl VectorGlyph {
    pub fn new(svg: SvgFile) -> Self {
        Self {
            svg,
            colors: OnceLock::new(),
        }
    }
}

impl Glyph for VectorGlyph {
    fn render(&self, size: u32) -> Option<Pixmap> {
        match render_svg(&self.svg, size) {
            SvgRendering::Drawn(pixmap) => Some(pixmap),
            // Thin lines can vanish at the smallest sizes, which leaves the background alone.
            SvgRendering::Empty => Pixmap::new(size, size),
            SvgRendering::Unreadable => None,
        }
    }

    fn recolored(&self, color: &str) -> Option<Arc<dyn Glyph>> {
        self.can_recolor()
            .then(|| Arc::new(Self::new(self.svg.recolor(color))) as Arc<dyn Glyph>)
    }

    /// Also when nothing is visible yet, as with templates waiting for a color.
    fn can_recolor(&self) -> bool {
        *self.colors.get_or_init(|| analyze_colors(&self.svg)) == SvgColors::Single
    }

    fn is_vector(&self) -> bool {
        true
    }

    fn draws_nothing(&self) -> bool {
        !has_visible_pixels(&self.svg)
    }
}

/// A picture, an .ico file or an executable's icon, drawn from its own image closest to each size.
pub struct RasterGlyph(pub IconSource);

impl Glyph for RasterGlyph {
    fn render(&self, size: u32) -> Option<Pixmap> {
        render_to_fill(&self.0, size).ok()
    }
}

/// A glyph with what a saved icon keeps of it: the file it was drawn from, and its name.
#[derive(Clone)]
pub struct GlyphSource {
    pub glyph: Arc<dyn Glyph>,
    /// The source as a saved icon stores it: an SVG cleaned of outside references, an executable's icon as an .ico file, or the
    /// file itself.
    pub file_bytes: Vec<u8>,
    /// The stored source's extension, without its dot.
    pub file_extension: String,
    /// A name for the built icon, from the source.
    pub name: String,
    pub built_in: Option<(String, BuiltInIconStyle)>,
    /// Its own colors, once looked at.
    pub tones: OnceLock<Arc<GlyphTones>>,
}

impl GlyphSource {
    /// Its own colors. The first call draws it, which takes a moment with a large picture.
    pub fn tones(&self) -> &GlyphTones {
        self.tones
            .get_or_init(|| Arc::new(GlyphTones::measure(self.glyph.as_ref())))
    }

    /// A built-in icon's glyph, or none when its SVG can't be read.
    pub fn from_built_in(icon: &BuiltInIcon, style: BuiltInIconStyle, svg: &[u8]) -> Option<Self> {
        Some(Self {
            built_in: Some((icon.id.clone(), style)),
            ..Self::from_svg(SvgFile::parse(svg)?, icon.name.clone())
        })
    }

    /// Any icon the app can use as a glyph, or none when it can't be read.
    pub fn from_file(source: &IconSource) -> Option<Self> {
        let (name, extension) = split_file_name(&source.path);
        let (file_bytes, file_extension) = match source.kind {
            IconSourceKind::Vector => {
                return Some(Self::from_svg(SvgFile::load(&source.path)?, name));
            }
            // Only the chosen icon is kept, not the whole executable.
            IconSourceKind::Module => (
                extract_icon_file(&source.path, source.icon_index)?,
                "ico".to_owned(),
            ),
            IconSourceKind::IconFile | IconSourceKind::Image => {
                (fs::read(&source.path).ok()?, extension.to_lowercase())
            }
        };
        Some(Self {
            glyph: Arc::new(RasterGlyph(source.clone())),
            file_bytes,
            file_extension,
            name,
            built_in: None,
            tones: OnceLock::new(),
        })
    }

    fn from_svg(svg: SvgFile, name: String) -> Self {
        Self {
            file_bytes: svg.to_xml().into_bytes(),
            glyph: Arc::new(VectorGlyph::new(svg)),
            file_extension: "svg".to_owned(),
            name,
            built_in: None,
            tones: OnceLock::new(),
        }
    }
}
