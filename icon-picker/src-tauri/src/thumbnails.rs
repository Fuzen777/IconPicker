//! Serves candidates' thumbnails to the page, at `http://thumbnail.localhost/<generation>/<index>/<size>`.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use icon_picker_core::icons::render_thumbnail;
use tauri::http::{Response, StatusCode, Uri, header};
use tauri::{AppHandle, Manager, UriSchemeResponder};

use crate::session::Session;

const MAXIMUM_SIZE: u32 = 512;

/// Few enough to leave the window its share of the processor.
const MAXIMUM_WORKERS: usize = 6;

struct Request {
    generation: u32,
    index: usize,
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
                        .candidate(request.generation, request.index)
                        .and_then(|source| render_thumbnail(&source, request.size).ok());
                    request.responder.respond(to_response(picture));
                }
            });
        }
        Self(pending)
    }

    pub fn request(&self, uri: &Uri, responder: UriSchemeResponder) {
        let Some((generation, index, size)) = parse_path(uri.path()) else {
            responder.respond(to_response(None));
            return;
        };
        let request = Request {
            generation,
            index,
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

fn parse_path(path: &str) -> Option<(u32, usize, u32)> {
    let mut parts = path.trim_start_matches('/').split('/');
    let generation = parts.next()?.parse().ok()?;
    let index = parts.next()?.parse().ok()?;
    let size = parts.next()?.parse().ok()?;
    let is_valid = parts.next().is_none() && (1..=MAXIMUM_SIZE).contains(&size);
    is_valid.then_some((generation, index, size))
}

fn to_response(picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    match picture {
        Some(png) => Response::builder()
            .header(header::CONTENT_TYPE, "image/png")
            // The generation in the address changes with the list, so a picture never goes stale while the app runs.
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
    fn only_a_generation_index_and_reasonable_size_are_accepted() {
        assert_eq!(parse_path("/3/12/96"), Some((3, 12, 96)));
        for path in [
            "/",
            "/3/12",
            "/3/12/0",
            "/3/12/9999",
            "/3/12/96/x",
            "/3/../96",
            "/a/1/96",
        ] {
            assert_eq!(parse_path(path), None, "{path}");
        }
    }
}
