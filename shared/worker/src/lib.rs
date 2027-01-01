//! Runs etebase-rs for a user interface. This has to happen in a web worker, as etebase-rs blocks on
//! key derivation and on HTTP requests (see [`xhr`]).

pub mod account;
mod xhr;

use etebase::error::{Error, Result};
use shared_protocol::{Call, Failure, FailureKind, FromWorker, Request};
use wasm_bindgen::prelude::*;
use web_sys::DedicatedWorkerGlobalScope;

/// Answers a message from the user interface
pub fn answer<R: Request>(
    message: &str,
    respond: impl FnOnce(R) -> Result<R::Response>,
) -> std::result::Result<(), JsError> {
    let Call { id, request } = serde_json::from_str(message)?;
    let result = respond(request).map_err(failure);
    send(&FromWorker::Reply { id, result });
    Ok(())
}

/// Tells the user what is happening while a request is running
pub fn progress(message: &str) {
    send(&FromWorker::<()>::Progress(message.to_string()));
}

fn send<T: serde::Serialize>(message: &FromWorker<T>) {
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

/// Milliseconds since the epoch
pub fn now() -> i64 {
    js_sys::Date::now() as i64
}
