//! JavaScript bindings for the pastebin. Must be used from a web worker, see [`xhr`].

mod pastebin;
mod xhr;

use etebase::error::Error;
use pastebin::Pastebin;
use serde::Serialize;
use wasm_bindgen::prelude::*;

type JsResult<T> = Result<T, JsValue>;

/// Turns an etebase error into a JavaScript `Error` whose `name` tells the variants apart
fn js_error(err: Error) -> JsValue {
    let name = match &err {
        Error::Unauthorized(_) => "Unauthorized",
        Error::Conflict(_) => "Conflict",
        Error::NotFound(_) => "NotFound",
        Error::PermissionDenied(_) => "PermissionDenied",
        Error::Connection(_) => "Connection",
        _ => "EtebaseError",
    };
    let js = js_sys::Error::new(&err.to_string());
    js.set_name(name);
    js.into()
}

fn json(value: &impl Serialize) -> JsResult<String> {
    serde_json::to_string(value).map_err(|err| js_sys::Error::new(&err.to_string()).into())
}

fn now() -> i64 {
    js_sys::Date::now() as i64
}

/// A logged in account. Methods that return structured data return it as JSON.
#[wasm_bindgen]
pub struct Session(Pastebin);

#[wasm_bindgen]
impl Session {
    pub fn signup(server: &str, username: &str, email: &str, password: &str) -> JsResult<Session> {
        Pastebin::signup(server, username, email, password)
            .map(Session)
            .map_err(js_error)
    }

    pub fn login(server: &str, username: &str, password: &str) -> JsResult<Session> {
        Pastebin::login(server, username, password)
            .map(Session)
            .map_err(js_error)
    }

    pub fn restore(session: &str) -> JsResult<Session> {
        Pastebin::restore(session).map(Session).map_err(js_error)
    }

    pub fn save(&self) -> JsResult<String> {
        self.0.save().map_err(js_error)
    }

    pub fn logout(&self) -> JsResult<()> {
        self.0.logout().map_err(js_error)
    }

    pub fn list(&self) -> JsResult<String> {
        json(&self.0.list().map_err(js_error)?)
    }

    pub fn open(&mut self, uid: &str) -> JsResult<String> {
        json(&self.0.open(uid).map_err(js_error)?)
    }

    pub fn create(&mut self, title: &str, text: &str) -> JsResult<String> {
        self.0.create(title, text, now()).map_err(js_error)
    }

    pub fn update(&mut self, uid: &str, title: &str, text: &str) -> JsResult<()> {
        self.0.update(uid, title, text, now()).map_err(js_error)
    }

    pub fn remove(&mut self, uid: &str) -> JsResult<()> {
        self.0.remove(uid).map_err(js_error)
    }

    #[wasm_bindgen(js_name = ownFingerprint)]
    pub fn own_fingerprint(&self) -> JsResult<String> {
        self.0.own_fingerprint().map_err(js_error)
    }

    #[wasm_bindgen(js_name = userFingerprint)]
    pub fn user_fingerprint(&self, username: &str) -> JsResult<String> {
        self.0.user_fingerprint(username).map_err(js_error)
    }

    pub fn share(&self, uid: &str, username: &str, fingerprint: &str) -> JsResult<()> {
        self.0.share(uid, username, fingerprint).map_err(js_error)
    }

    pub fn invitations(&mut self) -> JsResult<String> {
        json(&self.0.invitations().map_err(js_error)?)
    }

    #[wasm_bindgen(js_name = answerInvitation)]
    pub fn answer_invitation(&self, uid: &str, accept: bool) -> JsResult<()> {
        self.0.answer_invitation(uid, accept).map_err(js_error)
    }
}
