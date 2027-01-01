//! The part of the pastebin that uses etebase-rs. It runs in a web worker.

mod pastebin;

use std::cell::RefCell;

use demo_protocol::{Request, Response};
use etebase::error::Error;
use pastebin::Pastebin;
use shared_worker::now;
use wasm_bindgen::prelude::*;

thread_local! {
    /// The logged in account
    static PASTEBIN: RefCell<Option<Pastebin>> = const { RefCell::new(None) };
}

/// Handles a message from the user interface. Called by `worker.js`.
#[wasm_bindgen]
pub fn handle(message: &str) -> Result<(), JsError> {
    shared_worker::answer(message, |request| {
        PASTEBIN.with_borrow_mut(|pastebin| respond(pastebin, request))
    })
}

fn respond(pastebin: &mut Option<Pastebin>, request: Request) -> Result<Response, Error> {
    // These do not need a session
    let request = match request {
        Request::Login { server, login } => {
            *pastebin = Some(Pastebin::login(&server, &login)?);
            return Ok(Response::Done);
        }
        Request::Restore { session } => {
            *pastebin = Some(Pastebin::restore(&session)?);
            return Ok(Response::Done);
        }
        request => request,
    };

    if matches!(request, Request::Logout) {
        // Forget the keys even if the server cannot be reached
        if let Some(pastebin) = pastebin.take() {
            pastebin.logout()?;
        }
        return Ok(Response::Done);
    }

    let pastebin = pastebin
        .as_mut()
        .ok_or(Error::ProgrammingError("Not logged in."))?;
    Ok(match request {
        Request::Save => Response::Saved(pastebin.save()?),
        Request::List => Response::Pastes(pastebin.list()?),
        Request::Open { uid } => Response::Paste(pastebin.open(&uid)?),
        Request::Create { title, text } => {
            Response::Created(pastebin.create(&title, &text, now())?)
        }
        Request::Update { uid, title, text } => {
            pastebin.update(&uid, &title, &text, now())?;
            Response::Done
        }
        Request::Delete { uid } => {
            pastebin.delete(&uid)?;
            Response::Done
        }
        Request::Login { .. } | Request::Restore { .. } | Request::Logout => {
            unreachable!("handled above")
        }
    })
}
