//! Reading, drawing and building icons.

mod backdrop;
mod enlarger;
mod exe_icons;
mod ico_file;
mod pictures;
mod source;
mod svg_css;
mod svg_file;
mod svg_renderer;
mod thumbnail;
mod vector_icon;

pub use backdrop::{Backdrop, Backdrops, Theme, render_on_plate};
pub(crate) use enlarger::FULL_SIZE;
pub(crate) use exe_icons::{
    Module, RESOURCE_TYPE_GROUP_ICON, RESOURCE_TYPE_ICON, ResourceName, read_group_entries,
};
pub use exe_icons::{ModuleIcon, count_icons, extract_icon_file, list_icons};
pub use ico_file::{IcoImage, build_ico, read_ico_image_sizes, read_ico_images};
pub(crate) use pictures::read_picture_size;
pub(crate) use source::read_icon_sizes;
pub use source::{
    ICON_SIZES, IconSource, IconSourceError, IconSourceKind, IconSourceProblem,
    SUPPORTED_EXTENSIONS, create_icon_file,
};
pub use svg_file::{SvgBox, SvgFile};
pub use svg_renderer::{SvgColors, SvgRendering, analyze_colors, has_visible_pixels, render_svg};
pub use thumbnail::{render_folder_icon, render_thumbnail};
pub(crate) use thumbnail::{render_standard_folder, render_to_fill};
pub use vector_icon::svg_to_icon_file;
