//! Text fields. X11 has none, so these are small windows that do it themselves.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask,
    Gcontext, KeyButMask, Window as WindowId,
};
use xkeysym::Keysym;

use super::clipboard;
use super::display::display;
use super::keyboard::Pressed;
use super::window::Window;
use crate::Result;
use crate::gfx::{Buffer, Canvas, Gfx, Rect, Style};
use crate::ui::window::send;
use crate::ui::{Field, FieldEvent, Input, Place, theme};

const STYLE: Style = Style::new(14.0, theme::TEXT);
/// No text is wider than this.
const ENDLESS: f32 = 1.0e6;

/// The text of a field, its caret and what is selected.
#[derive(Default)]
struct Content {
    text: String,
    caret: usize,
    /// The other end of the selection.
    anchor: usize,
}

impl Content {
    fn selection(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    fn insert(&mut self, new: &str) {
        let place = self.selection();
        self.caret = place.start + new.len();
        self.anchor = self.caret;
        self.text.replace_range(place, new);
    }

    fn move_to(&mut self, caret: usize, select: bool) {
        self.caret = caret;
        if !select {
            self.anchor = caret;
        }
    }

    /// The next place to the left, a whole word away with `word`.
    fn left(&self, word: bool) -> usize {
        let before = &self.text[..self.caret];
        let start = if word {
            let trimmed = before.trim_end();
            trimmed.rfind(' ').map(|space| space + 1)
        } else {
            before.char_indices().next_back().map(|(at, _)| at)
        };
        start.unwrap_or(0)
    }

    fn right(&self, word: bool) -> usize {
        let after = &self.text[self.caret..];
        let length = if word {
            let blank = after.len() - after.trim_start().len();
            after[blank..].find(' ').map(|space| blank + space)
        } else {
            after.chars().next().map(char::len_utf8)
        };
        self.caret + length.unwrap_or(after.len())
    }
}

struct Edit {
    field: Field,
    window: WindowId,
    context: Gcontext,
    place: Option<Rect>,
    /// Shown while the field is empty.
    hint: &'static str,
    content: Content,
    /// How far the text is pushed to the left.
    scroll: f32,
}

thread_local! {
    static EDITS: RefCell<Vec<Edit>> = const { RefCell::new(Vec::new()) };
    static FOCUS: Cell<Option<Field>> = const { Cell::new(None) };
    static TOOLS: RefCell<Option<(Window, Rc<Gfx>)>> = const { RefCell::new(None) };
}

fn with<T>(field: Field, task: impl FnOnce(&mut Edit) -> T) -> Option<T> {
    EDITS.with_borrow_mut(|edits| edits.iter_mut().find(|edit| edit.field == field).map(task))
}

/// Handles to the fields for the app. Their state lives with the window thread,
/// where events arrive while the app is not at work.
pub struct Fields {
    parent: Window,
    scale: f32,
}

impl Fields {
    pub fn new(parent: Window, gfx: &Rc<Gfx>, scale: f32) -> Self {
        TOOLS.set(Some((parent, Rc::clone(gfx))));
        Self { parent, scale }
    }

    pub fn set_scale(&mut self, scale: f32) {
        self.scale = scale;
        EDITS.with_borrow_mut(|edits| edits.iter_mut().for_each(|edit| edit.place = None));
    }

