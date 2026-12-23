//! What to say about a new version and which buttons fit, for the line above the
//! pages and for the settings.

use maggi_updates::{Problem, Version};

use crate::app::{Action, App, Step};
use crate::text::Text;

type Button = (&'static str, Action);

pub struct UpdateView {
    pub message: String,
    pub button: Option<Button>,
    /// The way out when the update has failed.
    pub other: Option<Button>,
    /// Whether it can be put off now.
    pub can_wait: bool,
}

pub fn view(app: &App, text: &'static Text, version: Version) -> UpdateView {
    let version = version.to_string();
    let page = (text.update_download, Action::OpenDownload);
    let (message, button, other) = match app.update.step {
        Step::Idle if app.can_install_updates() => (
            (text.update_installable)(&version),
            Some((text.update_now, Action::StartUpdate)),
            None,
        ),
        Step::Idle => ((text.update_available)(&version), Some(page), None),
        Step::Downloading(percent) => (
            (text.update_downloading)(&percent.to_string()),
            Some((text.cancel, Action::CancelUpdate)),
            None,
        ),
        Step::Ready => (
            text.update_ready.into(),
            Some((text.update_install, Action::InstallUpdate)),
            None,
        ),
        Step::Installing => (text.update_installing.into(), None, None),
        Step::Failed(problem) => (
            problem_text(text, problem).into(),
            Some((text.retry, Action::StartUpdate)),
            Some(page),
        ),
    };
    UpdateView {
        message,
        button,
        other,
        can_wait: !matches!(app.update.step, Step::Downloading(_) | Step::Installing),
    }
}

fn problem_text(text: &Text, problem: Problem) -> &'static str {
    match problem {
        Problem::Download => text.update_failed,
        Problem::Damaged => text.update_damaged,
        Problem::Disk => text.update_not_stored,
        Problem::Setup => text.update_not_started,
    }
}
