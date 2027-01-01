//! The calls for watching together. What the group does arrives through the [`crate::Socket`].

use serde_json::{Value, json};

use crate::client::{Client, Method};
use crate::dto::{SyncPlayGroupDto, UtcTimeDto};
use crate::error::{Error, Result};
use crate::time::{format_utc, parse_utc};

/// Longer names are refused by the server. It counts as UTF-16 does.
const MAX_NAME: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPlayGroup {
    pub id: String,
    pub name: String,
    /// `Idle`, `Waiting`, `Paused` or `Playing`.
    pub state: String,
    pub participants: Vec<String>,
}

/// Where the player of this session is. Times and positions are in ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPlayMoment {
    pub when: i64,
    pub position: i64,
    pub playing: bool,
    pub playlist_item: String,
}

/// Something this session tells its group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncPlayCall {
    Create(String),
    Join(String),
    Leave,
    /// A new queue that starts with its first title at `start` ticks.
    Queue {
        items: Vec<String>,
        start: i64,
    },
    Unpause,
    Pause,
    Seek(i64),
    Next(String),
    Previous(String),
    Buffering(SyncPlayMoment),
    Ready(SyncPlayMoment),
    /// The others do not wait for this session.
    IgnoreWait(bool),
    /// Milliseconds that a message needs to the server.
    Ping(i64),
}

impl SyncPlayCall {
    fn request(&self) -> (&'static str, Option<Value>) {
        let item = |id: &String| Some(json!({ "PlaylistItemId": id }));
        match self {
            Self::Create(name) => ("New", Some(json!({ "GroupName": group_name(name) }))),
            Self::Join(id) => ("Join", Some(json!({ "GroupId": id }))),
            Self::Leave => ("Leave", None),
            Self::Queue { items, start } => (
                "SetNewQueue",
                Some(json!({
                    "PlayingQueue": items,
                    "PlayingItemPosition": 0,
                    "StartPositionTicks": start,
                })),
            ),
            Self::Unpause => ("Unpause", None),
            Self::Pause => ("Pause", None),
            Self::Seek(position) => ("Seek", Some(json!({ "PositionTicks": position }))),
            Self::Next(id) => ("NextItem", item(id)),
            Self::Previous(id) => ("PreviousItem", item(id)),
            Self::Buffering(moment) => ("Buffering", Some(moment.body())),
            Self::Ready(moment) => ("Ready", Some(moment.body())),
            Self::IgnoreWait(ignore) => ("SetIgnoreWait", Some(json!({ "IgnoreWait": ignore }))),
            Self::Ping(ping) => ("Ping", Some(json!({ "Ping": ping }))),
        }
    }
}

impl SyncPlayMoment {
    fn body(&self) -> Value {
        json!({
            "When": format_utc(self.when),
            "PositionTicks": self.position,
            "IsPlaying": self.playing,
            "PlaylistItemId": self.playlist_item,
        })
    }
}

/// The name the server gives a group that is created with this one.
pub fn group_name(name: &str) -> String {
    let mut left = MAX_NAME;
    name.trim()
        .chars()
        .take_while(|c| {
            let fits = c.len_utf16() <= left;
            left = left.saturating_sub(c.len_utf16());
            fits
        })
        .collect()
}

impl Client {
    /// The groups this user can join.
    pub fn sync_play_groups(&self) -> Result<Vec<SyncPlayGroup>> {
        let groups: Vec<SyncPlayGroupDto> = self.get("/SyncPlay/List", &[])?;
        Ok(groups
            .into_iter()
            .map(|group| SyncPlayGroup {
                id: group.group_id,
                name: group.group_name,
                state: group.state,
                participants: group.participants,
            })
            .collect())
    }

    pub fn sync_play(&self, call: &SyncPlayCall) -> Result<()> {
        let (name, body) = call.request();
        self.action(Method::Post, &format!("/SyncPlay/{name}"), body.as_ref())
    }

    /// The clock of the server: when it got the question and when it answered, in ticks.
    pub fn server_time(&self) -> Result<(i64, i64)> {
        let time: UtcTimeDto = self.get("/GetUtcTime", &[])?;
        parse_utc(&time.request_reception_time)
            .zip(parse_utc(&time.response_transmission_time))
            .ok_or_else(|| Error::Unexpected("no time".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_moments_as_the_server_reads_them() {
        let call = SyncPlayCall::Ready(SyncPlayMoment {
            when: 15_000_000,
            position: 20,
            playing: false,
            playlist_item: "p".into(),
        });
        let expected = json!({
            "When": "1970-01-01T00:00:01.5000000Z",
            "PositionTicks": 20,
            "IsPlaying": false,
            "PlaylistItemId": "p",
        });
        assert_eq!(call.request(), ("Ready", Some(expected)));
    }

    #[test]
    fn long_names_are_shortened() {
        assert_eq!(group_name("  Film night "), "Film night");
        assert_eq!(group_name(&"ä".repeat(300)).chars().count(), 200);
        assert_eq!(group_name(&"🎬".repeat(300)).chars().count(), 100);
    }
}