    /// Shows exactly the given fields. The others keep their text.
    pub fn arrange(&mut self, wanted: &[(Field, Rect, &'static str)]) {
        EDITS.with_borrow_mut(|edits| {
            for (field, ..) in wanted {
                if edits.iter().all(|edit| edit.field != *field)
                    && let Ok(edit) = create(self.parent, *field)
                {
                    edits.push(edit);
                }
            }
            for edit in edits {
                let wanted = wanted.iter().find(|(field, ..)| *field == edit.field);
                let hint = wanted.map_or(edit.hint, |(_, _, hint)| *hint);
                let place = wanted.map(|(_, rect, _)| *rect);
                if place == edit.place && hint == edit.hint {
                    continue;
                }
                (edit.place, edit.hint) = (place, hint);
                self.show(edit);
            }
        });
    }

    fn show(&self, edit: &mut Edit) {
        let display = display();
        let Some(rect) = edit.place else {
            if FOCUS.get() == Some(edit.field) {
                FOCUS.set(None);
            }
            let _ = display.connection.unmap_window(edit.window);
            return;
        };
        let pixels = |value: f32| (value * self.scale).round() as i32;
        let aux = ConfigureWindowAux::new()
            .x(pixels(rect.x))
            .y(pixels(rect.y))
            .width(pixels(rect.w).max(1) as u32)
            .height(pixels(rect.h).max(1) as u32);
        let _ = display.connection.configure_window(edit.window, &aux);
        let _ = display.connection.map_window(edit.window);
        paint(edit);
    }

    pub fn text(&self, field: Field) -> String {
        with(field, |edit| edit.content.text.clone()).unwrap_or_default()
    }

    pub fn set_text(&self, field: Field, text: &str) {
        let changed = with(field, |edit| {
            edit.content.anchor = 0;
            edit.content.caret = edit.content.text.len();
            edit.content.insert(text);
            paint(edit);
        });
        if changed.is_some() {
            send(Input::Field(field, FieldEvent::Changed));
        }
    }

    /// Moves the keyboard into the field and selects its text.
    pub fn focus(&self, field: Field) {
        if EDITS.with_borrow(|edits| edits.iter().any(|edit| edit.field == field)) {
            focus(Some(field));
            with(field, |edit| {
                edit.content.anchor = 0;
                edit.content.caret = edit.content.text.len();
                paint(edit);
            });
        }
    }
}

fn create(parent: Window, field: Field) -> Result<Edit> {
    let display = display();
    let aux = CreateWindowAux::new().background_pixel(theme::BG.pixel());
    let events = EventMask::EXPOSURE | EventMask::BUTTON_PRESS | EventMask::BUTTON1_MOTION;
    let window = display.create_window(parent.window(), display.opaque, events, aux)?;
    if let Some(cursor) = super::window::text_cursor() {
        let aux = ChangeWindowAttributesAux::new().cursor(cursor);
        display.connection.change_window_attributes(window, &aux)?;
    }
    Ok(Edit {
        field,
        window,
        context: display.create_context(window)?,
        place: None,
        hint: "",
        content: Content::default(),
        scroll: 0.0,
    })
}

/// Gives the keyboard to a field, or to the page.
pub fn focus(field: Option<Field>) {
    let before = FOCUS.replace(field);
    if before != field {
        for field in [before, field].into_iter().flatten() {
            with(field, paint);
        }
    }
}

/// The field with that window.
pub fn find(window: WindowId) -> Option<Field> {
    EDITS.with_borrow(|edits| {
        let edit = edits.iter().find(|edit| edit.window == window);
        edit.map(|edit| edit.field)
    })
}

pub fn repaint(field: Field) {
    with(field, paint);
}

/// The text as it is shown and the place in it that belongs to `at`.
fn shown(edit: &Edit, at: usize) -> (String, usize) {
    const DOT: &str = "•";
    let text = &edit.content.text;
    if edit.field == Field::Password {
        let count = |text: &str| text.chars().count();
        return (DOT.repeat(count(text)), count(&text[..at]) * DOT.len());
    }
    (text.clone(), at)
}

fn paint(edit: &mut Edit) {
    let tools = TOOLS.with_borrow(Option::clone);
    if let (Some((_, gfx)), Some(rect)) = (tools, edit.place) {
        // Painted again with the next change.
        let _ = draw(edit, &gfx, rect);
    }
}

fn draw(edit: &mut Edit, gfx: &Gfx, rect: Rect) -> Result<()> {
    let display = display();
    let scale = display.scale.get();
    let pixels = |value: f32| (value * scale).round().max(1.0);
    let (width, height) = (pixels(rect.w), pixels(rect.h));
    let buffer = Buffer::new(gfx, width as u32, height as u32)?;
    let area = Rect::new(0.0, 0.0, width / scale, height / scale);
    let canvas = Canvas::begin(gfx, &buffer, area, scale)?;
    canvas.fill(area, theme::BG);

    let focused = FOCUS.get() == Some(edit.field);
    let (text, caret) = shown(edit, edit.content.caret);
    let caret = gfx.caret(&text, &STYLE, caret);
    let end = gfx.caret(&text, &STYLE, text.len());
    // The caret stays visible, and there is no gap on the right.
    let room = area.w - 2.0;
    edit.scroll = edit.scroll.clamp((caret - room).max(0.0), caret.max(0.0));
    edit.scroll = edit.scroll.min((end - room).max(0.0));

    let line = Rect {
        x: -edit.scroll,
        w: ENDLESS,
        ..area
    };
    if text.is_empty() {
        let style = Style::new(STYLE.size, theme::MUTED);
        canvas.label(edit.hint, area, style);
    }
    let selection = edit.content.selection();
    if focused && !selection.is_empty() {
        let side = |at| gfx.caret(&text, &STYLE, shown(edit, at).1) - edit.scroll;
        let (from, to) = (side(selection.start), side(selection.end));
        let marked = Rect::new(from.min(to), 0.0, (to - from).abs(), area.h);
        canvas.fill(marked, theme::BORDER);
    }
    canvas.label(&text, line, STYLE);
    if focused {
        let x = ((caret - edit.scroll) * scale).round() / scale;
        let width = scale.round() / scale;
        canvas.fill(Rect::new(x, 2.0, width, area.h - 4.0), theme::TEXT);
    }
    canvas.finish()?;
    let place = Place {
        x: 0,
        y: 0,
        width: width as i32,
        height: height as i32,
    };
    display.put(
        edit.window,
        edit.context,
        display.opaque.depth,
        place,
        &buffer,
    )
}

/// The pointer is down at `x`, in pixels of the field.
pub fn point(field: Field, x: i16, select: bool) {
    let Some((_, gfx)) = TOOLS.with_borrow(Option::clone) else {
        return;
    };
    focus(Some(field));
    with(field, |edit| {
        let x = f32::from(x) / display().scale.get() + edit.scroll;
        let text = &edit.content.text;
        let ends = text.char_indices().map(|(at, _)| at).chain([text.len()]);
        let distance = |at: usize| {
            let (text, at) = shown(edit, at);
            (gfx.caret(&text, &STYLE, at) - x).abs()
        };
        let nearest = ends.min_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        edit.content.move_to(nearest.unwrap_or(0), select);
        paint(edit);
    });
}

pub fn select_all(field: Field) {
    with(field, |edit| {
        edit.content.anchor = 0;
        edit.content.caret = edit.content.text.len();
        paint(edit);
    });
}

/// Text from the clipboard for the field with the keyboard.
pub fn pasted(text: &str) {
    if let Some(field) = FOCUS.get() {
        let line: String = text.chars().filter(|c| !c.is_control()).collect();
        change(field, |content| content.insert(&line));
    }
}

fn change(field: Field, change: impl FnOnce(&mut Content)) {
    let changed = with(field, |edit| {
        let before = edit.content.text.clone();
        change(&mut edit.content);
        paint(edit);
        before != edit.content.text
    });
    if changed == Some(true) {
        send(Input::Field(field, FieldEvent::Changed));
    }
}

/// Returns false if no field has the keyboard.
pub fn key(window: Window, pressed: &Pressed, state: KeyButMask) -> bool {
    use Keysym as K;
    let Some(field) = FOCUS.get() else {
        return false;
    };
    let shift = state.contains(KeyButMask::SHIFT);
    let control = state.contains(KeyButMask::CONTROL);
    let event = match pressed.symbol {
        K::Return | K::KP_Enter => Some(FieldEvent::Submitted),
        K::Escape => Some(FieldEvent::Cancelled),
        K::Tab | K::ISO_Left_Tab => Some(FieldEvent::Left { backwards: shift }),
        _ => None,
    };
    if let Some(event) = event {
        send(Input::Field(field, event));
        return true;
    }
    if control {
        match pressed.plain {
            K::a => select_all(field),
            K::c | K::x => cut(window, field, pressed.plain == K::x),
            K::v => clipboard::paste(window, false),
            _ => {}
        }
    }
    change(field, |content| match pressed.symbol {
        K::Left | K::KP_Left => content.move_to(content.left(control), shift),
        K::Right | K::KP_Right => content.move_to(content.right(control), shift),
        K::Home | K::KP_Home => content.move_to(0, shift),
        K::End | K::KP_End => content.move_to(content.text.len(), shift),
        K::Insert if shift => clipboard::paste(window, false),
        K::BackSpace => {
            if content.selection().is_empty() {
                content.caret = content.left(control);
            }
            content.insert("");
        }
        K::Delete | K::KP_Delete => {
            if content.selection().is_empty() {
                content.caret = content.right(control);
            }
            content.insert("");
        }
        _ => {
            let text = &pressed.text;
            if !text.is_empty() && !text.contains(char::is_control) {
                content.insert(text);
            }
        }
    });
    true
}

/// Copies what is selected. A password stays where it is.
fn cut(window: Window, field: Field, remove: bool) {
    if field == Field::Password {
        return;
    }
    let selected = with(field, |edit| {
        edit.content.text[edit.content.selection()].to_owned()
    });
    if let Some(text) = selected.filter(|text| !text.is_empty()) {
        clipboard::copy(window, text);
        if remove {
            change(field, |content| content.insert(""));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content(text: &str) -> Content {
        Content {
            text: text.into(),
            caret: text.len(),
            anchor: text.len(),
        }
    }

    #[test]
    fn typing_replaces_the_selection() {
        let mut content = content("Größe");
        content.move_to(content.left(false), true);
        content.insert("er");
        assert_eq!((content.text.as_str(), content.caret), ("Größer", 8));
        assert!(content.selection().is_empty());
    }

    #[test]
    fn words_are_skipped_as_a_whole() {
        let mut content = content("one two  three");
        content.move_to(content.left(true), false);
        assert_eq!(content.caret, 9);
        content.move_to(content.left(true), false);
        assert_eq!(content.caret, 4);
        assert_eq!(content.right(true), 7);
        content.move_to(0, false);
        assert_eq!((content.left(true), content.left(false)), (0, 0));
    }

    #[test]
    fn the_caret_stays_between_characters() {
        let mut content = content("aé😀");
        for expected in [3, 1, 0, 0] {
            content.move_to(content.left(false), false);
            assert_eq!(content.caret, expected);
        }
        for expected in [1, 3, 7, 7] {
            content.move_to(content.right(false), false);
            assert_eq!(content.caret, expected);
        }
    }
}
