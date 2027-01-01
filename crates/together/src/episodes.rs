//! What the group plays after a title.

use maggi_jellyfin::{Client, ItemKind, MediaItem, Result};

/// Enough for a long evening. The server checks every title for every user.
const MAX_QUEUE: usize = 100;

/// The title and, for an episode, those after it in this and later seasons.
pub fn queue(client: &Client, id: &str) -> Result<Vec<String>> {
    let item = client.item(id)?.item;
    let mut queue = vec![id.to_owned()];
    if item.kind == ItemKind::Episode {
        // Without the episodes after it, the group can still watch this one.
        let _ = add_following(client, &item, &mut queue);
    }
    queue.truncate(MAX_QUEUE);
    Ok(queue)
}

fn add_following(client: &Client, item: &MediaItem, queue: &mut Vec<String>) -> Result<()> {
    let (Some(series), Some(season)) = (&item.series_id, &item.season_id) else {
        return Ok(());
    };
    add(queue, after(&client.episodes(series, season)?, &item.id));
    for season in later_seasons(&client.seasons(series)?, season) {
        if queue.len() >= MAX_QUEUE {
            break;
        }
        add(queue, client.episodes(series, &season)?.iter());
    }
    Ok(())
}

fn add<'a>(queue: &mut Vec<String>, episodes: impl Iterator<Item = &'a MediaItem>) {
    for episode in episodes {
        // Specials are listed in their own season and where they belong in the story.
        if episode.kind == ItemKind::Episode && !queue.contains(&episode.id) {
            queue.push(episode.id.clone());
        }
    }
}

/// Nothing if the list does not have it.
fn after<'a>(items: &'a [MediaItem], id: &str) -> impl Iterator<Item = &'a MediaItem> {
    items.iter().skip_while(move |item| item.id != id).skip(1)
}

/// Season 0 has the specials. They are never next, and nothing follows them.
fn later_seasons(seasons: &[MediaItem], current: &str) -> Vec<String> {
    let number = |id: &str| seasons.iter().find(|s| s.id == id)?.season_number;
    if number(current) == Some(0) {
        return Vec::new();
    }
    after(seasons, current)
        .filter(|season| season.season_number != Some(0))
        .map(|season| season.id.clone())
        .collect()
}
