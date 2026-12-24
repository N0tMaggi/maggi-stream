//! Keeps the screen on during a film. mpv asks the X server for that, which has no
//! effect on Wayland desktops and on most current X11 desktops.

use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::thread;

use zbus::blocking::Connection;
use zbus::zvariant::Value;

const REASON: &str = "Playing a film";
/// The flag of the desktop portal for "no idle".
const IDLE: u32 = 8;

pub struct KeepAwake {
    wanted: Option<Sender<bool>>,
}

impl KeepAwake {
    /// A desktop may take long to answer, so a thread of its own talks to it.
    pub fn new() -> Self {
        let (wanted, requests) = mpsc::channel();
        let started = thread::Builder::new()
            .name("keep-awake".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                // The desktop forgets the request together with the connection.
                let mut held: Option<Connection> = None;
                for active in requests {
                    held = if active {
                        held.or_else(|| inhibit().ok())
                    } else {
                        None
                    };
                }
            });
        Self {
            wanted: started.is_ok().then_some(wanted),
        }
    }

    pub fn set(&self, active: bool) {
        if let Some(wanted) = &self.wanted {
            let _ = wanted.send(active);
        }
    }
}

fn inhibit() -> zbus::Result<Connection> {
    let connection = Connection::session()?;
    let screen_saver = "org.freedesktop.ScreenSaver";
    let asked = connection.call_method(
        Some(screen_saver),
        "/org/freedesktop/ScreenSaver",
        Some(screen_saver),
        "Inhibit",
        &("maggi-stream", REASON),
    );
    if asked.is_err() {
        let options = HashMap::from([("reason", Value::from(REASON))]);
        connection.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Inhibit"),
            "Inhibit",
            &("", IDLE, options),
        )?;
    }
    Ok(connection)
}
