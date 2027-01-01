//! Turns events of the window into actions.

use super::{Action, App, PaneId, PlayerAction, Slider, Spot};
use crate::gfx::Rect;
use crate::menu::Menu;
use crate::ui::{
    Cursor, Drag, Field, FieldEvent, Hit, Input, Key, KeyCode, ScrollId, Target, Timer, Zone,
    set_cursor,
};

const WHEEL_STEP: f32 = 110.0;
const TIP_DELAY: u32 = 550;

impl App {
    pub fn handle(&mut self, input: Input) {
        match input {
            Input::Jobs => {
                while let Ok(job) = self.jobs.try_recv() {
                    job(self);
                }
            }
            Input::Resized => {
                if let Some((width, height)) = self.window.size() {
                    self.size = (width as f32 / self.scale, height as f32 / self.scale);
                    self.menus.clear();
                    self.arrange_video(false);
                    self.redraw();
                }
            }
            Input::Moved => self.arrange_video(false),
            Input::DisplayChanged => {
                self.set_scale(self.window.scale());
                self.arrange_video(true);
            }
            Input::Activated(active) => {
                self.active = active;
                if active {
                    self.arrange_video(true);
                } else {
                    self.menus.clear();
                    self.hide_tip();
                }
                self.redraw();
            }
            Input::PointerMoved(point) => self.pointer_moved(point),
            Input::PointerLeft => {
                if self.drag.is_none() {
                    self.pointer = None;
                    self.update_hover();
                }
            }
            Input::PointerDown(point) => self.pointer_down(point),
            Input::PointerUp(point) => self.pointer_up(point),
            Input::DoubleClick(point) => {
                if self.film_here().is_some()
                    && self.spot_at(point).is_none()
                    && self.menus.is_empty()
                {
                    // The first click has paused or resumed already.
                    self.perform(Action::Player(PlayerAction::TogglePlay));
                    self.perform(Action::Player(PlayerAction::Fullscreen));
                } else {
                    self.pointer_down(point);
                }
            }
            Input::RightClick(point) => {
                if self.film_here().is_some() {
                    let at = Rect::new(point.0, point.1, 0.0, 0.0);
                    self.perform(Action::OpenMenu(Menu::Picture, at));
                }
            }
            Input::Wheel {
                at,
                notches,
                horizontal,
            } => self.wheel(at, notches, horizontal),
            Input::Back => self.perform(Action::Back),
            Input::Key(key) => self.key(key),
            Input::Character(character) => self.character(character),
            Input::Field(field, event) => self.field(field, event),
            Input::Timer(timer) => self.timer(timer),
            Input::Close => self.perform(Action::Close),
        }
    }

    fn set_scale(&mut self, scale: f32) {
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        self.fields.set_scale(scale);
        if let Some((width, height)) = self.window.size() {
            self.size = (width as f32 / scale, height as f32 / scale);
        }
        self.redraw();
    }

    // --- Pointer ---

    fn spot_at(&self, point: (f32, f32)) -> Option<Spot> {
        for pane in self.panes.iter().rev() {
            if pane.id != PaneId::Tip
                && let Some(hit) = pane.output.hit(point)
            {
                return Some((pane.id, hit));
            }
        }
        if self.film_here().is_some() {
            return None;
        }
        Some((PaneId::Page, self.page.hit(point)?))
    }

    fn hit(&self, (pane, index): Spot) -> Option<&Hit> {
        self.output(pane)?.hits.get(index)
    }

    pub fn zone(&self, point: (f32, f32)) -> Zone {
        let target = self.spot_at(point).and_then(|spot| self.hit(spot));
        match target.map(|hit| &hit.target) {
            Some(Target::Caption) if !self.window.is_fullscreen() => Zone::Caption,
            Some(Target::Click(Action::Maximize)) => Zone::MaximizeButton,
            _ => Zone::Content,
        }
    }

    pub fn cursor(&self) -> Cursor {
        if self.film_here().is_some_and(|p| !p.controls_shown) && self.menus.is_empty() {
            return Cursor::Hidden;
        }
        let drag = self.drag.or_else(|| {
            match self
                .hover
                .and_then(|spot| self.hit(spot))
                .map(|hit| &hit.target)
            {
                Some(Target::Drag(drag)) => Some(*drag),
                _ => None,
            }
        });
        if drag.is_some_and(|drag| drag.slider == Slider::Split) {
            return Cursor::Resize;
        }
        match self
            .hover
            .and_then(|spot| self.hit(spot))
            .map(|hit| &hit.target)
        {
            Some(Target::Click(_)) => Cursor::Hand,
            _ => Cursor::Arrow,
        }
    }

    fn pointer_moved(&mut self, point: (f32, f32)) {
        // The system repeats the last position whenever a window below it changes.
        if self.pointer == Some(point) {
            return;
        }
        self.pointer = Some(point);
        self.wake_controls();
        if let Some(drag) = self.drag {
            self.slide(drag.slider, drag.fraction(point), false);
            return;
        }
        self.update_hover();
        self.hover_menu(point);
        if self.hover.is_some_and(|(pane, _)| pane == PaneId::Bar) {
            // The time above the seek bar follows the pointer.
            self.redraw_pane(PaneId::Bar);
        }
    }

