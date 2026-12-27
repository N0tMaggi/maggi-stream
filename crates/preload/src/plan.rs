//! Which episodes are kept and which go.

use maggi_jellyfin::{Client, Error, ItemKind, MediaItem, Result};

use crate::index::Entry;
use crate::{Job, Shared, State};

impl Shared {
    pub fn plan(&self, client: &Client, job: &Job) -> Result<()> {
        match job {
            Job::Tidy => {
                let watched = self.watched(client)?;
                self.merge(job, |state| {
                    state.entries.retain(|entry| !watched.contains(&entry.id));
                });
            }
            Job::Next { item } => {
                let watched = self.watched(client)?;
                let count = self.lock().count;
                let next = match following(client, item, count) {
                    // The title is gone, so nothing follows.
                    Err(Error::NotFound) => Vec::new(),
                    other => other?,
                };
                self.merge(job, |state| {
                    state.wanted = next.iter().map(|item| item.id.clone()).collect();
                    let State {
                        entries, wanted, ..
                    } = state;
                    entries.retain(|entry| {
                        let half = !entry.done && !entry.keep && !wanted.contains(&entry.item_id);
                        !half && !watched.contains(&entry.id)
                    });
                    for item in &next {
                        add(state, client.server(), item);
                    }
                });
            }
            Job::Season { series, season } => {
                let mut episodes = client.episodes(series, season)?;
                if episodes.iter().any(|episode| !episode.played) {
                    episodes.retain(|episode| !episode.played);
                }
                self.merge(job, |state| {
                    for item in &episodes {
                        add(state, client.server(), item).keep = true;
                    }
                });
            }
        }
        Ok(())
    }

    /// Nothing happens when the job has been taken back meanwhile.
    fn merge(&self, job: &Job, change: impl FnOnce(&mut State)) {
        self.change(|state| {
            if state.jobs.front() == Some(job) {
                state.jobs.pop_front();
                change(state);
                self.save(state);
            }
        });
    }

    /// The ids of entries that have been watched since they were loaded.
    fn watched(&self, client: &Client) -> Result<Vec<u64>> {
        let candidates: Vec<Entry> = {
            let state = self.lock();
            let is_open = |entry: &Entry| state.current.as_ref() == Some(&entry.item_id);
            let entries = state.entries.iter();
            entries
                .filter(|e| e.done && e.server == client.server() && !is_open(e))
                .cloned()
                .collect()
        };
        let mut watched = Vec::new();
        for entry in candidates {
            let is_watched = match client.item(&entry.item_id) {
                Ok(details) => details.item.played && (entry.opened || !entry.played_before),
                Err(Error::NotFound) => true,
                Err(error) => return Err(error),
            };
            if is_watched {
                watched.push(entry.id);
            }
        }
        Ok(watched)
    }
}

fn add<'a>(state: &'a mut State, server: &str, item: &MediaItem) -> &'a mut Entry {
    let entries = &mut state.entries;
    let place = entries
        .iter()
        .position(|entry| entry.server == server && entry.item_id == item.id);
    let place = place.unwrap_or_else(|| {
        let id = entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
        entries.push(Entry {
            id,
            ..Entry::new(server, item)
        });
        entries.len() - 1
    });
    &mut entries[place]
}

/// The next episodes, also across the end of a season.
fn following(client: &Client, item: &str, count: usize) -> Result<Vec<MediaItem>> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let item = client.item(item)?.item;
    let (ItemKind::Episode, Some(series), Some(season)) =
        (item.kind, item.series_id, item.season_id)
    else {
        return Ok(Vec::new());
    };
    let after = |episodes: Vec<MediaItem>| {
        let mut rest = episodes.into_iter();
        rest.by_ref().find(|episode| episode.id == item.id);
        rest.collect::<Vec<_>>()
    };
    let mut next = after(client.episodes(&series, &season)?);
    if next.len() < count {
        let mut seasons = client.seasons(&series)?.into_iter();
        seasons.by_ref().find(|candidate| candidate.id == season);
        for season in seasons {
            next.extend(client.episodes(&series, &season.id)?);
            if next.len() >= count {
                break;
            }
        }
    }
    next.truncate(count);
    Ok(next)
}
