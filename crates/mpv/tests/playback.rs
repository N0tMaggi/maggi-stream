//! Plays a generated clip with every built-in preset. Needs mpv (on Windows see
//! `tools/fetch-mpv.ps1`), ffmpeg and a GPU, therefore ignored by default:
//! `cargo test -p maggi-mpv --test playback -- --ignored --nocapture`
//!
//! `MAGGI_SHOTS` names a folder for screenshots of the result, `MAGGI_CLIP`
//! another 640x360 clip for the preset test.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use maggi_mpv::enhance::{EnhanceSettings, built_in_presets};
use maggi_mpv::{
    LoadRequest, MpvConfig, Player, PlayerEvent, Status, SubtitleChoice, TrackKind, display,
};

#[cfg(windows)]
fn executable() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/desktop/src-tauri/binaries/mpv.exe")
}

#[cfg(target_os = "linux")]
fn executable() -> PathBuf {
    maggi_mpv::find_mpv().unwrap()
}

fn scratch() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// 360p, strongly compressed, two audio tracks and one subtitle track.
fn clip() -> PathBuf {
    let path = scratch().join("clip.mkv");
    if path.exists() {
        return path;
    }
    let subtitles = scratch().join("clip.srt");
    fs::write(&subtitles, "1\n00:00:00,000 --> 00:01:00,000\nSubtitle\n").unwrap();
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y"])
        .args(["-f", "lavfi", "-i", "testsrc2=s=640x360:r=24:d=60"])
        .args([
            "-f",
            "lavfi",
            "-i",
            "gradients=s=640x360:r=24:d=60:c0=0x101828:c1=0x5070a0",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=f=220:d=60",
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=60",
        ])
        .arg("-i")
        .arg(&subtitles)
        .args([
            "-filter_complex",
            "[0][1]blend=all_expr='if(gt(X,W/2),B,A)'[v]",
        ])
        .args(["-map", "[v]", "-map", "2", "-map", "3", "-map", "4"])
        .args([
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-b:v", "350k", "-c:a", "aac",
        ])
        .args(["-c:s", "srt"])
        .arg(&path)
        .status()
        .unwrap()
        .success();
    assert!(ok, "ffmpeg failed");
    path
}

fn start(
    name: &str,
    extra: impl FnOnce(&mut MpvConfig),
) -> (Player, Receiver<PlayerEvent>, PathBuf) {
    let log = scratch().join(format!("{name}.log"));
    let nvidia = display::nvidia_adapter();
    let mut config = MpvConfig::new(executable(), scratch().join("cache"));
    config.adapter = nvidia.as_ref().map(|a| a.name.clone());
    config.log_file = Some(log.clone());
    extra(&mut config);
    let (sender, events) = mpsc::channel();
    let player = Player::start(&config, nvidia.is_some_and(|a| a.rtx), move |event| {
        let _ = sender.send(event);
    })
    .unwrap();
    // The computers of GitHub have no sound server, and looking for one sometimes never ends
    // in the library of PipeWire 1.6.
    #[cfg(target_os = "linux")]
    player.mpv().set("ao", "alsa").unwrap();
    // Keeps the windows of the test in the background, where mpv can do that.
    let _ = player.mpv().set("focus-on", "never");
    player.mpv().set("border", false).unwrap();
    resize(&player, (1280, 720));
    (player, events, log)
}

/// The window stays left of all monitors, so that tests do not cover anything.
fn resize(player: &Player, (width, height): (u32, u32)) {
    let geometry = format!("{width}x{height}+-20000+0");
    player.mpv().set("geometry", geometry).unwrap();
    player.set_surface((width, height), false);
}

fn wait_for(player: &Player, what: &str, condition: impl Fn(&Player) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition(player) {
        assert!(
            Instant::now() < deadline,
            "timed out: {what}, state {:?}",
            player.state()
        );
        thread::sleep(Duration::from_millis(20));
    }
}

