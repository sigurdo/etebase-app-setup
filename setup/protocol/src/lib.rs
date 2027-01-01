//! What the user interface of the setup page can ask its worker for.

use serde::{Deserialize, Serialize};
use shared_protocol::Login;

#[derive(Serialize, Deserialize)]
pub enum Request {
    /// Creates a collection in the owner's account if needed, and gives the app's account access.
    /// An existing collection is only shared if that is `confirmed`, as it can have data in it.
    Share {
        server: String,
        owner: Login,
        app: Login,
        collection: NewCollection,
        confirmed: bool,
    },
    /// Takes away an account's access to the owner's collections of a type
    Revoke {
        server: String,
        owner: Login,
        app_username: String,
        collection_type: String,
    },
}

impl shared_protocol::Request for Request {
    type Response = Response;
}

#[derive(Serialize, Deserialize)]
pub enum Response {
    Done,
    /// For [`Request::Share`]: nothing was shared, as there already is a collection of this type
    NeedsConfirmation {
        existing_name: String,
    },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct NewCollection {
    /// How the app finds its collection, e.g. `yourname.recipes`
    pub collection_type: String,
    pub name: String,
}
