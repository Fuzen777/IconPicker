//! Keeps a glyph's most recent renders, so redrawing it with only its place changed (a drag moving a glyph that covers its
//! shape) doesn't draw or decode it again.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use resvg::tiny_skia::Pixmap;

use super::glyph::Glyph;

pub const GLYPH_CACHE_CAPACITY: usize = 12;

/// How opaque a pixel must be to count as part of a glyph covering its shape, so faint shadows and edges don't.
const CONTENT_ALPHA: u8 = 16;

/// Safe to share between threads. The oldest render is dropped past the capacity.
#[derive(Default)]
pub struct GlyphRenderCache {
    /// The last used first.
    entries: Mutex<VecDeque<Entry>>,
}

struct Entry {
    glyph: Arc<dyn Glyph>,
    color: Option<String>,
    rendered: Arc<RenderedGlyph>,
}

impl Entry {
    fn is_of(&self, glyph: &Arc<dyn Glyph>, color: Option<&str>) -> bool {
        let is_same_color = match (&self.color, color) {
            (Some(own), Some(color)) => own.eq_ignore_ascii_case(color),
            (own, color) => own.is_none() && color.is_none(),
        };
        is_same_color && std::ptr::addr_eq(Arc::as_ptr(&self.glyph), Arc::as_ptr(glyph))
    }
}

impl GlyphRenderCache {
    /// Drops every render, as when the builder moves on to another glyph.
    pub fn clear(&self) {
        self.entries().clear();
    }

    /// How many renders are kept.
    pub fn count(&self) -> usize {
        self.entries().len()
    }

    /// The glyph's render in that color and size, drawn by `render` only when none is kept. One that fails isn't kept.
    pub(super) fn get(
        &self,
        glyph: &Arc<dyn Glyph>,
        color: Option<&str>,
        size: u32,
        render: impl FnOnce() -> Option<Pixmap>,
    ) -> Option<Arc<RenderedGlyph>> {
        {
            let mut entries = self.entries();
            let index = entries
                .iter()
                .position(|entry| entry.is_of(glyph, color) && entry.rendered.size() == size);
            if let Some(entry) = index.and_then(|index| entries.remove(index)) {
                let rendered = Arc::clone(&entry.rendered);
                entries.push_front(entry);
                return Some(rendered);
            }
        }
        // Drawn without holding the lock, so other threads don't wait.
        let rendered = Arc::new(RenderedGlyph::new(render()?));
        let mut entries = self.entries();
        entries.push_front(Entry {
            glyph: Arc::clone(glyph),
            color: color.map(str::to_owned),
            rendered: Arc::clone(&rendered),
        });
        entries.truncate(GLYPH_CACHE_CAPACITY);
        Some(rendered)
    }

    /// The glyph's smallest kept render in that color at least `size` wide.
    pub(super) fn find_at_least(
        &self,
        glyph: &Arc<dyn Glyph>,
        color: Option<&str>,
        size: u32,
    ) -> Option<Arc<RenderedGlyph>> {
        self.entries()
            .iter()
            .filter(|entry| entry.is_of(glyph, color) && entry.rendered.size() >= size)
            .min_by_key(|entry| entry.rendered.size())
            .map(|entry| Arc::clone(&entry.rendered))
    }

    fn entries(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Part of a picture, in pixels. The right and bottom edges are just past its last ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PixelBounds {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl PixelBounds {
    pub fn width(self) -> u32 {
        self.right - self.left
    }

    pub fn height(self) -> u32 {
        self.bottom - self.top
    }

    /// Width over height.
    pub fn aspect(self) -> f64 {
        f64::from(self.width()) / f64::from(self.height())
    }
}

/// A glyph drawn in a square, with its visible part found once, when first asked for.
pub(super) struct RenderedGlyph {
    pub pixmap: Pixmap,
    content_bounds: OnceLock<PixelBounds>,
}

impl RenderedGlyph {
    pub fn new(pixmap: Pixmap) -> Self {
        Self {
            pixmap,
            content_bounds: OnceLock::new(),
        }
    }

    pub fn size(&self) -> u32 {
        self.pixmap.width()
    }

    /// Its visible part, or the whole square when nothing is visible. A picture that isn't square, or an icon with empty
    /// margins, covers its shape by this part rather than by its whole square.
    pub fn content_bounds(&self) -> PixelBounds {
        *self.content_bounds.get_or_init(|| {
            find_content_bounds(&self.pixmap).unwrap_or(PixelBounds {
                left: 0,
                top: 0,
                right: self.pixmap.width(),
                bottom: self.pixmap.height(),
            })
        })
    }
}

fn find_content_bounds(pixmap: &Pixmap) -> Option<PixelBounds> {
    let mut bounds: Option<PixelBounds> = None;
    for (y, row) in (0..).zip(pixmap.pixels().chunks_exact(pixmap.width() as usize)) {
        let is_content =
            |pixel: &resvg::tiny_skia::PremultipliedColorU8| pixel.alpha() >= CONTENT_ALPHA;
        let (Some(first), Some(last)) = (
            row.iter().position(is_content),
            row.iter().rposition(is_content),
        ) else {
            continue;
        };
        let (left, right) = (first as u32, last as u32 + 1);
        let found = bounds.get_or_insert(PixelBounds {
            left,
            top: y,
            right,
            bottom: y,
        });
        found.left = found.left.min(left);
        found.right = found.right.max(right);
        found.bottom = y + 1;
    }
    bounds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_bounds_are_the_visible_part() {
        let mut pixmap = Pixmap::new(8, 8).unwrap();
        assert_eq!(find_content_bounds(&pixmap), None);

        // The last one is too faint to count.
        for (x, y, alpha) in [(3, 2, 255), (6, 5, 200), (7, 7, 4)] {
            pixmap.data_mut()[(y * 8 + x) * 4 + 3] = alpha;
        }

        let expected = PixelBounds {
            left: 3,
            top: 2,
            right: 7,
            bottom: 6,
        };
        assert_eq!(find_content_bounds(&pixmap), Some(expected));
    }
}
