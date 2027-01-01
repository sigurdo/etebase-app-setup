//! Runs etebase-rs for the user interface. This has to happen in a web worker, as etebase-rs blocks
//! on key derivation and on HTTP requests (see [`xhr`]).

mod account;
mod pastebin;
mod setup;
mod xhr;

use std::cell::RefCell;

use etebase::error::Error;
use pastebin::Pastebin;
use protocol::{Call, Failure, FailureKind, FromWorker, Request, Response};
use setup::Shared;
use wasm_bindgen::prelude::*;
use web_sys::DedicatedWorkerGlobalScope;

thread_local! {
    /// The logged in account
    static PASTEBIN: RefCell<Option<Pastebin>> = const { RefCell::new(None) };
}

/// Handles a message from the user interface. Called by `web/worker.js`.
#[wasm_bindgen]
pub fn handle(message: &str) -> Result<(), JsError> {
    let Call { id, request } = serde_json::from_str(message)?;
    let result = PASTEBIN
        .with_borrow_mut(|pastebin| respond(pastebin, request))
        .map_err(failure);
    send(&FromWorker::Reply { id, result });
    Ok(())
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
        Request::Share {
            server,
            owner,
            app,
            collection,
            confirmed,
        } => {
            let outcome = setup::share(
                &server,
                &owner,
                &app,
                &collection,
                confirmed,
                now(),
                &progress,
            )?;
            return Ok(match outcome {
                Shared::Yes => Response::Done,
                Shared::NeedsConfirmation { existing_name } => {
                    Response::NeedsConfirmation { existing_name }
                }
            });
        }
        Request::Revoke {
            server,
            owner,
            app_username,
            collection_type,
        } => {
            setup::revoke(&server, &owner, &app_username, &collection_type, &progress)?;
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
        Request::Login { .. }
        | Request::Restore { .. }
        | Request::Logout
        | Request::Share { .. }
        | Request::Revoke { .. } => unreachable!("handled above"),
    })
}

fn progress(message: &str) {
    send(&FromWorker::Progress(message.to_string()));
}

fn send(message: &FromWorker) {
    let json = serde_json::to_string(message).expect("messages can be serialized");
    js_sys::global()
        .unchecked_into::<DedicatedWorkerGlobalScope>()
        .post_message(&json.into())
        .expect("strings can be posted");
}

fn failure(err: Error) -> Failure {
    Failure {
        kind: match &err {
            Error::Unauthorized(_) => FailureKind::Unauthorized,
            Error::Conflict(_) => FailureKind::Conflict,
            Error::Connection(_) => FailureKind::Connection,
            _ => FailureKind::Other,
        },
        message: err.to_string(),
    }
}

fn now() -> i64 {
    js_sys::Date::now() as i64
}
