//! How a user interface and its worker talk to each other. Messages are sent as JSON. What an app can
//! ask for is up to its own protocol crate.

use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// What an app can ask its worker for
pub trait Request: Serialize + DeserializeOwned {
    type Response: Serialize + DeserializeOwned;
}

/// From the user interface to the worker
#[derive(Serialize, Deserialize)]
pub struct Call<R> {
    /// Identifies the matching [`FromWorker::Reply`]
    pub id: u32,
    pub request: R,
}

#[derive(Serialize, Deserialize)]
pub enum FromWorker<T> {
    /// Something to tell the user while a request is running
    Progress(String),
    Reply {
        id: u32,
        result: Result<T, Failure>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Login {
    pub username: String,
    pub password: String,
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
    /// The data was changed elsewhere
    Conflict,
    /// The server could not be reached
    Connection,
    Other,
}
