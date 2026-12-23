//! Decides when the server hears about the position.

use maggi_mpv::{PlayerState, Status};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Report {
    Start,
    Progress,
    Stopped,
}

/// Follows one title from its first picture to its end.
#[derive(Debug, Default)]
pub struct Watch {
    pub position: f64,
    pub paused: bool,
    started: bool,
}

impl Watch {
    pub fn new(position: f64) -> Self {
        Self {
            position,
            ..Default::default()
        }
    }

    /// Takes over a new state and says what the server has to know at once.
    pub fn observe(&mut self, state: &PlayerState) -> Option<Report> {
        match state.status {
            Status::Ended if self.started => {
                self.position = state.duration_seconds;
                self.stop()
            }
            Status::Playing | Status::Paused => {
                self.position = state.position_seconds;
                let paused = state.status == Status::Paused;
                let changed = std::mem::replace(&mut self.paused, paused) != paused;
                if !std::mem::replace(&mut self.started, true) {
                    Some(Report::Start)
                } else {
                    changed.then_some(Report::Progress)
                }
            }
            // Loading and failed states can carry a position of 0.
            _ => None,
        }
    }

    pub fn progress(&self) -> Option<Report> {
        self.started.then_some(Report::Progress)
    }

    pub fn stop(&mut self) -> Option<Report> {
        std::mem::take(&mut self.started).then_some(Report::Stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(status: Status, position_seconds: f64) -> PlayerState {
        PlayerState {
            status,
            position_seconds,
            duration_seconds: 100.0,
            ..Default::default()
        }
    }

    #[test]
    fn reports_start_pause_and_stop_once() {
        let mut watch = Watch::new(20.0);
        assert_eq!(watch.observe(&state(Status::Loading, 0.0)), None);
        assert_eq!(watch.position, 20.0);
        assert_eq!(watch.progress(), None);
        assert_eq!(
            watch.observe(&state(Status::Playing, 20.1)),
            Some(Report::Start)
        );
        assert_eq!(watch.observe(&state(Status::Playing, 21.0)), None);
        assert_eq!(
            watch.observe(&state(Status::Paused, 21.0)),
            Some(Report::Progress)
        );
        assert_eq!(watch.stop(), Some(Report::Stopped));
        assert_eq!(watch.stop(), None);
        assert_eq!(watch.position, 21.0);
    }

    #[test]
    fn a_finished_title_ends_at_its_duration() {
        let mut watch = Watch::new(0.0);
        watch.observe(&state(Status::Playing, 99.0));
        assert_eq!(
            watch.observe(&state(Status::Ended, 99.9)),
            Some(Report::Stopped)
        );
        assert_eq!(watch.position, 100.0);
        assert_eq!(watch.observe(&state(Status::Ended, 99.9)), None);
    }

    #[test]
    fn a_title_that_never_started_is_not_reported() {
        assert_eq!(Watch::new(5.0).stop(), None);
    }
}
