//! On Linux programs come from a package manager or an archive, so the app only
//! opens the release page.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use dbus::arg::PropMap;
use dbus::blocking::Connection;

use crate::{Edition, Error, Result, Version};

pub struct Installer;

impl Installer {
    pub fn new(_folder: PathBuf, _edition: Edition, _user_agent: &str) -> Self {
        Self
    }

    pub fn can_install(&self) -> bool {
        false
    }

    pub fn download(&self, _version: Version, _on_percent: impl FnMut(u8)) -> Result<()> {
        Err(Error::Portable)
    }

    pub fn cancel(&self) {}

    pub fn install(&self) -> Result<()> {
        Err(Error::Portable)
    }

    pub fn remove_leftovers(&self) {}
}

/// Opens a web address in the default browser. Not public: `xdg-open` also starts programs.
pub fn open(address: &str) -> Result<()> {
    let started = Command::new("xdg-open")
        .arg(address)
        // The desktop edition sets it for itself, the browser should use what it likes.
        .env_remove("GDK_BACKEND")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match started {
        Ok(mut child) => {
            // Some browsers keep it running until they are closed.
            thread::spawn(move || child.wait());
            Ok(())
        }
        Err(_) => ask_portal(address).ok_or(Error::NoBrowser),
    }
}

fn ask_portal(address: &str) -> Option<()> {
    let connection = Connection::new_session().ok()?;
    let portal = connection.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        Duration::from_secs(2),
    );
    let arguments = ("", address, PropMap::new());
    let (_request,): (dbus::Path<'static>,) = portal
        .method_call("org.freedesktop.portal.OpenURI", "OpenURI", arguments)
        .ok()?;
    Some(())
}
