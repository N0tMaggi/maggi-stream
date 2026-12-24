//! Plays a generated clip with every built-in preset. Needs mpv.exe (see
//! `tools/fetch-mpv.ps1`), ffmpeg and a GPU, therefore ignored by default:
//! `cargo test -p maggi-mpv --test playback -- --ignored --nocapture`
//!
//! `MAGGI_SHOTS` names a folder for screenshots of the result, `MAGGI_CLIP`
//! another 640x360 clip for the preset test.

#![allow(clippy::unwrap_used)]

use std::fs;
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

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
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
    let executable = workspace().join("apps/desktop/src-tauri/binaries/mpv.exe");
    let log = scratch().join(format!("{name}.log"));
    let nvidia = display::nvidia_adapter();
    let mut config = MpvConfig::new(executable, scratch().join("cache"));
    config.adapter = nvidia.as_ref().map(|a| a.name.clone());
    config.log_file = Some(log.clone());
    extra(&mut config);
    let (sender, events) = mpsc::channel();
    let player = Player::start(&config, nvidia.is_some_and(|a| a.rtx), move |event| {
        let _ = sender.send(event);
    })
    .unwrap();
    player.mpv().set("focus-on", "never").unwrap();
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
            let found = margins(&player);
            let close = found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(close, "{size:?} {settings}: {found:?}, not {expected:?}");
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

/// Jellyfin delivers converted films as a playlist of playlists.
#[test]
#[ignore = "needs mpv, ffmpeg and a GPU"]
fn plays_hls_and_plain_files_in_turn() {
    let dir = scratch().join("hls");
    fs::create_dir_all(&dir).unwrap();
    let converted = Command::new("ffmpeg")
        .current_dir(&dir)
        .args(["-v", "error", "-y", "-i"])
        .arg(clip())
        .args(["-map", "0:v", "-map", "0:a:0", "-c", "copy"])
        .args(["-f", "hls", "-hls_segment_type", "fmp4"])
        .args([
            "-hls_playlist_type",
            "vod",
            "-master_pl_name",
            "master.m3u8",
        ])
        .arg("main.m3u8")
        .status()
        .unwrap();
    assert!(converted.success(), "ffmpeg failed");

    let (player, _events, _log) = start("hls", |_| ());
    player.set_muted(true).unwrap();
    for url in [dir.join("master.m3u8"), clip(), dir.join("master.m3u8")] {
        player
            .load(LoadRequest {
                url: url.display().to_string(),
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
    let query = format!(
        "(Get-CimInstance Win32_Process -Filter 'ProcessId={}').CommandLine",
        player.mpv().process_id()
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-c", &query])
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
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
