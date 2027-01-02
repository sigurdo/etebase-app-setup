//! The part of the setup page that uses etebase-rs. It runs in a web worker.

mod setup;

use etebase::error::Result;
use setup_protocol::{Request, Response};
use wasm_bindgen::prelude::*;

/// Handles a message from the user interface. Called by `worker.js`.
#[wasm_bindgen]
pub fn handle(message: &str) -> std::result::Result<(), JsError> {
    shared_worker::answer(message, respond)
}

fn respond(request: Request) -> Result<Response> {
    match request {
        Request::Share {
            server,
            owner,
            app,
            collection,
            confirmed,
        } => setup::share(&server, &owner, &app, &collection, confirmed.as_deref()),
        Request::Revoke {
            server,
            owner,
            app_username,
            collection_type,
        } => {
            setup::revoke(&server, &owner, &app_username, &collection_type)?;
            Ok(Response::Done)
        }
    }
}
