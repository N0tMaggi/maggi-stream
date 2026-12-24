//! How the app and the mpv of the system get along. Needs mpv and an X server:
//! `cargo test -p maggi-mpv --test linux -- --ignored`

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, abort};
use std::thread;
use std::time::Duration;

use maggi_mpv::{MpvConfig, Player, find_mpv};

/// Set in the second process that some tests start.
const INNER: &str = "MAGGI_TEST_INNER";

fn start() -> Player {
    let config = MpvConfig::new(find_mpv().unwrap(), env!("CARGO_TARGET_TMPDIR"));
    Player::start(&config, false, |_| ()).unwrap()
}

/// Runs one test of this file again as a process of its own.
fn run_again(test: &str, config_folder: &Path) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--nocapture", "--exact", test])
        .env(INNER, "1")
        .env("XDG_CONFIG_HOME", config_folder)
        .output()
        .unwrap()
}

#[test]
#[ignore = "needs mpv"]
fn mpv_ends_with_a_crashed_app() {
    if std::env::var_os(INNER).is_some() {
        // The thread that starts mpv ends long before the app does.
        let player = thread::spawn(start).join().unwrap();
        thread::sleep(Duration::from_millis(500));
        player.mpv().get("mpv-version").unwrap();
        eprintln!("pid={}", player.mpv().process_id());
        abort();
    }
    let output = run_again("mpv_ends_with_a_crashed_app", Path::new("/nonexistent"));
    let text = String::from_utf8_lossy(&output.stderr);
    let (_, rest) = text.split_once("pid=").unwrap_or_else(|| panic!("{text}"));
    let process = rest.lines().next().unwrap();
    for _ in 0..40 {
        let state = fs::read_to_string(Path::new("/proc").join(process).join("stat"));
        // A zombie has ended, only nobody has asked for its result.
        if state.is_err() || state.is_ok_and(|state| state.contains(") Z")) {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("mpv {process} is still running");
}

#[test]
#[ignore = "needs mpv"]
fn the_users_own_setup_is_not_loaded() {
    if std::env::var_os(INNER).is_some() {
        let player = start();
        let get = |name: &str| player.mpv().get(name).unwrap();
        eprintln!("volume={} config={}", get("volume"), get("options/config"));
        thread::sleep(Duration::from_secs(1));
        return;
    }
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("own-setup");
    let scripts = folder.join("mpv/scripts");
    let marker = folder.join("script-ran");
    fs::create_dir_all(&scripts).unwrap();
    let _ = fs::remove_file(&marker);
    fs::write(folder.join("mpv/mpv.conf"), "volume=33\n").unwrap();
    let script = format!(
        "io.open({:?}, 'w'):close()\nmp.command('quit')\n",
        marker.display().to_string()
    );
    fs::write(scripts.join("own.lua"), script).unwrap();

    let output = run_again("the_users_own_setup_is_not_loaded", &folder);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("volume=100"), "{text}");
    assert!(text.contains("config=false"), "{text}");
    assert!(!marker.exists());

    // The same setup does have an effect when mpv is started by hand.
    let plain = Command::new(find_mpv().unwrap())
        .args(["--idle=yes", "--vo=null", "--ao=null"])
        .env("XDG_CONFIG_HOME", &folder)
        .status()
        .unwrap();
    assert!(plain.success() && marker.exists());
}
