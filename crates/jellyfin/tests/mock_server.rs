//! Runs against `tools/mock-jellyfin`:
//! `npm start -w @maggi-stream/mock-jellyfin`, then
//! `cargo test -p maggi-jellyfin --test mock_server -- --ignored`

#![allow(clippy::unwrap_used)]

use maggi_jellyfin::{
    Client, Device, ImageKind, ItemKind, ItemQuery, PlayMethod, PlaybackProgress, PlaybackRequest,
    ServerAddress,
};

fn client() -> Client {
    let address = std::env::var("MOCK_JELLYFIN").unwrap_or("http://127.0.0.1:8097".into());
    let device = Device {
        client: "maggi-stream".into(),
        name: "Test".into(),
        id: Device::new_id().unwrap(),
        version: "0.1.0".into(),
    };
    Client::new(&ServerAddress::parse(&address).unwrap(), device)
}

#[test]
#[ignore = "needs the mock server"]
fn signs_in_browses_and_plays() {
    let client = client();
    assert_eq!(client.server_info().unwrap().name, "Mock Jellyfin");
    assert_eq!(
        client.sign_in("demo", "wrong").unwrap_err().code(),
        "unauthorized"
    );
    let session = client.sign_in("demo", "demo").unwrap();
    let client = client.with_session(Some(session));
    assert_eq!(client.current_user().unwrap().name, "demo");
    assert!(client.current_user().unwrap().can_manage_subtitles);

    let libraries = client.libraries().unwrap();
    assert!(!libraries.is_empty());
    let page = client
        .items(&ItemQuery {
            limit: Some(5),
            ..Default::default()
        })
        .unwrap();
    assert!(page.items.len() <= 5 && page.total as usize >= page.items.len());
    client.latest(&libraries[0].id, 4).unwrap();
    client.next_up(4).unwrap();
    client.resume(4).unwrap();
    client.genres(&libraries[0].id).unwrap();

    let query = ItemQuery {
        kinds: vec![ItemKind::Series],
        ..Default::default()
    };
    let series = client.items(&query).unwrap().items.remove(0);
    let season = client.seasons(&series.id).unwrap().remove(0);
    assert!(!client.episodes(&series.id, &season.id).unwrap().is_empty());

    let query = ItemQuery {
        kinds: vec![ItemKind::Movie],
        ..Default::default()
    };
    let movie = client.items(&query).unwrap().items.remove(0);
    assert!(!client.search(&movie.title, 5).unwrap().is_empty());
    assert!(!client.item(&movie.id).unwrap().versions.is_empty());
    assert!(
        !client
            .item_image(&movie, ImageKind::Poster, 300)
            .unwrap()
            .is_empty()
    );
    client.set_favorite(&movie.id, true).unwrap();
    assert!(client.item(&movie.id).unwrap().item.favorite);
    client.set_favorite(&movie.id, false).unwrap();

    let request = PlaybackRequest {
        item_id: movie.id,
        ..Default::default()
    };
    let source = client.playback(&request).unwrap();
    assert_eq!(source.method, PlayMethod::Direct);
    assert!(!source.url.to_lowercase().contains("key"));
    let progress = PlaybackProgress {
        source: &source,
        position_seconds: 3.0,
        paused: false,
        muted: false,
        volume: 1.0,
    };
    client.report_start(&progress).unwrap();
    client.report_progress(&progress).unwrap();
    client.report_stopped(&progress).unwrap();

    client.sign_out().unwrap();
    assert_eq!(client.libraries().unwrap_err().code(), "unauthorized");
}