fn problems(log: &Path) -> Vec<String> {
    let text = fs::read_to_string(log).unwrap_or_default();
    text.lines()
        // Lists of extensions, and a computer without hardware decoding.
        .filter(|line| {
            !["EGL_", "vaapi", "hwaccel initialisation"]
                .iter()
                .any(|harmless| line.contains(harmless))
        })
        .filter(|line| {
            let lower = line.to_lowercase().replace("(0 errors", "");
            (line.contains("][e]") || line.contains("][f]") || lower.contains("shader"))
                && ["error", "failed", "invalid", "unknown", "undeclared"]
                    .iter()
                    .any(|word| lower.contains(word))
        })
        .map(str::to_owned)
        .collect()
}

#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn plays_every_preset_without_errors_or_drops() {
    let (player, _events, log) = start("presets", |_| {});
    player.set_muted(true).unwrap();
    resize(&player, (2560, 1440));
    let url = std::env::var("MAGGI_CLIP").unwrap_or_else(|_| clip().display().to_string());
    player
        .load(LoadRequest {
            url,
            ..Default::default()
        })
        .unwrap();
    wait_for(&player, "playback", |p| p.state().status == Status::Playing);

    let shots = std::env::var_os("MAGGI_SHOTS").map(PathBuf::from);
    let mut failures = Vec::new();
    for preset in built_in_presets() {
        player.seek(1.0).unwrap();
        player.set_enhance(preset.settings.clone());
        thread::sleep(Duration::from_millis(1500));
        let before = player.stats().unwrap();
        thread::sleep(Duration::from_secs(3));
        let after = player.stats().unwrap();
        let dropped = after.dropped_frames - before.dropped_frames;
        println!(
            "{:<10} dropped {dropped}, gpu {:.2} ms, a/v {:.1} ms, {}x{} -> {}x{}, vf {}",
            preset.id,
            after.frame_time_ms.unwrap_or_default(),
            after.av_sync_ms.unwrap_or_default(),
            after.source_width,
            after.source_height,
            after.output_width,
            after.output_height,
            player.mpv().get("vf").unwrap(),
        );
        assert_eq!((after.source_width, after.source_height), (640, 360));
        if dropped > 1 {
            failures.push(format!("{}: {dropped} dropped frames", preset.id));
        }
        if let Some(dir) = &shots {
            fs::create_dir_all(dir).unwrap();
            player
                .mpv()
                .screenshot(&dir.join(format!("{}.png", preset.id)))
                .unwrap();
        }
    }
    drop(player);
    failures.extend(problems(&log));
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn every_control_compiles_on_its_own() {
    let (player, _events, log) = start("controls", |_| {});
    player.set_muted(true).unwrap();
    player
        .load(LoadRequest {
            url: clip().display().to_string(),
            ..Default::default()
        })
        .unwrap();
    wait_for(&player, "playback", |p| p.state().status == Status::Playing);
    let shots = std::env::var_os("MAGGI_SHOTS").map(PathBuf::from);
    let cases = [
        ("upscaler", serde_json::json!("bilinear")),
        ("upscaler", serde_json::json!("lanczos")),
        ("upscaler", serde_json::json!("fsr")),
        ("upscaler", serde_json::json!("ai")),
        ("targetResolution", serde_json::json!("1080p")),
        ("targetResolution", serde_json::json!("4k")),
        ("deblock", serde_json::json!(100)),
        ("denoise", serde_json::json!(100)),
        ("deband", serde_json::json!(100)),
        ("clarity", serde_json::json!(100)),
        ("sharpen", serde_json::json!(100)),
        ("grain", serde_json::json!(100)),
        ("temperature", serde_json::json!(80)),
        ("vignette", serde_json::json!(100)),
    ];
    player.set_compare(Some(0.4));
    for (key, value) in cases {
        let input = serde_json::json!({ "engine": "custom", key: value });
        player.set_enhance(EnhanceSettings::sanitize(&input));
        thread::sleep(Duration::from_millis(500));
        if let Some(dir) = &shots {
            let name = format!("{key}-{}.png", value.to_string().replace('"', ""));
            fs::create_dir_all(dir).unwrap();
            player.mpv().screenshot(&dir.join(name)).unwrap();
        }
    }
    drop(player);
    assert_eq!(problems(&log), Vec::<String>::new());
}

