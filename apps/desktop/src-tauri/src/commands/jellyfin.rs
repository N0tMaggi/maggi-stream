use std::collections::BTreeMap;

use maggi_jellyfin::{Method, User};
use serde_json::Value;
use tauri::State;
use tauri::ipc::{InvokeResponseBody, Response};

use crate::error::{CommandError, Result};
use crate::routes::{RouteKind, allowed};
use crate::session::SessionState;

#[tauri::command]
pub fn server_address(session: State<'_, SessionState>) -> Option<String> {
    session.server()
}

/// Checks the address, stores it and returns its normalised form.
#[tauri::command(async)]
pub fn connect_server(session: State<'_, SessionState>, address: String) -> Result<String> {
    session.connect(&address)
}

#[tauri::command(async)]
pub fn server_name(session: State<'_, SessionState>) -> Result<String> {
    Ok(session.client()?.server_info()?.name)
}

#[tauri::command(async)]
pub fn session(session: State<'_, SessionState>) -> Result<Option<User>> {
    session.current_user()
}

#[tauri::command(async)]
pub fn sign_in(
    session: State<'_, SessionState>,
    username: String,
    password: String,
) -> Result<User> {
    session.sign_in(&username, &password)
}

#[tauri::command(async)]
pub fn sign_out(session: State<'_, SessionState>) -> Result<()> {
    session.sign_out()
}

/// Forwards an API call. The answer is passed on as the JSON text it is.
#[tauri::command(async)]
pub fn jellyfin_request(
    session: State<'_, SessionState>,
    method: String,
    path: String,
    query: BTreeMap<String, String>,
    body: Option<Value>,
) -> Result<Response> {
    if allowed(&method, &path) != Some(RouteKind::Api) {
        return Err(CommandError::new(
            "forbidden",
            "This request is not allowed.",
        ));
    }
    let method = match method.as_str() {
        "GET" => Method::Get,
        "POST" => Method::Post,
        _ => Method::Delete,
    };
    let query: Vec<(String, String)> = query.into_iter().collect();
    let (_, answer) = session
        .signed_in()?
        .request(method, &path, &query, body.as_ref())?;
    let mut text = String::from_utf8(answer)
        .map_err(|_| CommandError::new("unknown", "The server sent an unexpected answer."))?;
    if text.trim().is_empty() {
        text = "null".into();
    }
    Ok(Response::new(InvokeResponseBody::Json(text)))
}
