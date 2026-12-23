use std::sync::{Mutex, MutexGuard, PoisonError};

use maggi_jellyfin::{Client, Device, Saved, ServerAddress, SessionStore, User};

use crate::error::{CommandError, Result};

/// Owns server address and token. Nothing in here ever reaches the page
/// except the address and the name of the user.
pub struct SessionState {
    store: SessionStore,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    saved: Saved,
    client: Option<Client>,
    /// Address the user has been warned about once.
    warned: Option<String>,
}

impl SessionState {
    /// Never fails: without a readable entry the user signs in again.
    pub fn load(store: SessionStore) -> Self {
        let mut saved = store.load().unwrap_or_default();
        if saved.device_id.is_none() {
            saved.device_id = Device::new_id().ok();
        }
        let client = saved
            .server
            .as_deref()
            .and_then(|server| ServerAddress::parse(server).ok())
            .map(|server| Client::new(&server, device(&saved)).with_session(saved.session.clone()));
        Self {
            store,
            inner: Mutex::new(Inner {
                saved,
                client,
                warned: None,
            }),
        }
    }

    pub fn server(&self) -> Option<String> {
        self.lock().saved.server.clone()
    }

    pub fn client(&self) -> Result<Client> {
        self.lock()
            .client
            .clone()
            .ok_or_else(|| CommandError::new("unreachable", "Enter the server address first."))
    }

    /// Like [`Self::client`], but only for a signed-in user.
    pub fn signed_in(&self) -> Result<Client> {
        let client = self.client()?;
        if client.session().is_none() {
            return Err(CommandError::new("unauthorized", "Sign in first."));
        }
        Ok(client)
    }

    /// Checks the address before it replaces the current one.
    pub fn connect(&self, input: &str) -> Result<String> {
        let address = ServerAddress::parse(input)?;
        if let Some(warning) = address.warning() {
            let mut inner = self.lock();
            if inner.warned.as_deref() != Some(address.as_str()) {
                inner.warned = Some(address.to_string());
                let message = format!("{warning} Press Connect again to use it anyway.");
                return Err(CommandError::new("unknown", message));
            }
        }
        let client = Client::new(&address, device(&self.lock().saved));
        client
            .server_info()
            .map_err(|error| explain(&error, &address))?;

        let mut inner = self.lock();
        if inner.saved.server.as_deref() != Some(address.as_str()) {
            inner.saved.server = Some(address.to_string());
            // A token must not travel to another server.
            inner.saved.session = None;
            inner.client = Some(client);
            self.store.save(&inner.saved)?;
        }
        Ok(address.to_string())
    }

    pub fn sign_in(&self, username: &str, password: &str) -> Result<User> {
        let client = self.client()?;
        let session = client
            .sign_in(username, password)
            .map_err(|error| match error {
                maggi_jellyfin::Error::Unauthorized => {
                    CommandError::new("unauthorized", "User name or password is wrong.")
                }
                other => other.into(),
            })?;
        let user = session.user.clone();
        let mut inner = self.lock();
        inner.saved.session = Some(session.clone());
        inner.client = Some(client.with_session(Some(session)));
        self.store.save(&inner.saved)?;
        Ok(user)
    }

    /// Forgets the token even if the server cannot be reached.
    pub fn sign_out(&self) -> Result<()> {
        if let Ok(client) = self.signed_in() {
            let _ = client.sign_out();
        }
        self.forget_session()
    }

    /// `None` when nobody is signed in or the server has ended the session.
    pub fn current_user(&self) -> Result<Option<User>> {
        let Ok(client) = self.signed_in() else {
            return Ok(None);
        };
        match client.current_user() {
            Ok(user) => Ok(Some(user)),
            Err(maggi_jellyfin::Error::Unauthorized) => {
                self.forget_session()?;
                Ok(None)
            }
            Err(error) => Err(error.into()),
        }
    }

    fn forget_session(&self) -> Result<()> {
        let mut inner = self.lock();
        inner.saved.session = None;
        inner.client = inner.client.take().map(|client| client.with_session(None));
        self.store.save(&inner.saved)?;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Says what to do when there is no Jellyfin server at the address.
fn explain(error: &maggi_jellyfin::Error, address: &ServerAddress) -> CommandError {
    use maggi_jellyfin::Error;
    let message = match error {
        Error::Redirected(_) => error.to_string(),
        Error::Unreachable(_) if address.as_str().starts_with("https://") => format!(
            "No answer from {address}. Check the address and that Jellyfin is running. \
             If your server has no HTTPS, put http:// in front."
        ),
        Error::Unreachable(_) => format!(
            "No answer from {address}. Check the address, the port (usually 8096) and that \
             Jellyfin is running."
        ),
        _ => format!("{address} answers, but it is not a Jellyfin server. Check the port."),
    };
    CommandError::new(error.code(), message)
}

fn device(saved: &Saved) -> Device {
    Device {
        client: "maggi-stream".into(),
        name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into()),
        id: saved.device_id.clone().unwrap_or_default(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}
