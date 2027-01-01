//! What the user interface of the pastebin can ask its worker for.

use serde::{Deserialize, Serialize};
use shared_protocol::Login;

#[derive(Serialize, Deserialize)]
pub enum Request {
    Login {
        server: String,
        login: Login,
    },
    /// Resumes a session from [`Request::Save`]
    Restore {
        session: String,
    },
    Save,
    Logout,
    List,
    Open {
        uid: String,
    },
    Create {
        title: String,
        text: String,
    },
    /// Fails if the paste was changed elsewhere since it was opened
    Update {
        uid: String,
        title: String,
        text: String,
    },
    Delete {
        uid: String,
    },
}

impl shared_protocol::Request for Request {
    type Response = Response;
}

#[derive(Serialize, Deserialize)]
pub enum Response {
    /// The request succeeded and there is nothing to return
    Done,
    /// For [`Request::Save`]. Gives full access to the account, including the encryption keys.
    Saved(String),
    /// For [`Request::List`]
    Pastes(Vec<PasteSummary>),
    /// For [`Request::Open`]
    Paste(Paste),
    /// For [`Request::Create`]: the UID of the new paste
    Created(String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct PasteSummary {
    pub uid: String,
    pub title: String,
    /// Milliseconds since the epoch
    pub mtime: Option<i64>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Paste {
    pub summary: PasteSummary,
    pub text: String,
}
