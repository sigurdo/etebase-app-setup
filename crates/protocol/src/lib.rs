//! The messages between the user interface and the worker. They are sent as JSON.

use serde::{Deserialize, Serialize};

/// From the user interface to the worker
#[derive(Serialize, Deserialize)]
pub struct Call {
    /// Identifies the matching [`FromWorker::Reply`]
    pub id: u32,
    pub request: Request,
}

#[derive(Serialize, Deserialize)]
pub enum FromWorker {
    /// Something to tell the user while a request is running
    Progress(String),
    Reply {
        id: u32,
        result: Result<Response, Failure>,
    },
}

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
    /// Creates a pastebin in the owner's account if needed, and gives the app's account access
    Share {
        server: String,
        owner: Login,
        app: Login,
    },
    Revoke {
        server: String,
        owner: Login,
        app_username: String,
    },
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

#[derive(Serialize, Deserialize)]
pub struct Login {
    pub username: String,
    pub password: String,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub kind: FailureKind,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FailureKind {
    /// The password is wrong, or the session is no longer valid
    Unauthorized,
    /// The paste was changed elsewhere
    Conflict,
    /// The server could not be reached
    Connection,
    Other,
}
