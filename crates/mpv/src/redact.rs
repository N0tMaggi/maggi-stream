/// Removes credentials from text that came from mpv or ffmpeg before it is
/// logged or shown. Both like to quote complete URLs in error messages.
pub fn redact(text: &str) -> String {
    const KEYS: [&str; 3] = ["api_key=", "apikey=", "token="];
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let next = KEYS
            .iter()
            .filter_map(|key| lower[at..].find(key).map(|i| at + i + key.len()))
            .min();
        let Some(start) = next else { break };
        let start = start + usize::from(text[start..].starts_with('"'));
        out.push_str(&text[at..start]);
        out.push_str("***");
        let value = &text[start..];
        at = start
            + value
                .find(|c: char| matches!(c, '&' | '"' | '\'' | ',') || c.is_whitespace())
                .unwrap_or(value.len());
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn hides_tokens_in_urls_and_headers() {
        assert_eq!(
            redact("Failed to open http://h/a?ApiKey=abc&x=1."),
            "Failed to open http://h/a?ApiKey=***&x=1."
        );
        assert_eq!(
            redact("MediaBrowser Client=\"x\", Token=\"abc\", Version=\"1\""),
            "MediaBrowser Client=\"x\", Token=\"***\", Version=\"1\""
        );
        assert_eq!(redact("äö api_key=s ß"), "äö api_key=*** ß");
    }

    #[test]
    fn leaves_other_text_alone() {
        assert_eq!(redact("nothing to hide"), "nothing to hide");
    }
}
