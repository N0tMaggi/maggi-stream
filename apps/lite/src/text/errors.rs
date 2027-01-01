//! Translates the errors of the Jellyfin client.

use maggi_jellyfin::{AddressError, Error, ServerAddress};

use maggi_together::Problem;

use super::Text;

pub fn address_error(text: &Text, error: AddressError) -> String {
    match error {
        AddressError::Empty => text.address_empty,
        AddressError::Scheme => text.address_scheme,
        AddressError::Credentials => text.address_credentials,
        AddressError::Invalid => text.address_invalid,
    }
    .to_owned()
}

/// Set when the password would cross the public internet unencrypted.
pub fn address_warning(text: &Text, address: &ServerAddress) -> Option<String> {
    address.warning().map(|_| text.address_exposed.to_owned())
}

/// Says what to do when there is no Jellyfin server at the address.
pub fn connect_error(text: &Text, error: &Error, address: &str) -> String {
    match error {
        Error::Redirected(target) => (text.redirected)(target),
        Error::Unreachable(_) if address.starts_with("https://") => (text.no_answer_https)(address),
        Error::Unreachable(_) => (text.no_answer)(address),
        _ => (text.not_jellyfin)(address),
    }
}

pub fn sign_in_error(text: &Text, error: &Error) -> String {
    match error {
        Error::Unauthorized => text.wrong_password.to_owned(),
        other => server_error(text, other),
    }
}

pub fn server_error(text: &Text, error: &Error) -> String {
    match error {
        Error::Unauthorized => text.session_ended,
        Error::Forbidden => text.forbidden,
        Error::NotFound => text.not_found,
        Error::RateLimited => text.rate_limited,
        Error::Unreachable(_) => text.unreachable,
        Error::Redirected(target) => return (text.redirected)(target),
        Error::Unexpected(_) => text.unexpected,
        Error::CredentialStore(_) => text.credential_store,
    }
    .to_owned()
}

pub fn together_problem(text: &Text, problem: Problem) -> &'static str {
    match problem {
        Problem::NotAllowed => text.together_not_allowed,
        Problem::GroupGone => text.together_gone,
        Problem::NoLibraryAccess => text.together_no_access,
        Problem::Connection => text.together_no_connection,
        Problem::Unknown => text.together_unknown,
    }
}
