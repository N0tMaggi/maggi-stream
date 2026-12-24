//! Copy and paste. X11 has no store for it: the program that copied answers
//! whoever wants to paste.

use std::cell::RefCell;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, EventMask, PropMode, SELECTION_NOTIFY_EVENT,
    SelectionNotifyEvent, SelectionRequestEvent,
};
use x11rb::wrapper::ConnectionExt as _;

use super::display::display;
use super::window::Window;
use crate::Result;

/// Nobody types more than this into a field, in units of 4 bytes.
const LONGEST: u32 = 4096;

thread_local! {
    static COPIED: RefCell<String> = const { RefCell::new(String::new()) };
}

pub fn copy(window: Window, text: String) {
    let display = display();
    COPIED.set(text);
    let clipboard = display.atoms.CLIPBOARD;
    let _ = display
        .connection
        .set_selection_owner(window.window(), clipboard, x11rb::CURRENT_TIME);
}

/// Asks for the text. It arrives as an event, see [`pasted`].
pub fn paste(window: Window, marked: bool) {
    let display = display();
    let atoms = &display.atoms;
    let source = if marked {
        AtomEnum::PRIMARY.into()
    } else {
        atoms.CLIPBOARD
    };
    let _ = display.connection.convert_selection(
        window.window(),
        source,
        atoms.UTF8_STRING,
        atoms.PASTE,
        x11rb::CURRENT_TIME,
    );
}

pub fn pasted(window: Window, property: Atom) -> Option<String> {
    if property == x11rb::NONE {
        return None;
    }
    let display = display();
    let kind = display.atoms.UTF8_STRING;
    let request =
        display
            .connection
            .get_property(true, window.window(), property, kind, 0, LONGEST);
    String::from_utf8(request.ok()?.reply().ok()?.value).ok()
}

/// Another program wants what was copied here.
pub fn answer(request: &SelectionRequestEvent) -> Result<()> {
    let display = display();
    let (connection, atoms) = (&display.connection, &display.atoms);
    // Old programs leave the property out.
    let property = if request.property == x11rb::NONE {
        request.target
    } else {
        request.property
    };
    let known = if request.target == atoms.TARGETS {
        connection.change_property32(
            PropMode::REPLACE,
            request.requestor,
            property,
            AtomEnum::ATOM,
            &[atoms.TARGETS, atoms.UTF8_STRING, atoms.TEXT_PLAIN],
        )?;
        true
    } else if [atoms.UTF8_STRING, atoms.TEXT_PLAIN].contains(&request.target) {
        COPIED.with_borrow(|text| {
            connection.change_property8(
                PropMode::REPLACE,
                request.requestor,
                property,
                request.target,
                text.as_bytes(),
            )
        })?;
        true
    } else {
        false
    };
    let reply = SelectionNotifyEvent {
        response_type: SELECTION_NOTIFY_EVENT,
        sequence: 0,
        time: request.time,
        requestor: request.requestor,
        selection: request.selection,
        target: request.target,
        property: if known { property } else { x11rb::NONE },
    };
    connection.send_event(false, request.requestor, EventMask::NO_EVENT, reply)?;
    connection.flush()?;
    Ok(())
}
