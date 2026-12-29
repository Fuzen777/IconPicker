//! Serves the pictures of icons to the page, at `http://thumbnail.localhost/<id>/<size>`, with `/light` or
//! `/dark` after it for a small plate behind one that would vanish in that theme, and at
//! `http://thumbnail.localhost/built-in/<id>/<style>/<color>/<size>` for the built-in icons.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use icon_picker_core::builder::BuiltInIconStyle;
use icon_picker_core::icons::{
    Backdrops, IconSource, IconSourceError, IconSourceKind, SvgFile, SvgRendering, Theme,
    render_folder_icon, render_on_plate, render_svg, render_thumbnail,
};
use tauri::http::{Response, StatusCode, Uri, header};
use tauri::{AppHandle, Manager, UriSchemeResponder};

use crate::builder::Builders;
use crate::data::AppData;
use crate::in_background;
use crate::session::{Picture, Session};

const MAXIMUM_SIZE: u32 = 512;

/// The size an icon is drawn at to look at its edge.
const BACKDROP_SAMPLE_SIZE: u32 = 128;

/// Few enough to leave the window its share of the processor.
const MAXIMUM_WORKERS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
enum Subject {
    /// With the theme it is shown in, for a plate where it needs one.
    Icon(u64, Option<Theme>),
    BuiltIn {
        id: String,
        style: BuiltInIconStyle,
        /// Six hexadecimal digits.
        color: String,
    },
}

struct Request {
    subject: Subject,
    size: u32,
    responder: UriSchemeResponder,
}

#[derive(Default)]
struct Pending {
    requests: Mutex<Vec<Request>>,
    added: Condvar,
}

/// Thumbnails waiting to be drawn. The latest asked for comes first: while scrolling, it is the one in view.
pub struct ThumbnailQueue(Arc<Pending>);

impl ThumbnailQueue {
    pub fn start(app: &AppHandle) -> Self {
        let pending = Arc::new(Pending::default());
        let processors = thread::available_parallelism().map_or(2, usize::from);
        for _ in 0..(processors / 2).clamp(1, MAXIMUM_WORKERS) {
            let (app, pending) = (app.clone(), Arc::clone(&pending));
            thread::spawn(move || {
                loop {
                    let request = pending.next();
                    let picture = draw(&app, &request.subject, request.size);
                    request.responder.respond(to_response(picture));
                }
            });
        }
        Self(pending)
    }

    pub fn request(&self, uri: &Uri, responder: UriSchemeResponder) {
        let Some((subject, size)) = parse_path(uri.path()) else {
            responder.respond(to_response(None));
            return;
        };
        let request = Request {
            subject,
            size,
            responder,
        };
        self.0
            .requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request);
        self.0.added.notify_one();
    }
}

