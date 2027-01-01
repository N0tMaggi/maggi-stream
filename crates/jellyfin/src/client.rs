use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use ureq::Agent;

use crate::address::ServerAddress;
use crate::dto::{AuthenticationDto, ItemDto, PlaybackInfoDto, QueryResultDto, ServerInfoDto};
use crate::error::{Error, Result};
use crate::http::{self, Download, encode};
use crate::map;
use crate::media::{
    Image, ImageKind, ItemKind, ItemQuery, Library, MediaItem, MediaItemDetails, Page, SortBy, User,
};
use crate::playback::{self, PlaybackProgress, PlaybackRequest, PlaybackSource};
use crate::session::{Session, Token};

const LIST_FIELDS: (&str, &str) = ("Fields", "Overview,Genres");

/// How this installation introduces itself to the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub client: String,
    pub name: String,
    /// Stable per installation. Jellyfin keeps one session per device id.
    pub id: String,
    pub version: String,
}

impl Device {
    /// Random id for the first start. Save it, for example in [`crate::Saved`].
    pub fn new_id() -> Result<String> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| Error::Unexpected(e.to_string()))?;
        Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// What the user calls this computer, for [`Self::name`].
    #[cfg(windows)]
    pub fn computer_name() -> String {
        std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into())
    }

    /// What the user calls this computer, for [`Self::name`].
    #[cfg(target_os = "linux")]
    pub fn computer_name() -> String {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .ok()
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "Linux".into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Delete,
}

impl Method {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Delete => "DELETE",
        }
    }
}

type Query<'a> = &'a [(&'a str, &'a str)];

/// Talks to one server. Clones share connections.
#[derive(Clone)]
pub struct Client {
    agent: Agent,
    base: Arc<str>,
    device: Arc<Device>,
    session: Option<Arc<Session>>,
}

impl Client {
    pub fn new(server: &ServerAddress, device: Device) -> Self {
        Self {
            agent: http::agent(&user_agent(&device)),
            base: server.as_str().into(),
            device: Arc::new(device),
            session: None,
        }
    }

    #[must_use]
    pub fn with_session(mut self, session: Option<Session>) -> Self {
        self.session = session.map(Arc::new);
        self
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_deref()
    }

    pub fn server(&self) -> &str {
        &self.base
    }