    fn update_hover(&mut self) {
        let hover = self.pointer.and_then(|point| self.spot_at(point));
        if hover == self.hover {
            return;
        }
        for spot in [self.hover, hover].into_iter().flatten() {
            match self.hit(spot).map(|hit| hit.rect) {
                Some(rect) if spot.0 == PaneId::Page => self.redraw_page(Some(rect)),
                _ => self.redraw_pane(spot.0),
            }
        }
        self.hover = hover;
        set_cursor(self.cursor());
        self.hide_tip();
        if hover
            .and_then(|spot| self.hit(spot))
            .is_some_and(|hit| hit.tip.is_some())
        {
            self.window.set_timer(Timer::Tip, TIP_DELAY);
        }
    }

    fn hide_tip(&mut self) {
        self.window.stop_timer(Timer::Tip);
        self.tip = None;
    }

    fn pointer_down(&mut self, point: (f32, f32)) {
        self.pointer = Some(point);
        self.hide_tip();
        self.wake_controls();
        let spot = self.spot_at(point);
        if !self.menus.is_empty() && !matches!(spot, Some((PaneId::Menu(_), _))) {
            self.menus.clear();
            self.pressed = None;
            return;
        }
        if self.focus.take().is_some() {
            self.redraw();
        }
        self.window.focus();
        self.window.capture(true);
        // `None` stands for the picture itself.
        self.pressed = spot;
        if let Some(Target::Drag(drag)) = spot.and_then(|s| self.hit(s)).map(|h| &h.target) {
            let drag = *drag;
            self.drag = Some(drag);
            self.slide(drag.slider, drag.fraction(point), false);
        } else if spot.is_none() && self.film_here().is_some() {
            self.video_pressed = true;
        }
    }

    fn pointer_up(&mut self, point: (f32, f32)) {
        self.window.capture(false);
        let video_pressed = std::mem::take(&mut self.video_pressed);
        if let Some(Drag { slider, .. }) = self.drag {
            let fraction = self.drag.take().map_or(0.0, |drag| drag.fraction(point));
            self.slide(slider, fraction, true);
            self.redraw();
            return;
        }
        let spot = self.spot_at(point);
        let pressed = self.pressed.take();
        if video_pressed && spot.is_none() {
            self.perform(Action::Player(PlayerAction::TogglePlay));
        } else if spot.is_some() && spot == pressed {
            self.activate(spot);
        }
    }

    fn activate(&mut self, spot: Option<Spot>) {
        if let Some(Target::Click(action)) = spot.and_then(|s| self.hit(s)).map(|h| &h.target) {
            let action = action.clone();
            self.perform(action);
        }
    }

    fn wheel(&mut self, at: (f32, f32), notches: f32, horizontal: bool) {
        let find = |horizontal| {
            for pane in self
                .panes
                .iter()
                .rev()
                .filter(|pane| pane.id != PaneId::Tip)
            {
                if let Some(id) = pane.output.scroll(at, horizontal) {
                    return Some(id);
                }
                if pane.output.hit(at).is_some() {
                    return None;
                }
            }
            self.page.scroll(at, horizontal)
        };
        if let Some(id) = find(horizontal) {
            self.menus.truncate(match id {
                ScrollId::Menu(level) => level + 1,
                _ => 0,
            });
            self.scrolls.by(id, notches * WHEEL_STEP);
        } else if self.film_here().is_some() && self.spot_at(at).is_none() {
            let step = f64::from(-notches) * 0.05;
            self.perform(Action::Player(PlayerAction::Louder(step)));
        }
    }

    // --- Keyboard ---

    fn key(&mut self, key: Key) {
        let is = |code| key.code == code;
        if key.alt {
            if is(KeyCode::Left) {
                self.perform(Action::Back);
            } else if is(KeyCode::F4) {
                self.perform(Action::Close);
            }
            return;
        }
        if !self.menus.is_empty() {
            return self.menu_key(key);
        }
        if is(KeyCode::Tab) {
            return self.move_focus(key.shift);
        }
        if self.focus.is_some() {
            if is(KeyCode::Return) || is(KeyCode::Space) {
                return self.activate(self.focus);
            }
            if is(KeyCode::Escape) {
                self.focus = None;
                return self.redraw();
            }
            if (is(KeyCode::Left) || is(KeyCode::Right)) && self.nudge(is(KeyCode::Right)) {
                return;
            }
        }
        if self.film_here().is_some() {
            return self.player_key(key.code);
        }
        let page = self.size.1 * 0.8;
        if is(KeyCode::Up) {
            self.scrolls.by(ScrollId::Page, -WHEEL_STEP);
        } else if is(KeyCode::Down) {
            self.scrolls.by(ScrollId::Page, WHEEL_STEP);
        } else if is(KeyCode::PageUp) {
            self.scrolls.by(ScrollId::Page, -page);
        } else if is(KeyCode::PageDown) || is(KeyCode::Space) {
            self.scrolls.by(ScrollId::Page, page);
        } else if is(KeyCode::Home) {
            self.scrolls.by(ScrollId::Page, f32::MIN);
        } else if is(KeyCode::End) {
            self.scrolls.by(ScrollId::Page, f32::MAX);
        } else if is(KeyCode::F5) {
            self.perform(Action::Reload);
        } else if is(KeyCode::Back) || is(KeyCode::Escape) {
            self.perform(Action::Back);
        } else if key.control && is(KeyCode::F) {
            self.fields.focus(Field::Search);
        }
    }

