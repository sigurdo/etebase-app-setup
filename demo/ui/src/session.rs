//! Whether the user is logged in. The keys themselves stay in the worker.

use demo_protocol::{Request, Response};
use leptos::{prelude::*, task::spawn_local};
use shared_protocol::{Failure, FailureKind, Login};
use shared_ui::backend;
use web_sys::Storage;

use crate::route::Route;

/// `sessionStorage`, as it is gone when the tab closes. The saved session contains the account's
/// encryption keys, and all GitHub Pages sites on one domain share their storage.
const STORAGE_KEY: &str = "etebase-app-setup.pastebin.session";

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Restoring,
    LoggedOut,
    LoggedIn,
}

/// Available to all components of the pastebin as a context
#[derive(Clone, Copy)]
pub struct Session {
    state: RwSignal<State>,
    /// Why the user has to log in again
    notice: RwSignal<String>,
}

impl Session {
    /// Resumes the saved session, if there is one
    pub fn start() -> Self {
        let saved = storage().and_then(|x| x.get_item(STORAGE_KEY).ok().flatten());
        let session = Self {
            state: RwSignal::new(if saved.is_some() {
                State::Restoring
            } else {
                State::LoggedOut
            }),
            notice: RwSignal::default(),
        };
        if let Some(saved) = saved {
            spawn_local(session.restore(saved));
        }
        session
    }

    async fn restore(self, saved: String) {
        match backend::call(Request::Restore { session: saved }).await {
            Ok(_) => self.state.set(State::LoggedIn),
            Err(failure) => {
                // Keep it if only the connection failed, so that reloading can try again
                if failure.kind != FailureKind::Connection {
                    forget_saved();
                }
                self.notice.set(failure.message);
                self.state.set(State::LoggedOut);
            }
        }
    }

    pub fn state(self) -> State {
        self.state.get()
    }

    pub fn notice(self) -> String {
        self.notice.get()
    }

    pub async fn login(self, server: String, login: Login, remember: bool) -> Result<(), Failure> {
        self.notice.set(String::new());
        backend::call(Request::Login { server, login }).await?;
        if remember {
            if let Response::Saved(saved) = backend::call(Request::Save).await? {
                if let Some(storage) = storage() {
                    let _ = storage.set_item(STORAGE_KEY, &saved);
                }
            }
        }
        self.state.set(State::LoggedIn);
        Ok(())
    }

    pub async fn logout(self) {
        let result = backend::call(Request::Logout).await;
        // Without a connection this still logs out here, but the token stays valid
        self.end(result.err().map(|x| x.message).unwrap_or_default());
        Route::List.navigate();
    }

    /// Calls the worker, and ends the session if the server no longer accepts it
    pub async fn call(self, request: Request) -> Result<Response, Failure> {
        let result = backend::call(request).await;
        if matches!(&result, Err(failure) if failure.kind == FailureKind::Unauthorized) {
            self.end("Your session has expired. Please log in again.".into());
        }
        result
    }

    /// Changing the state also removes the page with any decrypted text
    fn end(self, notice: String) {
        forget_saved();
        self.notice.set(notice);
        self.state.set(State::LoggedOut);
    }
}

fn storage() -> Option<Storage> {
    window().session_storage().ok().flatten()
}

fn forget_saved() {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(STORAGE_KEY);
    }
}