impl Pending {
    /// Waits for a request.
    fn next(&self) -> Request {
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if let Some(request) = requests.pop() {
                return request;
            }
            requests = self
                .added
                .wait(requests)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

fn draw(app: &AppHandle, subject: &Subject, size: u32) -> Option<Vec<u8>> {
    match subject {
        Subject::Icon(id, theme) => {
            let picture = find_picture(app, *id)?;
            let render = |size| render(&picture, size);
            match theme {
                Some(theme) => render_on_plate(size, *theme, render).ok(),
                None => render(size).ok(),
            }
        }
        Subject::BuiltIn { id, style, color } => {
            let svg = app.state::<AppData>().built_in_icons.read_svg(id, *style)?;
            let svg = SvgFile::parse(&svg)?.recolor(&format!("#{color}"));
            match render_svg(&svg, size) {
                SvgRendering::Drawn(picture) => picture.encode_png().ok(),
                SvgRendering::Empty | SvgRendering::Unreadable => None,
            }
        }
    }
}

fn render(picture: &Picture, size: u32) -> Result<Vec<u8>, IconSourceError> {
    match picture {
        Picture::Icon(source) => render_thumbnail(source, size),
        Picture::Folder(state) => render_folder_icon(state, size),
    }
}

/// What to show an icon on, for a box of its own.
#[tauri::command]
pub async fn icon_backdrops(app: AppHandle, id: u64) -> Result<Backdrops, String> {
    in_background(move || {
        let picture = find_picture(&app, id);
        let png = picture.and_then(|picture| render(&picture, BACKDROP_SAMPLE_SIZE).ok());
        png.map(|png| Backdrops::of_png(&png)).unwrap_or_default()
    })
    .await
}

/// Looks for an icon in the open folder, the builders, My Icons and Patched Apps.
fn find_picture(app: &AppHandle, id: u64) -> Option<Picture> {
    if let Some(picture) = app.state::<Session>().picture(id) {
        return Some(picture);
    }
    if let Some(icon) = app.state::<Builders>().module_icon(id) {
        return Some(Picture::Icon(icon.source().clone()));
    }
    let data = app.state::<AppData>();
    let saved = data.my_icons.with_picture(id);
    let preview = saved.map(|saved| IconSource::new(saved.preview_path(), IconSourceKind::Image));
    let source = preview.or_else(|| data.patched_apps.with_picture(id))?;
    Some(Picture::Icon(source))
}

fn parse_path(path: &str) -> Option<(Subject, u32)> {
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    let (subject, size) = match parts.as_slice() {
        [id, size] => (Subject::Icon(id.parse().ok()?, None), size),
        [id, size, theme] => {
            let theme = match *theme {
                "light" => Theme::Light,
                "dark" => Theme::Dark,
                _ => return None,
            };
            (Subject::Icon(id.parse().ok()?, Some(theme)), size)
        }
        ["built-in", id, style, color, size] => {
            let is_color = color.len() == 6 && color.bytes().all(|byte| byte.is_ascii_hexdigit());
            let subject = Subject::BuiltIn {
                id: (*id).to_owned(),
                style: match *style {
                    "Regular" => BuiltInIconStyle::Regular,
                    "Filled" => BuiltInIconStyle::Filled,
                    _ => return None,
                },
                color: is_color.then(|| (*color).to_owned())?,
            };
            (subject, size)
        }
        _ => return None,
    };
    let size = size.parse().ok()?;
    (1..=MAXIMUM_SIZE)
        .contains(&size)
        .then_some((subject, size))
}

fn to_response(picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    match picture {
        Some(png) => Response::builder()
            .header(header::CONTENT_TYPE, "image/png")
            // An ID always means the same picture, so one never goes stale.
            .header(header::CACHE_CONTROL, "max-age=3600")
            .body(png),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    }
    .expect("the response's parts are valid")
}

#[cfg(test)]
mod tests {
    use super::{Subject, parse_path};
    use icon_picker_core::builder::BuiltInIconStyle;
    use icon_picker_core::icons::Theme;

    #[test]
    fn only_an_id_and_a_reasonable_size_are_accepted() {
        assert_eq!(parse_path("/12/96"), Some((Subject::Icon(12, None), 96)));
        let dark = Subject::Icon(12, Some(Theme::Dark));
        assert_eq!(parse_path("/12/96/dark"), Some((dark, 96)));
        let built_in = Subject::BuiltIn {
            id: "folder_open".into(),
            style: BuiltInIconStyle::Filled,
            color: "f2f2f2".into(),
        };
        let path = "/built-in/folder_open/Filled/f2f2f2/48";
        assert_eq!(parse_path(path), Some((built_in, 48)));
        for path in [
            "/",
            "/12",
            "/12/0",
            "/12/9999",
            "/12/96/x",
            "/../96",
            "/a/96",
            "/built-in/folder/Bold/f2f2f2/48",
            "/built-in/folder/Filled/red/48",
        ] {
            assert_eq!(parse_path(path), None, "{path}");
        }
    }
}
