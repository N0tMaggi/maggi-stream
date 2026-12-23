//! Which part of the Jellyfin API the page may use, the same list as in
//! `apps/server/src/proxy/allowlist.ts`. A script that got into the page could
//! not reach the administration of the server.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    /// API calls through `jellyfin_request`.
    Api,
    /// Images through the `media` protocol.
    Image,
    /// Videos, playlists and subtitles that only mpv loads.
    Media,
}

pub fn allowed(method: &str, path: &str) -> Option<RouteKind> {
    use RouteKind::{Api, Image, Media};

    let lower = path.to_ascii_lowercase();
    let segments: Vec<&str> = lower.strip_prefix('/')?.split('/').collect();
    let (methods, kind): (&[&str], RouteKind) = match segments.as_slice() {
        ["userviews" | "items" | "genres"]
        | ["useritems", "resume"]
        | ["items", "latest"]
        | ["shows", "nextup"] => (&["GET"], Api),
        ["items", id] | ["items", id, "similar"] if is_id(id) => (&["GET"], Api),
        ["shows", id, "seasons" | "episodes"] if is_id(id) => (&["GET"], Api),
        ["userfavoriteitems" | "userplayeditems", id] if is_id(id) => (&["POST", "DELETE"], Api),
        ["sessions", "playing"] | ["sessions", "playing", "progress" | "stopped"] => {
            (&["POST"], Api)
        }
        ["items", id, "playbackinfo"] if is_id(id) => (&["POST"], Api),
        ["items", id, "remotesearch", "subtitles", language]
            if is_id(id) && is_language(language) =>
        {
            (&["GET"], Api)
        }
        ["items", id, "remotesearch", "subtitles", subtitle]
            if is_id(id) && is_remote_subtitle_id(subtitle) =>
        {
            (&["POST"], Api)
        }
        [
            "items",
            id,
            "images",
            "primary" | "backdrop" | "thumb" | "logo",
        ] if is_id(id) => (&["GET"], Image),
        ["userimage"] => (&["GET"], Image),
        ["videos", id, "stream" | "master.m3u8" | "main.m3u8"] if is_id(id) => (&["GET"], Media),
        ["videos", id, source, "subtitles", rest @ ..]
            if is_id(id) && is_source_id(source) && is_subtitle_file(rest) =>
        {
            (&["GET"], Media)
        }
        _ => return None,
    };
    methods.contains(&method).then_some(kind)
}

fn is_id(text: &str) -> bool {
    (32..=36).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// Usually item ids, but plugins may choose their own.
fn is_source_id(text: &str) -> bool {
    (1..=128).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn is_language(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|b| b.is_ascii_alphabetic())
}

/// Hash of the provider name and the id at the provider. None of these
/// characters needs encoding.
fn is_remote_subtitle_id(text: &str) -> bool {
    text.split_once('_').is_some_and(|(provider, id)| {
        provider.len() == 32
            && provider.bytes().all(|b| b.is_ascii_hexdigit())
            && (1..=512).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._~-".contains(&b))
    })
}

fn is_subtitle_file(rest: &[&str]) -> bool {
    let is_number =
        |text: &str| (1..=19).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    let (numbers, file) = match rest {
        [index, file] => (vec![*index], *file),
        [index, start, file] => (vec![*index, *start], *file),
        _ => return false,
    };
    let is_stream = file.strip_prefix("stream.").is_some_and(|extension| {
        ["vtt", "srt", "subrip", "ass", "ssa", "webvtt"].contains(&extension)
    });
    numbers.into_iter().all(is_number) && is_stream
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn allows_what_the_client_uses() {
        let check = |method: &str, path: &str| allowed(method, &path.replace("{id}", ID));
        assert_eq!(check("GET", "/Items"), Some(RouteKind::Api));
        assert_eq!(check("GET", "/Items/{id}/Similar"), Some(RouteKind::Api));
        assert_eq!(
            check("DELETE", "/UserFavoriteItems/{id}"),
            Some(RouteKind::Api)
        );
        assert_eq!(
            check("POST", "/Sessions/Playing/Progress"),
            Some(RouteKind::Api)
        );
        assert_eq!(
            check("GET", "/Items/{id}/Images/Primary"),
            Some(RouteKind::Image)
        );
        assert_eq!(
            check("GET", "/videos/{id}/master.m3u8"),
            Some(RouteKind::Media)
        );
        assert_eq!(
            check("GET", "/Videos/{id}/{id}/Subtitles/3/0/Stream.ass"),
            Some(RouteKind::Media)
        );
    }

    #[test]
    fn subtitle_search_takes_a_language_and_download_an_id() {
        let check = |method: &str, last: &str| {
            allowed(
                method,
                &format!("/Items/{ID}/RemoteSearch/Subtitles/{last}"),
            )
        };
        let subtitle = |id: &str| check("POST", &format!("{ID}_{id}"));
        assert_eq!(check("GET", "ger"), Some(RouteKind::Api));
        assert_eq!(subtitle("srt-ger-123-sdh"), Some(RouteKind::Api));
        assert_eq!(subtitle(&"a".repeat(512)), Some(RouteKind::Api));

        for language in ["", "de", "germ", "g-r", "..", "%67er"] {
            assert_eq!(check("GET", language), None, "{language}");
        }
        for id in [
            "", "a/b", "a%2fb", "a%252fb", "a b", "a?b", "a;b", "a\n", "\u{e4}",
        ] {
            assert_eq!(subtitle(id), None, "{id}");
        }
        assert_eq!(subtitle(&"a".repeat(513)), None);
        assert_eq!(check("POST", "ger"), None);
        assert_eq!(check("GET", &format!("{ID}_srt-ger-1")), None);
        assert_eq!(check("DELETE", &format!("{ID}_srt-ger-1")), None);
    }

    #[test]
    fn refuses_everything_else() {
        let check = |method: &str, path: &str| allowed(method, &path.replace("{id}", ID));
        for (method, path) in [
            ("GET", "/System/Info"),
            ("POST", "/System/Shutdown"),
            ("GET", "/Users"),
            ("DELETE", "/Items/{id}"),
            ("GET", "/Items/{id}/../../System/Info"),
            ("GET", "/Items/%2e%2e"),
            ("GET", "//evil.example/Items"),
            ("GET", "Items"),
            ("GET", "/Items/"),
            ("POST", "/Items/{id}/Images/Primary"),
            ("GET", "/Videos/{id}/{id}/Subtitles/3/0/Stream.exe"),
            ("GET", "/Videos/{id}/{id}/Subtitles/x/Stream.vtt"),
        ] {
            assert_eq!(check(method, path), None, "{method} {path}");
        }
    }
}
