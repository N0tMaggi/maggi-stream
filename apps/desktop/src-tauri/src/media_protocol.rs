//! `http://media.localhost/<Jellyfin path>`: loads images with the token added
//! in Rust, so that neither the page nor its URLs contain credentials.

use tauri::http::{Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

use maggi_jellyfin::Method;

use crate::routes::{RouteKind, allowed};
use crate::session::SessionState;

pub const SCHEME: &str = "media";
/// Form in which WebView2 shows custom schemes.
const ORIGIN: &str = "http://media.localhost";

/// Splits a URL made by the page into Jellyfin path and query.
pub fn parse(url: &str) -> Option<(String, Vec<(String, String)>)> {
    let rest = url.strip_prefix(ORIGIN)?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let query = query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            Some((decode(name)?, decode(value)?))
        })
        .collect::<Option<Vec<_>>>()?;
    path.starts_with('/').then(|| (path.to_owned(), query))
}

fn decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'+' => b' ',
            b'%' => {
                let digits = [bytes.next()?, bytes.next()?];
                u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
            }
            other => other,
        });
    }
    String::from_utf8(out).ok()
}

pub fn handle<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let uri = request.uri();
        let target = uri.path_and_query().map_or("/", |t| t.as_str());
        let result = load(&app.state::<SessionState>(), &format!("{ORIGIN}{target}"));
        responder.respond(result.unwrap_or_else(|status| {
            let mut response = Response::new(Vec::new());
            *response.status_mut() = status;
            response
        }));
    });
}

fn load(session: &SessionState, url: &str) -> Result<Response<Vec<u8>>, StatusCode> {
    let (path, query) = parse(url).ok_or(StatusCode::BAD_REQUEST)?;
    if allowed("GET", &path) != Some(RouteKind::Image) {
        return Err(StatusCode::FORBIDDEN);
    }
    let client = session.signed_in().map_err(|_| StatusCode::UNAUTHORIZED)?;
    let (content_type, body) = client
        .request(Method::Get, &path, &query, None)
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let content_type = content_type
        .filter(|t| t.starts_with("image/"))
        .ok_or(StatusCode::NOT_FOUND)?;
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; sandbox",
        )
        // Image URLs carry a tag that changes with the image.
        .header(header::CACHE_CONTROL, "private, max-age=604800")
        .body(body)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_its_own_urls() {
        assert_eq!(
            parse("http://media.localhost/Items/1?Tag=a%20b&x=%C3%A4"),
            Some((
                "/Items/1".into(),
                vec![("Tag".into(), "a b".into()), ("x".into(), "ä".into())]
            ))
        );
        assert_eq!(parse("http://media.localhost.evil.example/x"), None);
        assert_eq!(parse("http://evil.example/x"), None);
        assert_eq!(parse("http://media.localhost/x?a=%zz"), None);
    }
}