    /// Value of the `Authorization` header, needed by mpv for media requests.
    pub fn authorization(&self) -> String {
        let device = &self.device;
        let mut fields = vec![
            ("Client", device.client.as_str()),
            ("Device", &device.name),
            ("DeviceId", &device.id),
            ("Version", &device.version),
        ];
        if let Some(session) = &self.session {
            fields.push(("Token", session.token.expose()));
        }
        let fields: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!("{name}=\"{}\"", encode(value)))
            .collect();
        format!("MediaBrowser {}", fields.join(", "))
    }

    pub(crate) fn user_agent(&self) -> String {
        user_agent(&self.device)
    }

    /// Absolute URL without credentials.
    pub fn url(&self, path: &str, query: &[(String, String)]) -> String {
        format!("{}{path}{}", self.base, http::search(query))
    }

    // --- Server and session ---

    /// Works without signing in. Fails when the address is not a Jellyfin server.
    pub fn server_info(&self) -> Result<ServerInfo> {
        let info: ServerInfoDto = self.get("/System/Info/Public", &[])?;
        if info.version.is_empty() {
            return Err(Error::Unexpected("this is not a Jellyfin server".into()));
        }
        Ok(ServerInfo {
            name: info.server_name,
            version: info.version,
        })
    }

    /// Signs in and returns the session. Continue with [`Self::with_session`].
    pub fn sign_in(&self, username: &str, password: &str) -> Result<Session> {
        let body = json!({ "Username": username, "Pw": password });
        let anonymous = self.clone().with_session(None);
        let answer: AuthenticationDto =
            anonymous.json(Method::Post, "/Users/AuthenticateByName", &[], Some(&body))?;
        if answer.access_token.is_empty() || answer.user.id.is_empty() {
            return Err(Error::Unexpected("no access token".into()));
        }
        Ok(Session {
            token: Token::new(answer.access_token),
            user: map::user(answer.user),
        })
    }

    /// Ends the session on the server. Remove the stored one in any case.
    pub fn sign_out(&self) -> Result<()> {
        self.action(Method::Post, "/Sessions/Logout", None)
    }

    /// Asks the server whether the session is still valid.
    pub fn current_user(&self) -> Result<User> {
        self.get("/Users/Me", &[]).map(map::user)
    }

    // --- Library ---

    pub fn libraries(&self) -> Result<Vec<Library>> {
        let views: QueryResultDto<ItemDto> = self.get("/UserViews", &[])?;
        Ok(views.items.into_iter().filter_map(map::library).collect())
    }

    pub fn resume(&self, limit: u32) -> Result<Vec<MediaItem>> {
        self.list(
            "/UserItems/Resume",
            &[("Limit", &limit.to_string()), ("MediaTypes", "Video")],
        )
    }

    pub fn next_up(&self, limit: u32) -> Result<Vec<MediaItem>> {
        // Started episodes are already part of `resume`.
        let limit = limit.to_string();
        self.list(
            "/Shows/NextUp",
            &[("Limit", &limit), ("EnableResumable", "false")],
        )
    }

    pub fn latest(&self, library_id: &str, limit: u32) -> Result<Vec<MediaItem>> {
        let limit = limit.to_string();
        let items: Vec<ItemDto> = self.get(
            "/Items/Latest",
            &[("ParentId", library_id), ("Limit", &limit), LIST_FIELDS],
        )?;
        Ok(items.into_iter().map(map::media_item).collect())
    }

    pub fn items(&self, query: &ItemQuery) -> Result<Page<MediaItem>> {
        let parameters = item_parameters(query);
        let parameters: Vec<(&str, &str)> = parameters
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let result: QueryResultDto<ItemDto> = self.get("/Items", &parameters)?;
        let items: Vec<MediaItem> = result.items.into_iter().map(map::media_item).collect();
        let total = result.total_record_count.unwrap_or(items.len() as u32);
        Ok(Page { items, total })
    }

    pub fn search(&self, text: &str, limit: u32) -> Result<Vec<MediaItem>> {
        let query = ItemQuery {
            search: Some(text.to_owned()),
            kinds: vec![ItemKind::Movie, ItemKind::Series, ItemKind::Episode],
            limit: Some(limit),
            ..Default::default()
        };
        Ok(self.items(&query)?.items)
    }

    pub fn genres(&self, library_id: &str) -> Result<Vec<String>> {
        let genres: QueryResultDto<ItemDto> = self.get(
            "/Genres",
            &[
                ("ParentId", library_id),
                ("SortBy", "SortName"),
                ("IncludeItemTypes", "Movie,Series"),
            ],
        )?;
        Ok(genres
            .items
            .into_iter()
            .map(|g| g.name)
            .filter(|n| !n.is_empty())
            .collect())
    }

    pub fn item(&self, id: &str) -> Result<MediaItemDetails> {
        self.get(&format!("/Items/{}", encode(id)), &[])
            .map(map::media_item_details)
    }

    pub fn seasons(&self, series_id: &str) -> Result<Vec<MediaItem>> {
        self.list(&format!("/Shows/{}/Seasons", encode(series_id)), &[])
    }

    pub fn episodes(&self, series_id: &str, season_id: &str) -> Result<Vec<MediaItem>> {
        self.list(
            &format!("/Shows/{}/Episodes", encode(series_id)),
            &[("SeasonId", season_id)],
        )
    }

    pub fn similar(&self, id: &str, limit: u32) -> Result<Vec<MediaItem>> {
        self.list(
            &format!("/Items/{}/Similar", encode(id)),
            &[("Limit", &limit.to_string())],
        )
    }

    pub fn set_favorite(&self, id: &str, favorite: bool) -> Result<()> {
        self.toggle("UserFavoriteItems", id, favorite)
    }

    pub fn set_played(&self, id: &str, played: bool) -> Result<()> {
        self.toggle("UserPlayedItems", id, played)
    }

    // --- Playback ---

    /// Asks how to play a title with mpv. Everything mpv can decode, which is
    /// practically every file, plays directly.
    pub fn playback(&self, request: &PlaybackRequest) -> Result<PlaybackSource> {
        let path = format!("/Items/{}/PlaybackInfo", encode(&request.item_id));
        let body = playback::info_body(request);
        let info: PlaybackInfoDto = self.json(Method::Post, &path, &[], Some(&body))?;
        playback::source(self, request, info)
    }

    /// The original file from the byte `from` on, for keeping it on this computer.
    pub fn download(&self, item_id: &str, version_id: &str, from: u64) -> Result<Download> {
        let query = [("static", "true"), ("mediaSourceId", version_id)]
            .map(|(name, value)| (name.to_owned(), value.to_owned()));
        let url = self.url(&format!("/Videos/{}/stream", encode(item_id)), &query);
        http::download(&self.agent, &url, &self.authorization(), from)
    }

    pub fn report_start(&self, progress: &PlaybackProgress<'_>) -> Result<()> {
        self.action(
            Method::Post,
            "/Sessions/Playing",
            Some(&playback::progress_body(progress)),
        )
    }

    /// Call every few seconds and after pausing or seeking.
    pub fn report_progress(&self, progress: &PlaybackProgress<'_>) -> Result<()> {
        let body = playback::progress_body(progress);
        self.action(Method::Post, "/Sessions/Playing/Progress", Some(&body))
    }

    pub fn report_stopped(&self, progress: &PlaybackProgress<'_>) -> Result<()> {
        let body = playback::stopped_body(progress);
        self.action(Method::Post, "/Sessions/Playing/Stopped", Some(&body))
    }

    // --- Images ---

    /// Encoded image (JPEG, PNG or WebP), at most `width` pixels wide.
    pub fn item_image(&self, item: &MediaItem, kind: ImageKind, width: u32) -> Result<Vec<u8>> {
        let image = item.images.get(kind).ok_or(Error::NotFound)?;
        let still =
            kind == ImageKind::Thumb && item.kind == ItemKind::Episode && image.item_id == item.id;
        let name = match kind {
            ImageKind::Poster => "Primary",
            ImageKind::Thumb if still => "Primary",
            ImageKind::Thumb => "Thumb",
            ImageKind::Backdrop => "Backdrop",
            ImageKind::Logo => "Logo",
        };
        self.image(image, name, width)
    }

    /// `name` is Jellyfin's image type, for example `Primary`.
    pub fn image(&self, image: &Image, name: &str, width: u32) -> Result<Vec<u8>> {
        let path = format!("/Items/{}/Images/{}", encode(&image.item_id), encode(name));
        let query = [
            ("Tag".to_owned(), image.tag.clone()),
            ("MaxWidth".to_owned(), width.to_string()),
            ("Quality".to_owned(), "90".to_owned()),
        ];
        self.request(Method::Get, &path, &query, None)
            .map(|(_, body)| body)
    }

    // --- Plumbing ---

    /// Sends any request with this session. Returns content type and body.
    /// `path` must start with a slash and already be encoded.
    pub fn request(
        &self,
        method: Method,
        path: &str,
        query: &[(String, String)],
        body: Option<&Value>,
    ) -> Result<(Option<String>, Vec<u8>)> {
        if !path.starts_with('/') {
            return Err(Error::Unexpected("invalid path".into()));
        }
        let answer = http::send(
            &self.agent,
            method.as_str(),
            &self.url(path, query),
            &self.authorization(),
            body.map(|b| b.to_string().into_bytes()),
        )?;
        Ok((answer.content_type, answer.body))
    }

    fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        query: Query<'_>,
        body: Option<&Value>,
    ) -> Result<T> {
        let query: Vec<(String, String)> = query
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        let (_, answer) = self.request(method, path, &query, body)?;
        serde_json::from_slice(&answer).map_err(|_| Error::Unexpected("not valid JSON".into()))
    }

    pub(crate) fn get<T: DeserializeOwned>(&self, path: &str, query: Query<'_>) -> Result<T> {
        self.json(Method::Get, path, query, None)
    }

    fn list(&self, path: &str, query: Query<'_>) -> Result<Vec<MediaItem>> {
        let query = [query, &[LIST_FIELDS]].concat();
        let result: QueryResultDto<ItemDto> = self.get(path, &query)?;
        Ok(result.items.into_iter().map(map::media_item).collect())
    }

    pub(crate) fn action(&self, method: Method, path: &str, body: Option<&Value>) -> Result<()> {
        self.request(method, path, &[], body).map(drop)
    }

    fn toggle(&self, collection: &str, id: &str, on: bool) -> Result<()> {
        let method = if on { Method::Post } else { Method::Delete };
        self.action(method, &format!("/{collection}/{}", encode(id)), None)
    }
}

