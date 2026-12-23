//! The line above the page, and the search for new versions that uses it.

use std::sync::Arc;

use maggi_updates::Version;

use super::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Message(&'static str),
    /// Closing it means "later".
    Update(Version),
}

/// What the last check by hand has found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UpdateCheck {
    #[default]
    None,
    Running,
    UpToDate,
    Found(Version),
    Failed,
}

impl App {
    pub fn installed_version(&self) -> Version {
        self.updates.installed()
    }

    /// Asks at most once a day and says nothing unless there is a new version.
    pub fn refresh_updates(&self) {
        if !self.settings().check_updates {
            return;
        }
        let updates = Arc::clone(&self.updates);
        self.remote.run(
            move || updates.refresh(),
            |app, version| {
                if let Some(version) = version {
                    app.notice = Some(Notice::Update(version));
                    app.redraw();
                }
            },
        );
    }

    pub fn check_updates(&mut self) {
        self.update_check = UpdateCheck::Running;
        let updates = Arc::clone(&self.updates);
        self.remote.run(
            move || updates.check(),
            |app, found| {
                app.update_check = match found {
                    Ok(Some(version)) => UpdateCheck::Found(version),
                    Ok(None) => UpdateCheck::UpToDate,
                    Err(_) => UpdateCheck::Failed,
                };
                app.redraw();
            },
        );
    }
}
