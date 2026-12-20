//! Two custom protocols serve files to the pages (only files inside the source folder):
//!   media://  audio, with HTTP Range support (needed for the seek bar). Pages and audio are cross-origin, so the
//!             responses allow CORS: the audio analyser (visualizer) needs that.
//!   cover://  the cover image of a song, or 404 when it has none.
//! The path travels percent-encoded in the URL path (see mediaUrl / coverUrl in the pages).

use crate::{library::audio_mime, state::AppState, tags};
use percent_encoding::percent_decode_str;
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
use tauri::{
    http::{header, Request, Response, StatusCode},
    AppHandle, Manager, UriSchemeContext, UriSchemeResponder, Wry,
};

/// A response never carries more than this much audio; the player asks again for the next part.
const MAX_CHUNK: u64 = 2 * 1024 * 1024;

type Reply = Response<Vec<u8>>;

pub fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
        .register_asynchronous_uri_scheme_protocol("media", |ctx, request, responder| serve(ctx, request, responder, audio))
        .register_asynchronous_uri_scheme_protocol("cover", |ctx, request, responder| serve(ctx, request, responder, cover))
}

/// Runs a handler off the main thread.
fn serve(ctx: UriSchemeContext<'_, Wry>, request: Request<Vec<u8>>, responder: UriSchemeResponder, handler: fn(&AppHandle, &Request<Vec<u8>>) -> Reply) {
    let app = ctx.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || responder.respond(handler(&app, &request)));
}

fn reply(status: StatusCode) -> Response<Vec<u8>> {
    Response::builder().status(status).header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*").body(Vec::new()).unwrap_or_default()
}

/// The requested song, if it is an existing audio file inside the source folder.
fn requested_file(app: &AppHandle, request: &Request<Vec<u8>>) -> Option<PathBuf> {
    let encoded = request.uri().path().trim_start_matches('/');
    let path = percent_decode_str(encoded).decode_utf8_lossy().into_owned();
    (app.state::<AppState>().in_source(&path) && std::path::Path::new(&path).is_file()).then(|| PathBuf::from(path))
}

// ---------- Range requests ----------

#[derive(Debug, PartialEq)]
enum ByteRange {
    Whole,
    Part { start: u64, end: u64 }, // inclusive
    Unsatisfiable,
}

/// Reads a `Range: bytes=a-b` header for a file of `size` bytes (one range; an end beyond the file or beyond `MAX_CHUNK` is cut).
fn parse_range(header: Option<&str>, size: u64) -> ByteRange {
    let Some(spec) = header.and_then(|h| h.strip_prefix("bytes=")).map(|s| s.split(',').next().unwrap_or("")) else { return ByteRange::Whole };
    let Some((from, to)) = spec.split_once('-') else { return ByteRange::Whole };
    let (from, to) = (from.trim(), to.trim());
    let (start, last) = match (from.parse::<u64>(), to.parse::<u64>()) {
        (Ok(start), Ok(end)) => (start, end),
        (Ok(start), Err(_)) if to.is_empty() => (start, u64::MAX),
        (Err(_), Ok(count)) if from.is_empty() => (size.saturating_sub(count), u64::MAX), // suffix: the last `count` bytes
        _ => return ByteRange::Whole,
    };
    if start >= size || start > last {
        return ByteRange::Unsatisfiable;
    }
    let end = last.min(size - 1).min(start + MAX_CHUNK - 1);
    ByteRange::Part { start, end }
}

fn audio(app: &AppHandle, request: &Request<Vec<u8>>) -> Reply {
    let Some(path) = requested_file(app, request) else { return reply(StatusCode::FORBIDDEN) };
    let Ok(mut file) = File::open(&path) else { return reply(StatusCode::NOT_FOUND) };
    let size = file.metadata().map_or(0, |m| m.len());
    let range = request.headers().get(header::RANGE).and_then(|v| v.to_str().ok());

    let (status, start, end) = match parse_range(range, size) {
        ByteRange::Whole => (StatusCode::OK, 0, size.saturating_sub(1)),
        ByteRange::Part { start, end } => (StatusCode::PARTIAL_CONTENT, start, end),
        ByteRange::Unsatisfiable => {
            return Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(Vec::new())
                .unwrap_or_default();
        }
    };

    let mut body = Vec::with_capacity(usize::try_from(end - start + 1).unwrap_or(0));
    if size > 0 && (file.seek(SeekFrom::Start(start)).is_err() || file.take(end - start + 1).read_to_end(&mut body).is_err()) {
        return reply(StatusCode::INTERNAL_SERVER_ERROR);
    }

    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, audio_mime(&path).unwrap_or("application/octet-stream"))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, body.len())
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::ACCESS_CONTROL_EXPOSE_HEADERS, "Content-Range, Accept-Ranges, Content-Length");
    if status == StatusCode::PARTIAL_CONTENT {
        response = response.header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
    }
    response.body(body).unwrap_or_default()
}

// ---------- Covers ----------

fn cover(app: &AppHandle, request: &Request<Vec<u8>>) -> Reply {
    let Some(path) = requested_file(app, request) else { return reply(StatusCode::FORBIDDEN) };
    let Some(picture) = tags::read_picture(&path) else { return reply(StatusCode::NOT_FOUND) };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, picture.mime)
        .header(header::CACHE_CONTROL, "private, max-age=3600") // pages add ?v=N to get a changed cover
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .body(picture.data)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_headers() {
        let mb = 1024 * 1024;
        assert_eq!(parse_range(None, 100), ByteRange::Whole);
        assert_eq!(parse_range(Some("bytes=0-"), 100), ByteRange::Part { start: 0, end: 99 });
        assert_eq!(parse_range(Some("bytes=10-19"), 100), ByteRange::Part { start: 10, end: 19 });
        assert_eq!(parse_range(Some("bytes=90-500"), 100), ByteRange::Part { start: 90, end: 99 });
        assert_eq!(parse_range(Some("bytes=-10"), 100), ByteRange::Part { start: 90, end: 99 });
        assert_eq!(parse_range(Some("bytes=100-"), 100), ByteRange::Unsatisfiable);
        assert_eq!(parse_range(Some("bytes=20-10"), 100), ByteRange::Unsatisfiable);
        assert_eq!(parse_range(Some("bytes=0-"), 10 * mb), ByteRange::Part { start: 0, end: MAX_CHUNK - 1 }); // long ranges are cut
        assert_eq!(parse_range(Some("bytes=abc"), 100), ByteRange::Whole);
    }
}
