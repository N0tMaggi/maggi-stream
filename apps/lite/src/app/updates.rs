//! The search for new versions and the way to install one.

use std::sync::Arc;

use maggi_updates::{Problem, Version};

use super::App;

#[derive(Debug, Default)]
pub struct Update {
    pub check: Check,
    /// The newer version that was found, by whichever check.
    pub found: Option<Version>,
    /// Whether it is shown above every page, until somebody chooses "later".
    pub announced: bool,
    pub step: Step,
    /// Tells the current download from one that was cancelled.
    run: u64,
}

/// What the last check by hand has found.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Check {
    #[default]
    None,
    Running,
    Done,
    Failed,
}

/// How far the update to the version found is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Idle,
    Downloading(u8),
    /// Waits because a film has been opened meanwhile.
    Ready,
    Installing,
    Failed(Problem),
}

impl App {
    pub fn installed_version(&self) -> Version {
        self.updates.installed()
    }

    pub fn can_install_updates(&self) -> bool {
        self.updates.can_install()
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
                if version.is_some() {
                    app.update.found = version;
                    app.update.announced = true;
                    app.redraw();
                }
            },
        );
    }

    pub fn check_updates(&mut self) {
        self.update.check = Check::Running;
        let updates = Arc::clone(&self.updates);
        self.remote.run(
            move || updates.check(),
            |app, found| {
                app.update.check = if found.is_ok() {
                    Check::Done
                } else {
                    Check::Failed
                };
                if let Ok(found) = found {
                    app.update.found = found;
                }
                app.redraw();
            },
        );
    }

    pub fn dismiss_update(&mut self) {
        self.cancel_update();
        self.update.announced = false;
        self.updates.dismiss();
    }

    pub fn open_download_page(&mut self) {
        if self.updates.open_page().is_err() {
            self.notice = Some(self.text.update_not_opened);
        }
    }

    /// Downloads the version found and installs it, unless a film is open by then.
    pub fn start_update(&mut self) {
        self.update.announced = true;
        self.update.step = Step::Downloading(0);
        self.update.run += 1;
        let run = self.update.run;
        let updates = Arc::clone(&self.updates);
        let remote = self.remote.clone();
        self.remote.run(
            move || {
                updates.download(|percent| {
                    remote.post(move |app| {
                        if app.update.run == run {
                            app.show_update(Step::Downloading(percent));
                        }
                    });
                })
            },
            move |app, result| {
                if app.update.run != run {
                    return;
                }
                match result {
                    Ok(()) => app.install_update(),
                    Err(error) => app.show_update(failed(&error)),
                }
            },
        );
    }

    pub fn cancel_update(&mut self) {
        self.update.run += 1;
        self.update.step = Step::Idle;
        self.updates.cancel();
    }

    /// Starts the downloaded setup and ends the app. The setup starts the new version.
    pub fn install_update(&mut self) {
        if self.player.is_some() {
            return self.show_update(Step::Ready);
        }
        self.show_update(Step::Installing);
        let updates = Arc::clone(&self.updates);
        self.remote.run(
            move || updates.install(),
            |app, result| match result {
                Ok(()) => app.quit(),
                Err(error) => app.show_update(failed(&error)),
            },
        );
    }

    fn show_update(&mut self, step: Step) {
        self.update.step = step;
        // Nothing of it can be seen while a film plays.
        if self.film_here().is_none() {
            self.redraw();
        }
    }
}

fn failed(error: &maggi_updates::Error) -> Step {
    error.problem().map_or(Step::Idle, Step::Failed)
}
