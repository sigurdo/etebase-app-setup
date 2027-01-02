//! Helpers for working with accounts.

use etebase::{
    error::{Error, Result},
    Account, Client, Collection, FetchOptions,
};

use crate::xhr::XhrClient;

pub const PAGE_SIZE: usize = 50;

pub fn client(server_url: &str) -> Result<Client> {
    Client::new_with_impl(server_url, Box::new(XhrClient))
}

/// The collections of a type that an account has access to. Etebase cannot list those of all types.
///
/// The server selects them, so this checks that it is honest. Otherwise it could get a user to share
/// their calendar as the collection of some app. The key of a collection only decrypts together with
/// the right type, so the server cannot make up the type either.
pub fn collections(account: &Account, collection_type: &str) -> Result<Vec<Collection>> {
    let manager = account.collection_manager()?;
    let mut collections = Vec::new();
    let mut stoken: Option<String> = None;
    loop {
        let options = FetchOptions::new()
            .limit(PAGE_SIZE)
            .stoken(stoken.as_deref());
        let page = manager.list(collection_type, Some(&options))?;
        for collection in page.data().iter().filter(|x| !x.is_deleted()) {
            if collection.collection_type()? != collection_type {
                return Err(Error::Generic(
                    "The server returned a collection of another type. Do not trust this server."
                        .into(),
                ));
            }
            collections.push(collection.clone());
        }
        if page.done() {
            return Ok(collections);
        }
        stoken = page.stoken().map(str::to_string);
    }
}
