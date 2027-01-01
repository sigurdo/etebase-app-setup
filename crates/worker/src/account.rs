//! What the pastebin and the setup have in common.

use etebase::{error::Result, Account, Client, Collection, FetchOptions};

use crate::xhr::XhrClient;

pub const PAGE_SIZE: usize = 50;

pub fn client(server_url: &str) -> Result<Client> {
    Client::new_with_impl(server_url, Box::new(XhrClient))
}

/// The collections of a type that an account has access to. Etebase cannot list those of all types.
pub fn collections(account: &Account, collection_type: &str) -> Result<Vec<Collection>> {
    let manager = account.collection_manager()?;
    let mut collections = Vec::new();
    let mut stoken: Option<String> = None;
    loop {
        let options = FetchOptions::new()
            .limit(PAGE_SIZE)
            .stoken(stoken.as_deref());
        let page = manager.list(collection_type, Some(&options))?;
        collections.extend(page.data().iter().filter(|x| !x.is_deleted()).cloned());
        if page.done() {
            return Ok(collections);
        }
        stoken = page.stoken().map(str::to_string);
    }
}