/// Left, right, top and bottom distance of the picture to the window.
fn margins(player: &Player) -> [i64; 4] {
    let output = player.mpv().get("osd-dimensions").unwrap();
    ["ml", "mr", "mt", "mb"].map(|key| output[key].as_i64().unwrap())
}

#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn frames_the_picture_and_follows_the_window() {
    let (player, _events, log) = start("framing", |_| {});
    player.set_muted(true).unwrap();
    player
        .load(LoadRequest {
            url: clip().display().to_string(),
            ..Default::default()
        })
        .unwrap();
    wait_for(&player, "playback", |p| p.state().status == Status::Playing);
    // The clip is 16:9.
    let cases = [
        ((1200, 900), json!({}), [0, 0, 112, 113]),
        ((1200, 900), json!({ "fit": "fill" }), [-200, -200, 0, 0]),
        ((1200, 900), json!({ "fit": "stretch" }), [0, 0, 0, 0]),
        (
            (1200, 900),
            json!({ "fit": "stretch", "zoom": 1.5 }),
            [-300, -300, -225, -225],
        ),
        (
            (1600, 800),
            json!({ "fit": "stretch", "zoom": 1.5 }),
            [-400, -400, -200, -200],
        ),
        ((1600, 800), json!({ "aspect": "4:3" }), [266, 267, 0, 0]),
        (
            (1600, 800),
            json!({ "aspect": "2.39:1", "fit": "fill", "zoom": 2 }),
            [-1112, -1112, -400, -400],
        ),
        ((1600, 800), json!({}), [89, 89, 0, 0]),
    ];
    for engine in ["native", "custom"] {
        for (size, mut settings, expected) in cases.clone() {
            settings["engine"] = engine.into();
            settings["sharpen"] = 50.into();
            resize(&player, size);
            player.set_enhance(EnhanceSettings::sanitize(&settings));
            thread::sleep(Duration::from_millis(700));
            // Without a graphics card a single frame takes longer than that.
            wait_for(&player, &format!("{size:?} {settings}"), |p| {
                let mut pairs = margins(p).into_iter().zip(expected);
                pairs.all(|(a, b)| a.abs_diff(b) <= 1)
            });
            let stats = player.stats().unwrap();
            assert!(stats.output_width <= size.0 && stats.output_height <= size.1);
            assert_eq!((stats.source_width, stats.source_height), (640, 360));
        }
    }
    drop(player);
    assert_eq!(problems(&log), Vec::<String>::new());
}

#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn selects_tracks_seeks_and_ends() {
    let (player, _events, _log) = start("control", |c| c.memory = maggi_mpv::MemoryProfile::LOW);
    player.set_muted(true).unwrap();
    player
        .load(LoadRequest {
            url: clip().display().to_string(),
            start_seconds: 5.0,
            audio: Some(1),
            subtitles: SubtitleChoice::Embedded(0),
            ..Default::default()
        })
        .unwrap();
    wait_for(&player, "playback", |p| p.state().status == Status::Playing);
    assert!(player.state().position_seconds >= 4.0);
    let selected: Vec<_> = player
        .mpv()
        .tracks()
        .unwrap()
        .into_iter()
        .filter(|t| t.selected && t.kind != TrackKind::Video)
        .map(|t| t.stream_index)
        .collect();
    assert_eq!(selected, [Some(2), Some(3)]);

    player.pause().unwrap();
    wait_for(&player, "pause", |p| p.state().status == Status::Paused);
    player.set_volume(0.5).unwrap();
    player.set_rate(1.5).unwrap();
    player.set_subtitle_style(1.25, 0.123).unwrap();
    wait_for(&player, "values", |p| {
        let state = p.state();
        state.volume == 0.5 && state.rate == 1.5 && state.muted
    });
    player.seek(59.0).unwrap();
    player.play().unwrap();
    wait_for(&player, "end", |p| p.state().status == Status::Ended);

    player
        .load(LoadRequest {
            url: "missing.mkv".into(),
            ..Default::default()
        })
        .unwrap();
    wait_for(&player, "error", |p| p.state().status == Status::Error);
}

