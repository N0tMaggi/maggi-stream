use std::borrow::Cow;

use crate::app::{Action, Slider};
use crate::gfx::{Canvas, Rect};
use crate::images::Images;
use crate::text::Text;

use super::scroll::{ScrollId, Scrolls};
use super::window::Field;

/// What the pointer does at a place.
#[derive(Debug, Clone)]
pub enum Target {
    Click(Action),
    Drag(Drag),
    /// Moves the window, double click maximises it.
    Caption,
    /// Reacts to nothing, but what lies below stays out of reach.
    Nothing,
}

#[derive(Debug, Clone, Copy)]
pub struct Drag {
    pub slider: Slider,
    pub track: Rect,
    pub vertical: bool,
}

impl Drag {
    /// Position on the track from 0 to 1.
    pub fn fraction(&self, (x, y): (f32, f32)) -> f32 {
        let (at, length) = if self.vertical {
            (y - self.track.y, self.track.h)
        } else {
            (x - self.track.x, self.track.w)
        };
        (at / length.max(1.0)).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub rect: Rect,
    pub target: Target,
    pub tip: Option<Cow<'static, str>>,
}

/// What a paint leaves behind.
#[derive(Default)]
pub struct Output {
    /// In drawing order, so the last match is on top.
    pub hits: Vec<Hit>,
    pub scrolls: Vec<(ScrollId, Rect)>,
    pub fields: Vec<(Field, Rect, &'static str)>,
    /// A scroll position was out of range, the picture is already outdated.
    pub repaint: bool,
}

impl Output {
    pub fn hit(&self, point: (f32, f32)) -> Option<usize> {
        self.hits.iter().rposition(|hit| hit.rect.contains(point))
    }

    pub fn scroll(&self, point: (f32, f32), horizontal: bool) -> Option<ScrollId> {
        self.scrolls
            .iter()
            .rev()
            .find(|(id, rect)| rect.contains(point) && id.is_horizontal() == horizontal)
            .map(|(id, _)| *id)
    }
}

/// One paint of one pane.
pub struct Frame<'a> {
    pub canvas: Canvas<'a>,
    pub text: &'static Text,
    pub images: &'a mut Images,
    pub scrolls: &'a mut Scrolls,
    pub scale: f32,
    pub pointer: Option<(f32, f32)>,
    /// Number of the hit that has the keyboard focus.
    pub focus: Option<usize>,
    pub output: Output,
    clips: Vec<Rect>,
}

impl<'a> Frame<'a> {
    pub fn new(
        canvas: Canvas<'a>,
        text: &'static Text,
        images: &'a mut Images,
        scrolls: &'a mut Scrolls,
        scale: f32,
    ) -> Self {
        Self {
            canvas,
            text,
            images,
            scrolls,
            scale,
            pointer: None,
            focus: None,
            output: Output::default(),
            clips: Vec::new(),
        }
    }

    pub fn finish(self) -> Output {
        // Fails only without memory. The next paint tries again.
        let _ = self.canvas.finish();
        self.output
    }

    /// The part of `rect` that is not cut off.
    pub fn visible(&self, rect: Rect) -> Rect {
        self.clips.last().map_or(rect, |clip| rect.intersect(clip))
    }

    pub fn hovered(&self, rect: Rect) -> bool {
        self.pointer
            .is_some_and(|point| self.visible(rect).contains(point))
    }

    /// Makes `rect` react to the pointer. Returns true while it is on it.
    pub fn hot(&mut self, rect: Rect, target: Target, tip: Option<&'static str>) -> bool {
        let visible = self.visible(rect);
        if visible.is_empty() {
            return false;
        }
        self.output.hits.push(Hit {
            rect: visible,
            target,
            tip: tip.map(Cow::Borrowed),
        });
        self.hovered(rect)
    }

    /// Explains what is shown in `rect` to the pointer.
    pub fn explain(&mut self, rect: Rect, tip: String) {
        let visible = self.visible(rect);
        if !visible.is_empty() {
            self.output.hits.push(Hit {
                rect: visible,
                target: Target::Nothing,
                tip: Some(Cow::Owned(tip)),
            });
        }
    }

    pub fn click(&mut self, rect: Rect, action: Action) -> bool {
        self.hot(rect, Target::Click(action), None)
    }

    /// Whether the hit added last has the keyboard focus.
    pub fn focused(&self) -> bool {
        self.focus
            .is_some_and(|focus| focus + 1 == self.output.hits.len())
    }

    pub fn clipped<T>(&mut self, rect: Rect, draw: impl FnOnce(&mut Self) -> T) -> T {
        self.canvas.push_clip(rect);
        self.clips.push(self.visible(rect));
        let result = draw(self);
        self.clips.pop();
        self.canvas.pop_clip();
        result
    }

    /// Draws content that can be larger than `view`. `draw` gets the place of
    /// the whole content and returns its length.
    pub fn scrolled(
        &mut self,
        id: ScrollId,
        view: Rect,
        draw: impl FnOnce(&mut Self, Rect) -> f32,
    ) {
        let now = self.scrolls.get(id).now;
        let content = if id.is_horizontal() {
            view.offset(-now, 0.0)
        } else {
            view.offset(0.0, -now)
        };
        let visible = self.visible(view);
        self.output.scrolls.push((id, visible));
        let length = self.clipped(view, |frame| draw(frame, content));
        let seen = if id.is_horizontal() { view.w } else { view.h };
        self.output.repaint |= self.scrolls.set_max(id, (length - seen).ceil());
        if !id.is_horizontal() {
            self.scroll_bar(id, view, length);
        }
    }

    fn scroll_bar(&mut self, id: ScrollId, view: Rect, length: f32) {
        if length <= view.h + 1.0 {
            return;
        }
        let scroll = self.scrolls.get(id);
        let thumb = (view.h * view.h / length).max(32.0);
        let track = Rect::new(view.right() - 12.0, view.y, 12.0, view.h);
        let room = view.h - thumb;
        let y = view.y + room * (scroll.now / scroll.max.max(1.0));
        let drag = Drag {
            slider: Slider::Scroll(id),
            track: Rect::new(track.x, view.y + thumb / 2.0, track.w, room),
            vertical: true,
        };
        let hovered = self.hot(track, Target::Drag(drag), None);
        let (inset, color) = if hovered {
            (3.0, super::theme::MUTED)
        } else {
            (4.0, super::theme::BORDER)
        };
        let bar = Rect::new(track.x, y, track.w, thumb).inset(inset, 2.0);
        self.canvas.fill_round(bar, bar.w / 2.0, color);
    }
}
