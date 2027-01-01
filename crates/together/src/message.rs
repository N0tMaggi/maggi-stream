//! What the server says on the web socket. Unknown messages and values are ignored, so that
//! other versions of the server do no harm.

use maggi_jellyfin::time::{TICKS_PER_SECOND, parse_utc};
use serde_json::Value;

use crate::GroupState;

/// No title is longer than ten days.
const LONGEST: i64 = 10 * 24 * 3600 * TICKS_PER_SECOND;

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// The server wants a sign of life at least this often.
    KeepAlive {
        seconds: u64,
    },
    Order {
        group: String,
        order: Order,
    },
    Group {
        group: String,
        update: Update,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    Play,
    Pause,
    Seek,
    Stop,
}

/// What everybody in the group does at the same time. Times and positions are in ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub kind: OrderKind,
    /// On the clock of the server.
    pub when: i64,
    pub position: i64,
    /// Empty while the group has no title.
    pub playlist_item: String,
    pub emitted: i64,
}

impl Order {
    /// The server repeats its last order to somebody it thinks is lost.
    pub fn repeats(&self, other: &Self) -> bool {
        (self.kind, self.when, self.position, &self.playlist_item)
            == (other.kind, other.when, other.position, &other.playlist_item)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Update {
    Joined {
        name: String,
        state: GroupState,
        participants: Vec<String>,
    },
    /// This session is not in the group, or no longer.
    NotInGroup,
    Gone,
    NoLibraryAccess,
    UserJoined(String),
    UserLeft(String),
    State {
        state: GroupState,
        reason: String,
    },
    Queue(Queue),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queue {
    /// The title may be the same as before and still start again.
    pub restarts: bool,
    /// Somebody has chosen the title, it is not just the next one.
    pub chosen: bool,
    pub updated: i64,
    pub title: Option<Title>,
    pub start: i64,
    pub playing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    pub playlist_item: String,
    pub item: String,
    pub has_next: bool,
    pub has_previous: bool,
}

pub fn parse(text: &str) -> Option<Message> {
    let message: Value = serde_json::from_str(text).ok()?;
    let data = &message["Data"];
    match message["MessageType"].as_str()? {
        "ForceKeepAlive" => Some(Message::KeepAlive {
            seconds: data.as_u64().unwrap_or(60),
        }),
        "SyncPlayCommand" => Some(Message::Order {
            group: id(&data["GroupId"]),
            order: order(data)?,
        }),
        "SyncPlayGroupUpdate" => Some(Message::Group {
            group: id(&data["GroupId"]),
            update: update(data["Type"].as_str()?, &data["Data"])?,
        }),
        _ => None,
    }
}

pub fn state(name: &str) -> Option<GroupState> {
    match name {
        "Idle" => Some(GroupState::Idle),
        "Waiting" => Some(GroupState::Waiting),
        "Paused" => Some(GroupState::Paused),
        "Playing" => Some(GroupState::Playing),
        _ => None,
    }
}

/// The server writes the same id with and without dashes, and a missing one as zeros.
pub fn normal_id(id: &str) -> String {
    let dashed = id.len() == 36 && id.bytes().filter(|b| *b == b'-').count() == 4;
    let plain: String = id.chars().filter(|c| !dashed || *c != '-').collect();
    let is_guid = plain.len() == 32 && plain.bytes().all(|b| b.is_ascii_hexdigit());
    match is_guid {
        true if plain.bytes().all(|b| b == b'0') => String::new(),
        true => plain.to_ascii_lowercase(),
        false => id.to_owned(),
    }
}

pub fn seconds(ticks: i64) -> f64 {
    ticks as f64 / TICKS_PER_SECOND as f64
}

/// Never negative and never far too large. Broken numbers become 0.
pub fn ticks(seconds: f64) -> i64 {
    sane((seconds.max(0.0) * TICKS_PER_SECOND as f64).round() as i64)
}

/// Calculating with a broken position must not overflow.
fn sane(position: i64) -> i64 {
    position.clamp(0, LONGEST)
}

fn id(value: &Value) -> String {
    normal_id(value.as_str().unwrap_or_default())
}

fn order(data: &Value) -> Option<Order> {
    let when = parse_utc(data["When"].as_str()?)?;
    Some(Order {
        kind: match data["Command"].as_str()? {
            "Unpause" => OrderKind::Play,
            "Pause" => OrderKind::Pause,
            "Seek" => OrderKind::Seek,
            "Stop" => OrderKind::Stop,
            _ => return None,
        },
        when,
        position: sane(data["PositionTicks"].as_i64().unwrap_or(0)),
        playlist_item: id(&data["PlaylistItemId"]),
        emitted: data["EmittedAt"]
            .as_str()
            .and_then(parse_utc)
            .unwrap_or(when),
    })
}

fn update(kind: &str, data: &Value) -> Option<Update> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    Some(match kind {
        "GroupJoined" => Update::Joined {
            name: text(&data["GroupName"]),
            state: state(data["State"].as_str()?)?,
            participants: data["Participants"]
                .as_array()
                .map(|names| names.iter().map(text).collect())
                .unwrap_or_default(),
        },
        "GroupLeft" | "NotInGroup" => Update::NotInGroup,
        "GroupDoesNotExist" => Update::Gone,
        "LibraryAccessDenied" => Update::NoLibraryAccess,
        "UserJoined" => Update::UserJoined(text(data)),
        "UserLeft" => Update::UserLeft(text(data)),
        "StateUpdate" => Update::State {
            state: state(data["State"].as_str()?)?,
            reason: text(&data["Reason"]),
        },
        "PlayQueue" => Update::Queue(queue(data)?),
        _ => return None,
    })
}

fn queue(data: &Value) -> Option<Queue> {
    let list = data["Playlist"].as_array()?;
    let index = data["PlayingItemIndex"]
        .as_u64()
        .and_then(|index| usize::try_from(index).ok());
    // Another app may have set the queue to repeat.
    let repeats = data["RepeatMode"]
        .as_str()
        .is_some_and(|mode| mode != "RepeatNone");
    let title = index.and_then(|index| {
        let entry = list.get(index)?;
        Some(Title {
            playlist_item: id(&entry["PlaylistItemId"]),
            item: id(&entry["ItemId"]),
            has_next: repeats || index + 1 < list.len(),
            has_previous: repeats || index > 0,
        })
    });
    Some(Queue {
        restarts: matches!(
            data["Reason"].as_str(),
            Some("NewPlaylist" | "SetCurrentItem" | "NextItem" | "PreviousItem")
        ),
        chosen: data["Reason"] == "NewPlaylist",
        updated: data["LastUpdate"].as_str().and_then(parse_utc).unwrap_or(0),
        title,
        start: sane(data["StartPositionTicks"].as_i64().unwrap_or(0)),
        playing: data["IsPlaying"].as_bool().unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_order() {
        let text = r#"{"MessageType":"SyncPlayCommand","MessageId":"x","Data":{
            "GroupId":"A0000000-0000-0000-0000-00000000000b","Command":"Unpause",
            "PlaylistItemId":"00000000000000000000000000000000","PositionTicks":50000000,
            "When":"1970-01-01T00:00:02Z","EmittedAt":"1970-01-01T00:00:01Z"}}"#;
        let expected = Order {
            kind: OrderKind::Play,
            when: 20_000_000,
            position: 50_000_000,
            playlist_item: String::new(),
            emitted: 10_000_000,
        };
        assert_eq!(
            parse(text),
            Some(Message::Order {
                group: "a000000000000000000000000000000b".into(),
                order: expected
            })
        );
    }

    #[test]
    fn reads_the_queue() {
        let queue = |index: i64, repeat: &str| {
            let text = serde_json::json!({
                "MessageType": "SyncPlayGroupUpdate",
                "Data": { "GroupId": "g", "Type": "PlayQueue", "Data": {
                    "Reason": "NextItem", "LastUpdate": "1970-01-01T00:00:01Z",
                    "Playlist": [
                        { "ItemId": "a", "PlaylistItemId": "1" },
                        { "ItemId": "b", "PlaylistItemId": "2" },
                    ],
                    "PlayingItemIndex": index, "StartPositionTicks": 7, "IsPlaying": false,
                    "RepeatMode": repeat,
                }}
            });
            match parse(&text.to_string()) {
                Some(Message::Group {
                    update: Update::Queue(queue),
                    ..
                }) => queue,
                other => panic!("{other:?}"),
            }
        };
        let last = queue(1, "RepeatNone");
        assert_eq!(
            (last.start, last.updated, last.restarts),
            (7, 10_000_000, true)
        );
        let title = last.title.unwrap();
        assert_eq!(
            (title.item.as_str(), title.has_next, title.has_previous),
            ("b", false, true)
        );
        assert!(queue(1, "RepeatAll").title.unwrap().has_next);
        // The queue of a group that was created while something unknown was playing.
        assert_eq!(queue(-1, "RepeatNone").title, None);
    }

    #[test]
    fn ignores_what_it_does_not_know() {
        for text in [
            "",
            "[]",
            r#"{"MessageType":"Sessions","Data":[]}"#,
            r#"{"MessageType":"SyncPlayCommand","Data":{"Command":"Dance","When":"1970-01-01T00:00:00Z"}}"#,
            r#"{"MessageType":"SyncPlayGroupUpdate","Data":{"Type":"Poll","Data":{}}}"#,
            r#"{"MessageType":"SyncPlayGroupUpdate","Data":{"Type":"PlayQueue","Data":null}}"#,
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn ids_are_the_same_with_and_without_dashes() {
        assert_eq!(
            normal_id("ABCDEF00-0000-0000-0000-000000000001"),
            "abcdef00000000000000000000000001"
        );
        assert_eq!(normal_id("00000000-0000-0000-0000-000000000000"), "");
        assert_eq!(normal_id("movie-1"), "movie-1");
    }
}
