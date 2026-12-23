//! Server address and sign-in, kept in the Windows Credential Manager.

use maggi_jellyfin::{Client, Device, Saved, ServerAddress, SessionStore, User};

/// Separate from the standard edition, so both can be signed in differently.
const STORE: &str = "maggi-stream/lite";

pub struct Session {
    store: SessionStore,
    saved: Saved,
    client: Option<Client>,
}

impl Session {
    /// Never fails: without a readable entry the user signs in again.
    pub fn load() -> Self {
        let store = SessionStore::new(STORE);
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
            saved,
            client,
        }
    }

    /// For the chosen server, signed in or not.
    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    pub fn user(&self) -> Option<&User> {
        self.client.as_ref()?.session().map(|session| &session.user)
    }

    /// A client for a new address. It has to be checked before [`Self::use_server`].
    pub fn client_for(&self, address: &ServerAddress) -> Client {
        Client::new(address, device(&self.saved))
    }

    pub fn use_server(&mut self, client: Client) -> maggi_jellyfin::Result<()> {
        self.saved.server = Some(client.server().to_owned());
        // A token must not travel to another server.
        self.saved.session = None;
        self.client = Some(client);
        self.store.save(&self.saved)
    }

    pub fn forget_server(&mut self) {
        self.saved.server = None;
        self.saved.session = None;
        self.client = None;
        // Only means that the address is still there after a restart.
        let _ = self.store.save(&self.saved);
    }

    pub fn signed_in(&mut self, session: maggi_jellyfin::Session) -> maggi_jellyfin::Result<()> {
        self.saved.session = Some(session.clone());
        self.client = self.client.take().map(|c| c.with_session(Some(session)));
        self.store.save(&self.saved)
    }

    /// Forgets the token and keeps the server. Returns the client that can
    /// still end the session on the server.
    pub fn sign_out(&mut self) -> Option<Client> {
        let old = self.client.clone().filter(|c| c.session().is_some());
        self.saved.session = None;
        self.client = self.client.take().map(|client| client.with_session(None));
        // A token that cannot be overwritten is at least no longer valid.
        let _ = self.store.save(&self.saved);
        old
    }
}

fn device(saved: &Saved) -> Device {
    Device {
        client: "maggi-stream Lite".into(),
        name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into()),
        id: saved.device_id.clone().unwrap_or_default(),
        version: env!("CARGO_PKG_VERSION").into(),
    }
}