/// Answers every request with a file from `dir`, like Jellyfin with a type for playlists.
fn serve(dir: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lines = BufReader::new(&stream).lines().map_while(Result::ok);
            let request = lines.next().unwrap();
            lines.find(String::is_empty);
            let name = request.split([' ', '/']).nth(2).unwrap();
            let body = fs::read(dir.join(name)).unwrap();
            let kind = match name.rsplit('.').next() {
                Some("m3u8") => "application/vnd.apple.mpegurl",
                Some("ts") => "video/mp2t",
                _ => "video/mp4",
            };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            // mpv hangs up when it has seen enough.
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });
    format!("http://{address}")
}

const SEGMENTS: &str = if cfg!(windows) { "fmp4" } else { "mpegts" };

/// Jellyfin delivers converted films as a playlist of playlists.
fn converted(name: &str) -> PathBuf {
    let dir = scratch().join(name);
    fs::create_dir_all(&dir).unwrap();
    let converted = Command::new("ffmpeg")
        .current_dir(&dir)
        .args(["-v", "error", "-y", "-i"])
        .arg(clip())
        // With this sound and no B-frames the sound starts a little before the picture,
        // which makes the jump to the very beginning a special case.
        .args(["-map", "0:v", "-map", "0:a:0"])
        .args(["-c:a", "aac", "-ac", "2", "-ar", "48000"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-b:v", "1M"])
        .args(["-force_key_frames", "expr:gte(t,n_forced*3)"])
        .args(["-sc_threshold", "0", "-hls_time", "3"])
        // What `maggi-jellyfin` asks the server for.
        .args(["-f", "hls", "-hls_segment_type", SEGMENTS])
        .args(["-hls_playlist_type", "vod", "main.m3u8"])
        .status()
        .unwrap();
    assert!(converted.success(), "ffmpeg failed");
    // Some versions of ffmpeg write an empty one when the bitrate is unknown.
    let master = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=500000\nmain.m3u8\n";
    fs::write(dir.join("master.m3u8"), master).unwrap();
    dir
}

#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn plays_hls_and_plain_files_in_turn() {
    let (player, _events, _log) = start("hls", |_| ());
    player.set_muted(true).unwrap();
    let playlist = format!("{}/master.m3u8", serve(converted("hls")));
    for url in [&playlist, &clip().display().to_string(), &playlist] {
        player
            .load(LoadRequest {
                url: url.clone(),
                start_seconds: 20.0,
                ..Default::default()
            })
            .unwrap();
        wait_for(&player, "playback", |p| {
            let state = p.state();
            state.status == Status::Playing && state.position_seconds > 20.0
        });
        player.stop().unwrap();
        wait_for(&player, "stop", |p| p.state().status == Status::Idle);
    }
}

/// The film is short enough to be read to its end at once. A jump back to a part that
/// is no longer there must not end it.
#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn jumps_back_in_a_converted_film() {
    let (player, events, _log) = start("hls-back", |_| ());
    player.set_muted(true).unwrap();
    let url = format!("{}/master.m3u8", serve(converted("hls-back")));
    // Several times, because quick jumps meet mpv in a different state each time.
    for round in 0..10 {
        let paused = round % 3 == 1;
        player
            .load(LoadRequest {
                url: url.clone(),
                start_seconds: 30.0,
                ..Default::default()
            })
            .unwrap();
        wait_for(&player, "the whole film", |p| {
            let state = p.state();
            state.position_seconds > 30.0 && state.buffered_seconds > 58.0
        });
        let status = if paused {
            player.pause().unwrap();
            Status::Paused
        } else {
            Status::Playing
        };
        wait_for(&player, "the wanted status", |p| p.state().status == status);
        while events.try_recv().is_ok() {}
        // As fast as someone who holds the key down.
        let last = if round % 2 == 0 { 0.0 } else { 1.0 };
        for target in [20.0, 10.0, 5.0, last] {
            player.seek(target).unwrap();
            thread::sleep(Duration::from_millis(30));
        }
        thread::sleep(Duration::from_secs(2));
        wait_for(&player, "the beginning", |p| {
            let state = p.state();
            state.status == status && state.position_seconds < 15.0
        });
        let before = player.state().position_seconds;
        thread::sleep(Duration::from_secs(1));
        let moves = player.state().position_seconds > before;
        assert_eq!(moves, !paused, "round {round}: wrong after the jumps");
        let ended = |event| matches!(event, PlayerEvent::State(s) if s.status == Status::Ended);
        assert!(!events.try_iter().any(ended), "round {round}: a false end");
    }

    // The real end still counts, both played and jumped to.
    player.play().unwrap();
    player.seek(57.0).unwrap();
    wait_for(&player, "the end", |p| p.state().status == Status::Ended);
    thread::sleep(Duration::from_millis(300));
    assert_eq!(player.state().status, Status::Ended);
    player.seek(10.0).unwrap();
    wait_for(&player, "the middle", |p| {
        // Playing if the sound had not run out yet, otherwise mpv has paused.
        let status = p.state().status;
        matches!(status, Status::Paused | Status::Playing) && p.state().position_seconds < 15.0
    });
    player.play().unwrap();
    player.seek(60.0).unwrap();
    wait_for(&player, "the end again", |p| {
        p.state().status == Status::Ended
    });
}

