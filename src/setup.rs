//! Creates the pastebin collection in the owner's account and manages who has access to it.

use std::iter;

use etebase::{
    error::{Error, Result},
    Account, Collection, CollectionAccessLevel, FetchOptions, ItemMetadata, IteratorListResponse,
    SignedInvitation,
};

use crate::pastebin::{client, collections, COLLECTION_TYPE, PAGE_SIZE};

pub struct Login<'a> {
    pub username: &'a str,
    pub password: &'a str,
}

/// Gives the `app` account access to the pastebin of `owner`, and creates the pastebin if needed.
/// Can safely be repeated, e.g. after it got interrupted.
pub fn share(
    server_url: &str,
    owner: &Login,
    app: &Login,
    now: i64,
    progress: &dyn Fn(&str),
) -> Result<()> {
    progress("Logging in to the pastebin account…");
    with_account(server_url, app, |app_account| {
        progress("Logging in to the main account…");
        with_account(server_url, owner, |owner_account| {
            share_between(owner_account, app_account, app.username, now, progress)
        })
    })
}

fn share_between(
    owner: &Account,
    app: &Account,
    app_username: &str,
    now: i64,
    progress: &dyn Fn(&str),
) -> Result<()> {
    let owner_key = owner.invitation_manager()?.pubkey().to_vec();
    let app_key = app.invitation_manager()?.pubkey().to_vec();
    if owner_key == app_key {
        return Err(Error::Generic(
            "The main account and the pastebin account must be different accounts.".into(),
        ));
    }

    progress("Looking for the pastebin…");
    let collection = match owned_collection(owner)? {
        Some(collection) => collection,
        None => {
            progress("Creating the pastebin…");
            create_collection(owner, now)?
        }
    };

    if find(app, collection.uid())?.is_none() {
        progress("Sharing the pastebin…");
        if incoming_invitation(app, &collection, &owner_key)?.is_none() {
            // Being logged in to both accounts, there is no need to trust the server on the key
            owner.invitation_manager()?.invite(
                &collection,
                app_username,
                &app_key,
                CollectionAccessLevel::ReadWrite,
            )?;
        }
        let invitation = incoming_invitation(app, &collection, &owner_key)?
            .ok_or_else(|| Error::Generic("The invitation did not arrive.".into()))?;
        app.invitation_manager()?.accept(&invitation)?;
    }

    progress("Testing access…");
    test_access(app, &collection, now).map_err(|err| match err {
        Error::PermissionDenied(reason) => Error::PermissionDenied(format!(
            "The pastebin is shared, but the pastebin account is not allowed to write to it: \
             {reason}"
        )),
        err => err,
    })
}

/// Takes away the access of an account to the pastebin of `owner`
pub fn revoke(
    server_url: &str,
    owner: &Login,
    app_username: &str,
    progress: &dyn Fn(&str),
) -> Result<()> {
    progress("Logging in to the main account…");
    with_account(server_url, owner, |account| {
        progress("Revoking access…");
        let collection = owned_collection(account)?
            .ok_or_else(|| Error::NotFound("The main account has no pastebin.".into()))?;
        let is_app = |username: &str| username.eq_ignore_ascii_case(app_username);

        // Invitations first, as they could otherwise be used to get back in
        let invitations = account.invitation_manager()?;
        let mut found = false;
        for invitation in all_pages(|options| invitations.list_outgoing(Some(options)))? {
            if invitation.collection() == collection.uid() && is_app(invitation.username()) {
                invitations.disinvite(&invitation)?;
                found = true;
            }
        }

        let members = account.collection_manager()?.member_manager(&collection)?;
        let mut others = Vec::new();
        for member in all_pages(|options| members.list(Some(options)))? {
            // Admin: the owner
            if member.access_level() == CollectionAccessLevel::Admin {
                continue;
            }
            if is_app(member.username()) {
                members.remove(member.username())?;
                found = true;
            } else {
                others.push(member.username().to_string());
            }
        }

        if found {
            return Ok(());
        }
        Err(Error::NotFound(if others.is_empty() {
            "No other account has access to the pastebin.".into()
        } else {
            format!(
                "{app_username} has no access to the pastebin. These accounts do: {}",
                others.join(", ")
            )
        }))
    })
}

/// Logs in, and always out again
fn with_account<T>(
    server_url: &str,
    login: &Login,
    action: impl FnOnce(&Account) -> Result<T>,
) -> Result<T> {
    let account = Account::login(client(server_url)?, login.username, login.password).map_err(
        |err| match err {
            // There are two logins on the page, so tell which one is wrong
            Error::Unauthorized(reason) => {
                Error::Unauthorized(format!("{}: {reason}", login.username))
            }
            err => err,
        },
    )?;
    let result = action(&account);
    let logout = account.logout();
    let value = result?;
    logout?;
    Ok(value)
}

fn owned_collection(owner: &Account) -> Result<Option<Collection>> {
    Ok(collections(owner)?
        .into_iter()
        .find(|x| x.access_level() == CollectionAccessLevel::Admin))
}

fn create_collection(owner: &Account, now: i64) -> Result<Collection> {
    let manager = owner.collection_manager()?;
    let mut meta = ItemMetadata::new();
    meta.set_name(Some("Pastebin")).set_mtime(Some(now));
    let collection = manager.create(COLLECTION_TYPE, &meta, &[])?;
    manager.upload(&collection, None)?;
    Ok(collection)
}

fn find(account: &Account, uid: &str) -> Result<Option<Collection>> {
    Ok(collections(account)?.into_iter().find(|x| x.uid() == uid))
}

fn incoming_invitation(
    app: &Account,
    collection: &Collection,
    owner_key: &[u8],
) -> Result<Option<SignedInvitation>> {
    let manager = app.invitation_manager()?;
    let invitations = all_pages(|options| manager.list_incoming(Some(options)))?;
    Ok(invitations
        .into_iter()
        .find(|x| x.collection() == collection.uid() && x.sender_pubkey() == owner_key))
}

/// Writes, reads and deletes an item as the pastebin account
fn test_access(app: &Account, collection: &Collection, now: i64) -> Result<()> {
    let collection = find(app, collection.uid())?
        .ok_or_else(|| Error::NotFound("The pastebin account cannot see the pastebin.".into()))?;
    let items = app.collection_manager()?.item_manager(&collection)?;
    let mut meta = ItemMetadata::new();
    meta.set_name(Some("Access test")).set_mtime(Some(now));
    let item = items.create(&meta, b"test")?;
    items.batch(iter::once(&item), None)?;
    let mut item = items.fetch(item.uid(), None)?;
    let intact = item.content()? == b"test";
    item.delete()?;
    items.batch(iter::once(&item), None)?;
    if intact {
        Ok(())
    } else {
        Err(Error::Generic("The server returned the wrong data.".into()))
    }
}

fn all_pages<T: Clone>(
    fetch: impl Fn(&FetchOptions) -> Result<IteratorListResponse<T>>,
) -> Result<Vec<T>> {
    let mut all = Vec::new();
    let mut iterator: Option<String> = None;
    loop {
        let options = FetchOptions::new()
            .limit(PAGE_SIZE)
            .iterator(iterator.as_deref());
        let page = fetch(&options)?;
        all.extend_from_slice(page.data());
        if page.done() {
            return Ok(all);
        }
        iterator = page.iterator().map(str::to_string);
    }
}
