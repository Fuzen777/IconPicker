//! Serves the pictures of icons to the page, at `http://thumbnail.localhost/<id>/<size>`.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use icon_picker_core::icons::{render_folder_icon, render_thumbnail};
use tauri::http::{Response, StatusCode, Uri, header};
use tauri::{AppHandle, Manager, UriSchemeResponder};

use crate::session::{Picture, Session};

const MAXIMUM_SIZE: u32 = 512;

/// Few enough to leave the window its share of the processor.
const MAXIMUM_WORKERS: usize = 6;

struct Request {
    id: u64,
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
                    let picture = app
                        .state::<Session>()
                        .picture(request.id)
                        .and_then(|picture| match picture {
                            Picture::Icon(source) => render_thumbnail(&source, request.size).ok(),
                            Picture::Folder(state) => render_folder_icon(&state, request.size).ok(),
                        });
                    request.responder.respond(to_response(picture));
                }
            });
        }
        Self(pending)
    }

    pub fn request(&self, uri: &Uri, responder: UriSchemeResponder) {
        let Some((id, size)) = parse_path(uri.path()) else {
            responder.respond(to_response(None));
            return;
        };
        let request = Request {
            id,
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

fn parse_path(path: &str) -> Option<(u64, u32)> {
    let mut parts = path.trim_start_matches('/').split('/');
    let id = parts.next()?.parse().ok()?;
    let size = parts.next()?.parse().ok()?;
    let is_valid = parts.next().is_none() && (1..=MAXIMUM_SIZE).contains(&size);
    is_valid.then_some((id, size))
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
    use super::parse_path;

    #[test]
    fn only_an_id_and_a_reasonable_size_are_accepted() {
        assert_eq!(parse_path("/12/96"), Some((12, 96)));
        for path in [
            "/", "/12", "/12/0", "/12/9999", "/12/96/x", "/../96", "/a/96",
        ] {
            assert_eq!(parse_path(path), None, "{path}");
        }
    }
}