#[cfg(windows)]
fn command_line(process: u32) -> String {
    let query =
        format!("(Get-CimInstance Win32_Process -Filter 'ProcessId={process}').CommandLine");
    let output = Command::new("powershell")
        .args(["-NoProfile", "-c", &query])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[cfg(target_os = "linux")]
fn command_line(process: u32) -> String {
    let arguments = fs::read(format!("/proc/{process}/cmdline")).unwrap();
    String::from_utf8_lossy(&arguments).replace('\0', " ")
}

#[test]
#[ignore = "needs mpv"]
fn headers_never_reach_the_command_line_or_a_log() {
    let (player, _events, _log) = start("headers", |_| {});
    let request = LoadRequest {
        url: "http://127.0.0.1:9/x".into(),
        headers: [("Authorization".to_owned(), "secret-value".to_owned())].into(),
        ..Default::default()
    };
    assert!(matches!(
        player.load(request.clone()),
        Err(maggi_mpv::Error::HeadersWithLogFile)
    ));

    let (player, events, _log) = start("headers-off", |c| c.log_file = None);
    player.load(request).unwrap();
    wait_for(&player, "error", |p| p.state().status == Status::Error);
    let line = command_line(player.mpv().process_id());
    assert!(
        line.contains("maggi-stream") && !line.contains("secret-value"),
        "{line}"
    );
    assert!(
        events
            .try_iter()
            .all(|e| !format!("{e:?}").contains("secret-value"))
    );
}

/// mpv pauses at the end of a film, and does so again when only the pause is taken back.
#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn the_next_film_always_starts_by_itself() {
    let (player, _events, _log) = start("next", |_| {});
    player.set_muted(true).unwrap();
    let request = |start_seconds| LoadRequest {
        url: clip().display().to_string(),
        start_seconds,
        ..Default::default()
    };
    let mut stuck = 0;
    for _ in 0..12 {
        player.load(request(59.0)).unwrap();
        wait_for(&player, "the end", |p| p.state().status == Status::Ended);
        thread::sleep(Duration::from_millis(200));
        player.load(request(10.0)).unwrap();
        wait_for(&player, "the next film", |p| {
            matches!(p.state().status, Status::Playing | Status::Paused)
        });
        thread::sleep(Duration::from_millis(400));
        stuck += u32::from(player.state().status == Status::Paused);
        // Otherwise the next round could not reach its end.
        player.play().unwrap();
    }
    assert_eq!(stuck, 0, "of 12 films");
}