    fn character(&mut self, character: char) {
        if self.menus.is_empty() && self.film_here().is_some() {
            self.player_character(character);
        }
    }

    /// Goes through the places that react to a click, in drawing order.
    fn move_focus(&mut self, backwards: bool) {
        self.wake_controls();
        let pane = match self.focus {
            Some((pane, _)) if self.output(pane).is_some() => pane,
            _ if self.film_here().is_none() => PaneId::Page,
            _ => [PaneId::Center, PaneId::Panel, PaneId::Bar]
                .into_iter()
                .find(|id| self.output(*id).is_some())
                .unwrap_or(PaneId::Bar),
        };
        let Some(output) = self.output(pane) else {
            return;
        };
        let reachable: Vec<usize> = (0..output.hits.len())
            .filter(|index| match &output.hits[*index].target {
                Target::Click(_) => true,
                Target::Drag(drag) => !matches!(drag.slider, Slider::Scroll(_) | Slider::Seek),
                _ => false,
            })
            .collect();
        let current = self
            .focus
            .and_then(|(_, hit)| reachable.iter().position(|index| *index == hit));
        let count = reachable.len();
        if count == 0 {
            return;
        }
        let next = match (current, backwards) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(at), false) => (at + 1) % count,
            (Some(at), true) => (at + count - 1) % count,
        };
        let target = output
            .hits
            .get(reachable[next])
            .map(|hit| hit.target.clone());
        self.focus = Some((pane, reachable[next]));
        self.window.focus();
        if let Some(Target::Click(Action::FocusField(field))) = target {
            self.fields.focus(field);
        }
        self.redraw();
    }

    /// Moves a focused slider by one step. Returns false if there is none.
    fn nudge(&mut self, up: bool) -> bool {
        let target = self
            .focus
            .and_then(|spot| self.hit(spot))
            .map(|h| &h.target);
        let Some(Target::Drag(drag)) = target else {
            return false;
        };
        let slider = drag.slider;
        self.nudge_slider(slider, if up { 1.0 } else { -1.0 });
        true
    }

    fn field(&mut self, field: Field, event: FieldEvent) {
        match (field, event) {
            (Field::Search, FieldEvent::Changed) => self.search_changed(),
            (Field::Search, FieldEvent::Submitted) => self.search(),
            (Field::Address, FieldEvent::Submitted) => self.perform(Action::Connect),
            (Field::Username, FieldEvent::Submitted) => self.fields.focus(Field::Password),
            (Field::Password, FieldEvent::Submitted) => self.perform(Action::SignIn),
            (_, FieldEvent::Left { backwards }) => {
                // The hit of a field is the one with its action.
                self.focus = self
                    .page
                    .hits
                    .iter()
                    .position(|hit| {
                        matches!(&hit.target, Target::Click(Action::FocusField(f)) if *f == field)
                    })
                    .map(|index| (PaneId::Page, index));
                self.move_focus(backwards);
            }
            (_, FieldEvent::Cancelled) => self.window.focus(),
            (_, FieldEvent::Changed) => {}
        }
    }

    fn timer(&mut self, timer: Timer) {
        match timer {
            Timer::Animation => {
                for id in self.scrolls.step() {
                    self.redraw_pane(match id {
                        ScrollId::Menu(level) => PaneId::Menu(level),
                        ScrollId::Panel => PaneId::Panel,
                        ScrollId::Page | ScrollId::Sidebar | ScrollId::Row(_) => PaneId::Page,
                    });
                }
                if !self.scrolls.moving() {
                    self.window.stop_timer(timer);
                }
                return;
            }
            Timer::Second => return self.second(),
            Timer::Report => return self.report_progress(),
            Timer::Preload => return self.refresh_preload(),
            _ => self.window.stop_timer(timer),
        }
        match timer {
            Timer::Groups => self.look_for_groups(),
            Timer::Waiting => self.show_waiting(),
            Timer::Hint => self.hide_hint(),
            Timer::Jump => self.next_jump(),
            Timer::Rest => self.rest(),
            Timer::SaveSettings => {
                if self.store.save().is_err() {
                    self.notice = Some(self.text.settings_not_saved);
                    self.redraw();
                }
            }
            Timer::Search => self.search(),
            Timer::Tip => {
                self.tip = self
                    .hover
                    .and_then(|spot| self.hit(spot))
                    .and_then(|hit| Some((hit.tip.clone()?, hit.rect)));
            }
            Timer::Updates => self.refresh_updates(),
            Timer::Idle => self.hide_controls(),
            Timer::Quit => self.window.destroy(),
            Timer::Animation | Timer::Second | Timer::Report | Timer::Preload => {}
        }
    }
}
