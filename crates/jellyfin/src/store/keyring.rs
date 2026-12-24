//! The part of the Secret Service (GNOME Keyring, KWallet, KeePassXC) that one
//! secret needs. <https://specifications.freedesktop.org/secret-service/>
//!
//! Every call ends after a short time, and none of them opens a password dialog.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use dbus::Path;
use dbus::arg::{AppendAll, PropMap, ReadAll, Variant};
use dbus::blocking::Connection;
use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;

/// For everything between opening and dropping a [`Keyring`].
const PATIENCE: Duration = Duration::from_millis(1500);

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_INTERFACE: &str = "org.freedesktop.Secret.Service";
const COLLECTION_INTERFACE: &str = "org.freedesktop.Secret.Collection";
const ITEM_INTERFACE: &str = "org.freedesktop.Secret.Item";

/// Session, parameters of the encryption, value and content type.
type Secret = (Path<'static>, Vec<u8>, Vec<u8>, String);

pub struct Keyring {
    connection: Connection,
    session: Path<'static>,
    attributes: HashMap<String, String>,
    deadline: Instant,
}

impl Keyring {
    /// `None` without a session bus or a keyring on it.
    pub fn open(name: &str) -> Option<Self> {
        let mut keyring = Self {
            connection: Connection::new_session().ok()?,
            session: Path::from("/"),
            attributes: HashMap::from([("application".to_owned(), name.to_owned())]),
            deadline: Instant::now() + PATIENCE,
        };
        // The bus belongs to the user, who could ask for the secret just as well.
        let arguments = ("plain", Variant(String::new()));
        let (_, session): (Variant<String>, Path<'static>) =
            keyring.service("OpenSession", arguments)?;
        keyring.session = session;
        Some(keyring)
    }

    pub fn load(&self) -> Option<Vec<u8>> {
        self.unlocked_items()?.iter().find_map(|item| {
            let (secret,): (Secret,) =
                self.call(item, ITEM_INTERFACE, "GetSecret", (self.session.clone(),))?;
            Some(secret.2)
        })
    }

    pub fn save(&self, secret: &[u8]) -> Option<()> {
        let (collection,): (Path<'static>,) = self.service("ReadAlias", ("default",))?;
        if is_none(&collection) || self.is_locked(&collection)? {
            return None;
        }
        let mut properties = PropMap::new();
        let label = "maggi-stream".to_owned();
        properties.insert(format!("{ITEM_INTERFACE}.Label"), Variant(Box::new(label)));
        let attributes = Variant(Box::new(self.attributes.clone()) as Box<_>);
        properties.insert(format!("{ITEM_INTERFACE}.Attributes"), attributes);
        let secret: Secret = (
            self.session.clone(),
            Vec::new(),
            secret.to_vec(),
            "application/json".into(),
        );
        let replace = true;
        let (item, _prompt): (Path<'static>, Path<'static>) = self.call(
            &collection,
            COLLECTION_INTERFACE,
            "CreateItem",
            (properties, secret, replace),
        )?;
        // Otherwise the keyring wants to ask for a password first.
        (!is_none(&item)).then_some(())
    }

    /// Entries in a locked keyring stay.
    pub fn remove(&self) {
        for item in self.unlocked_items().unwrap_or_default() {
            let _: Option<(Path<'static>,)> = self.call(&item, ITEM_INTERFACE, "Delete", ());
        }
    }

    fn unlocked_items(&self) -> Option<Vec<Path<'static>>> {
        let (unlocked, _locked): (Vec<Path<'static>>, Vec<Path<'static>>) =
            self.service("SearchItems", (self.attributes.clone(),))?;
        Some(unlocked)
    }

    fn is_locked(&self, collection: &Path<'static>) -> Option<bool> {
        self.connection
            .with_proxy(SERVICE, collection, self.patience())
            .get(COLLECTION_INTERFACE, "Locked")
            .ok()
    }

    fn service<R: ReadAll, A: AppendAll>(&self, method: &str, arguments: A) -> Option<R> {
        let path = Path::from("/org/freedesktop/secrets");
        self.call(&path, SERVICE_INTERFACE, method, arguments)
    }

    fn call<R: ReadAll, A: AppendAll>(
        &self,
        path: &Path<'static>,
        interface: &str,
        method: &str,
        arguments: A,
    ) -> Option<R> {
        self.connection
            .with_proxy(SERVICE, path, self.patience())
            .method_call(interface, method, arguments)
            .ok()
    }

    fn patience(&self) -> Duration {
        self.deadline.saturating_duration_since(Instant::now())
    }
}

/// The interface writes "nothing" as this path.
fn is_none(path: &Path<'_>) -> bool {
    &**path == "/"
}
