use maggi_jellyfin::MediaItem;

use super::media::{Columns, poster_card};
use crate::app::Action;
use crate::app::browse::{Browse, Load, Route};
use crate::gfx::Rect;
use crate::ui::Frame;

pub fn draw(browse: &Browse, found: &Load<Vec<MediaItem>>, frame: &mut Frame<'_>, at: Rect) -> f32 {
    let text = frame.text;
    let empty = matches!(&browse.route, Route::Search(words) if words.is_empty());
    match found {
        _ if empty => frame.notice(at, text.search, text.search_hint, None),
        Load::Pending => frame.notice(at, text.loading, "", None),
        Load::Failed(message) => frame.notice(at, text.load_failed, message, Some(Action::Reload)),
        Load::Ready(items) if items.is_empty() => {
            frame.notice(at, text.nothing_found, text.nothing_found_hint, None)
        }
        Load::Ready(items) => {
            let columns = Columns::new(at.w);
            for (index, item) in (0..).zip(items) {
                poster_card(frame, item, columns.card(at, index));
            }
            columns.height(items.len() as u32)
        }
    }
}
