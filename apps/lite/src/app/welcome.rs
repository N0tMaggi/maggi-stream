//! Choosing a server and signing in.

use maggi_jellyfin::ServerAddress;

use super::App;
use crate::text::{address_error, address_warning, connect_error, server_error, sign_in_error};
use crate::ui::{Field, Output};

/// State of the page that is shown while nobody is signed in.
#[derive(Default)]
pub struct Welcome {
    pub busy: bool,
    pub error: Option<String>,
    /// Address the user has been warned about once.
    pub warned: Option<String>,
}

impl App {
    pub fn connect(&mut self) {
        if self.welcome.busy {
            return;
        }
        let address = match ServerAddress::parse(&self.fields.text(Field::Address)) {
            Ok(address) => address,
            Err(error) => {
                self.welcome.error = Some(address_error(self.text, error));
                return;
            }
        };
        let known = self.welcome.warned.as_deref() == Some(address.as_str());
        if let Some(warning) = address_warning(self.text, &address).filter(|_| !known) {
            self.welcome.error = Some(warning);
            self.welcome.warned = Some(address.to_string());
            return;
        }
        self.welcome.busy = true;
        self.welcome.error = None;
        let client = self.session.client_for(&address);
        self.remote.run(
            move || (client.server_info(), client),
            |app, (info, client)| {
                app.welcome = Welcome::default();
                match info {
                    Ok(info) => {
                        app.server_name = info.name;
                        if let Err(error) = app.session.use_server(client) {
                            app.welcome.error = Some(server_error(app.text, &error));
                        }
                        app.preload_for_session();
                    }
                    Err(error) => {
                        let message = connect_error(app.text, &error, client.server());
                        app.welcome.error = Some(message);
                    }
                }
                app.redraw();
            },
        );
    }

    pub fn sign_in(&mut self) {
        let Some(client) = self.session.client().cloned() else {
            return;
        };
        let username = self.fields.text(Field::Username).trim().to_owned();
        if self.welcome.busy || username.is_empty() {
            return;
        }
        let password = self.fields.text(Field::Password);
        self.welcome.busy = true;
        self.welcome.error = None;
        self.remote.run(
            move || client.sign_in(&username, &password),
            |app, answer| {
                app.welcome = Welcome::default();
                match answer.and_then(|session| app.session.signed_in(session)) {
                    Ok(()) => {
                        app.fields.set_text(Field::Password, "");
                        app.window.focus();
                        app.preload_for_session();
                        app.together_for_session();
                        app.open_browse();
                    }
                    Err(error) => app.welcome.error = Some(sign_in_error(app.text, &error)),
                }
                app.redraw();
            },
        );
    }

    /// Back to the address, with the current one filled in.
    pub fn change_server(&mut self) {
        self.close_player();
        self.end_together();
        let current = self.session.client().map(|c| c.server().to_owned());
        self.session.forget_server();
        self.preload_for_session();
        self.welcome = Welcome::default();
        self.pending_address = current;
        self.redraw();
    }

    pub fn sign_out(&mut self) {
        // A film in its own window would go on with the old account. Before the session
        // ends, so that the server still hears where it stopped.
        self.close_player();
        self.end_together();
        if let Some(client) = self.session.sign_out() {
            // Without an answer the token stays valid on the server, but it is
            // no longer known here.
            self.after_leaving(move || {
                let _ = client.sign_out();
            });
        }
        self.preload_for_session();
        self.leave_browse();
    }

    /// The server no longer accepts the token.
    pub fn session_ended(&mut self) {
        self.close_player();
        self.end_together();
        self.session.sign_out();
        self.preload_for_session();
        self.leave_browse();
        self.welcome.error = Some(self.text.session_ended.to_owned());
    }

    /// Nothing of one account may be left for the next one.
    fn leave_browse(&mut self) {
        self.browse = None;
        self.notice = None;
        self.images.clear();
        self.scrolls = Default::default();
        self.page = Output::default();
        self.fields.set_text(Field::Search, "");
        self.welcome = Welcome::default();
        self.redraw();
    }
}
