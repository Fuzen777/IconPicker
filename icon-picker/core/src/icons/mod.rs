//! Reading, drawing and building icons.

mod exe_icons;
mod ico_file;
mod source;
mod svg_css;
mod svg_file;
mod svg_renderer;
mod thumbnail;
mod vector_icon;

pub(crate) use exe_icons::{
    Module, RESOURCE_TYPE_GROUP_ICON, RESOURCE_TYPE_ICON, ResourceName, read_group_entries,
};
pub use exe_icons::{ModuleIcon, count_icons, extract_icon_file, list_icons};
pub use ico_file::{IcoImage, build_ico, read_ico_image_sizes, read_ico_images};
pub use source::{ICON_SIZES, IconSource, IconSourceError, IconSourceKind, create_icon_file};
pub use svg_file::{SvgBox, SvgFile};
pub use svg_renderer::{SvgColors, SvgRendering, analyze_colors, has_visible_pixels, render_svg};
pub use thumbnail::render_thumbnail;
pub use vector_icon::svg_to_icon_file;
