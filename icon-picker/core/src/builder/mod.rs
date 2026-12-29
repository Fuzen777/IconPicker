//! Built icons: a glyph on a background shape, drawn at every size of an .ico, and the ones saved to My Icons.

mod built_in;
mod cache;
mod composer;
mod glyph;
mod icon_builder;
mod my_icons;
mod readability;
mod recipe;
mod style;

pub use built_in::{BuiltInIcon, BuiltInIconStyle, BuiltInLibrary};
pub use cache::{GLYPH_CACHE_CAPACITY, GlyphRenderCache};
pub use composer::{
    BuiltIcon, build_icon, compose_icon, compose_quick_preview, measure_content_aspect,
    shape_side_share,
};
pub use glyph::{Glyph, GlyphSource, RasterGlyph, VectorGlyph};
pub use icon_builder::{
    BuilderChange, BuilderDrawing, BuilderProblem, BuilderSnapshot, BuilderView, BuiltOrigin,
    GlyphFile, IconBuilder, ModuleView, PREVIEW_SIZES, canvas_pixels, read_glyph, read_glyph_file,
    used_colors,
};
pub use my_icons::{MyIconsStore, SavedIcon, shows_own_folder_icon};
pub use readability::GlyphTones;
pub use recipe::IconRecipe;
pub use style::{
    FOLDER_YELLOW, IconShape, IconStyle, MAXIMUM_FILL_ZOOM, MAXIMUM_OUTLINE_THICKNESS,
    MAXIMUM_SCALE, MINIMUM_FILL_ZOOM, MINIMUM_SCALE, StartingLook,
};
