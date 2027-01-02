//! Creates a collection for an app in the owner's account, and manages who has access to it.
//!
//! Etebase has no access tokens for single collections. Instead, each app gets an account of its own
//! that only has access to its collection. What is in the collection is up to the app.

use std::iter;

use etebase::{
    error::{Error, Result},
    Account, Collection, CollectionAccessLevel, FetchOptions, ItemMetadata, IteratorListResponse,
    SignedInvitation,
};
use setup_protocol::{NewCollection, Response};
use shared_protocol::Login;
use shared_worker::{
    account::{client, collections, PAGE_SIZE},
    now, progress,
};

/// The types that Etebase specifies for calendars, contacts, tasks and notes start with this
const RESERVED_PREFIX: &str = "etebase.";

/// Gives the `app` account access to a collection of `owner`, and creates the collection if there
/// is none of its type. Can safely be repeated, e.g. after it got interrupted.
pub fn share(
    server_url: &str,
    owner: &Login,
    app: &Login,
    collection: &NewCollection,
    confirmed: Option<&str>,
) -> Result<Response> {
    check_type(&collection.collection_type)?;
    progress("Logging in to the app account…");
    with_account(server_url, app, |app_account| {
        progress("Logging in to the main account…");
        with_account(server_url, owner, |owner_account| {
            let owner_key = owner_account.invitation_manager()?.pubkey().to_vec();
            if owner_key == app_account.invitation_manager()?.pubkey() {
                return Err(Error::Generic(
                    "The main account and the app account must be different accounts.".into(),
                ));
            }

            progress("Looking for the collection…");
            let existing = owned_collections(owner_account, &collection.collection_type)?;
            let chosen = existing
                .iter()
                .find(|x| Some(x.uid()) == confirmed)
                .or(existing.first());
            let collection = match chosen {
                Some(existing) => {
                    // This also fails if the server put the UID on another collection
                    let meta = existing.meta()?;
                    if Some(existing.uid()) != confirmed {
                        return Ok(Response::NeedsConfirmation {
                            uid: existing.uid().to_string(),
                            name: meta.name().unwrap_or_default().to_string(),
                        });
                    }
                    existing.clone()
                }
                None => {
                    progress("Creating the collection…");
                    create_collection(owner_account, collection)?
                }
            };

            progress("Sharing the collection…");
            give_access(owner_account, app_account, &app.username, &collection)?;
            progress("Testing access…");
            test_access(app_account, &collection).map_err(|err| match err {
                Error::PermissionDenied(reason) => Error::PermissionDenied(format!(
                    "The collection is shared, but the app account is not allowed to write to it: \
                     {reason}"
                )),
                err => err,
            })?;
            Ok(Response::Done)
        })
    })
}

fn give_access(
    owner: &Account,
    app: &Account,
    app_username: &str,
    collection: &Collection,
) -> Result<()> {
    if find(app, collection)?.is_some() {
        return Ok(());
    }
    let sender = owner.invitation_manager()?;
    let receiver = app.invitation_manager()?;
    if incoming_invitation(app, collection, sender.pubkey())?.is_none() {
        // Being logged in to both accounts, there is no need to trust the server on the key
        sender.invite(
            collection,
            app_username,
            receiver.pubkey(),
            CollectionAccessLevel::ReadWrite,
        )?;
    }
    let invitation = incoming_invitation(app, collection, sender.pubkey())?
        .ok_or_else(|| Error::Generic("The invitation did not arrive.".into()))?;
    receiver.accept(&invitation)
}

/// Takes away the access of an account to all collections of a type that `owner` owns
pub fn revoke(
    server_url: &str,
    owner: &Login,
    app_username: &str,
    collection_type: &str,
) -> Result<()> {
    check_type(collection_type)?;
    progress("Logging in to the main account…");
    with_account(server_url, owner, |account| {
        progress("Revoking access…");
        let collections = owned_collections(account, collection_type)?;
        if collections.is_empty() {
            return Err(Error::NotFound(format!(
                "The main account has no collection of the type {collection_type}."
            )));
        }
        let is_app = |username: &str| username.eq_ignore_ascii_case(app_username);
        let mut found = false;
        let mut others = Vec::new();

        // Invitations first, as they could otherwise be used to get back in
        let invitations = account.invitation_manager()?;
        for invitation in all_pages(|options| invitations.list_outgoing(Some(options)))? {
            let concerned = collections
                .iter()
                .any(|collection| collection.uid() == invitation.collection());
            if concerned && is_app(invitation.username()) {
                invitations.disinvite(&invitation)?;
                found = true;
            }
        }

        for collection in &collections {
            let members = account.collection_manager()?.member_manager(collection)?;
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
        }

        if found {
            return Ok(());
        }
        Err(Error::NotFound(if others.is_empty() {
            "No other account has access to this collection.".into()
        } else {
            format!(
                "{app_username} has no access to this collection. These accounts do: {}",
                others.join(", ")
            )
        }))
    })
}

/// Keeps a typo or a misunderstanding from sharing somebody's calendar
fn check_type(collection_type: &str) -> Result<()> {
    if collection_type
        .to_ascii_lowercase()
        .starts_with(RESERVED_PREFIX)
    {
        return Err(Error::Generic(format!(
            "Types that start with \"{RESERVED_PREFIX}\" are for calendars, contacts, tasks and \
             notes. Use a type of your own for your app."
        )));
    }
    Ok(())
}

/// Logs in, and always out again
fn with_account<T>(
    server_url: &str,
    login: &Login,
    action: impl FnOnce(&Account) -> Result<T>,
) -> Result<T> {
    let account =
        Account::login(client(server_url)?, &login.username, &login.password).map_err(|err| {
            match err {
                // There are several logins on the page, so tell which one is wrong
                Error::Unauthorized(reason) => {
                    Error::Unauthorized(format!("{}: {reason}", login.username))
                }
                err => err,
            }
        })?;
    let result = action(&account);
    let logout = account.logout();
    let value = result?;
    logout?;
    Ok(value)
}

fn owned_collections(owner: &Account, collection_type: &str) -> Result<Vec<Collection>> {
    let mut owned = collections(owner, collection_type)?;
    owned.retain(|x| x.access_level() == CollectionAccessLevel::Admin);
    Ok(owned)
}

fn create_collection(owner: &Account, new: &NewCollection) -> Result<Collection> {
    let manager = owner.collection_manager()?;
    let mut meta = ItemMetadata::new();
    meta.set_name(Some(new.name.as_str()))
        .set_mtime(Some(now()));
    let collection = manager.create(&new.collection_type, &meta, &[])?;
    manager.upload(&collection, None)?;
    Ok(collection)
}

/// The same collection, as another account sees it
fn find(account: &Account, collection: &Collection) -> Result<Option<Collection>> {
    Ok(collections(account, &collection.collection_type()?)?
        .into_iter()
        .find(|x| x.uid() == collection.uid()))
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

/// Writes, reads and deletes an item as the app's account
fn test_access(app: &Account, collection: &Collection) -> Result<()> {
    let collection = find(app, collection)?
        .ok_or_else(|| Error::NotFound("The app account cannot see the collection.".into()))?;
    let items = app.collection_manager()?.item_manager(&collection)?;
    let mut meta = ItemMetadata::new();
    meta.set_name(Some("Access test")).set_mtime(Some(now()));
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