fn user_agent(device: &Device) -> String {
    format!("{}/{}", device.client, device.version)
}

fn item_parameters(query: &ItemQuery) -> Vec<(&'static str, String)> {
    let kinds = if query.kinds.is_empty() {
        &[ItemKind::Movie, ItemKind::Series, ItemKind::Collection][..]
    } else {
        &query.kinds
    };
    let kinds: Vec<&str> = kinds.iter().map(|k| map::item_type(*k)).collect();
    let mut parameters = vec![
        ("Recursive", "true".to_owned()),
        ("CollapseBoxSetItems", "false".to_owned()),
        (LIST_FIELDS.0, LIST_FIELDS.1.to_owned()),
        ("IncludeItemTypes", kinds.join(",")),
    ];
    let mut add = |name, value: Option<String>| parameters.extend(value.map(|v| (name, v)));
    add("ParentId", query.library_id.clone());
    add("SearchTerm", query.search.clone());
    add("Genres", query.genre.clone());
    add("IsFavorite", query.favorite.map(|v| v.to_string()));
    add("IsPlayed", query.unplayed.map(|v| (!v).to_string()));
    add("StartIndex", query.offset.map(|v| v.to_string()));
    add("Limit", query.limit.map(|v| v.to_string()));
    if let Some(sort) = query.sort {
        let fields = match sort {
            SortBy::Name => "SortName",
            SortBy::Added => "DateCreated,SortName",
            SortBy::Released => "PremiereDate,ProductionYear,SortName",
            SortBy::Rating => "CommunityRating,SortName",
            SortBy::Random => "Random",
        };
        add("SortBy", Some(fields.to_owned()));
        let order = if query.descending {
            "Descending"
        } else {
            "Ascending"
        };
        add("SortOrder", Some(order.to_owned()));
    }
    parameters
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> Client {
        let device = Device {
            client: "maggi-stream".into(),
            name: "PC \"1\"".into(),
            id: "d1".into(),
            version: "0.1.0".into(),
        };
        Client::new(
            &ServerAddress::parse("http://localhost:1/base").unwrap(),
            device,
        )
    }

    #[test]
    fn authorization_is_encoded_and_carries_the_token_only_when_signed_in() {
        let anonymous = "MediaBrowser Client=\"maggi-stream\", Device=\"PC%20%221%22\", \
                         DeviceId=\"d1\", Version=\"0.1.0\"";
        assert_eq!(client().authorization(), anonymous);
        let session = Session {
            token: Token::new("t".into()),
            user: User {
                id: "u".into(),
                name: "n".into(),
                avatar_tag: None,
                can_manage_subtitles: false,
            },
        };
        let signed_in = client().with_session(Some(session));
        assert_eq!(
            signed_in.authorization(),
            format!("{anonymous}, Token=\"t\"")
        );
    }

    #[test]
    fn builds_urls_below_the_base_path() {
        assert_eq!(
            client().url("/Items", &[("a".into(), "b c".into())]),
            "http://localhost:1/base/Items?a=b%20c"
        );
    }

    #[test]
    fn unreachable_servers_are_reported_as_such() {
        assert_eq!(client().server_info().unwrap_err().code(), "unreachable");
    }

    #[test]
    fn item_queries_leave_out_what_is_not_set() {
        let names = |q: &ItemQuery| item_parameters(q).iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!(
            names(&ItemQuery::default()),
            [
                "Recursive",
                "CollapseBoxSetItems",
                "Fields",
                "IncludeItemTypes"
            ]
        );
        let query = ItemQuery {
            unplayed: Some(true),
            sort: Some(SortBy::Added),
            ..Default::default()
        };
        let parameters = item_parameters(&query);
        assert!(parameters.contains(&("IsPlayed", "false".into())));
        assert!(parameters.contains(&("SortOrder", "Ascending".into())));
    }
}
