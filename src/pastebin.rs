//! The pastebin itself, written against the public etebase-rs API.
//!
//! Every paste is its own Etebase collection: the title is the collection's metadata and the text
//! its content. Etebase shares whole collections, so this is what makes single pastes shareable.

use std::collections::HashMap;

use etebase::{
    error::{Error, Result},
    managers::CollectionManager,
    pretty_fingerprint, Account, Client, Collection, CollectionAccessLevel, FetchOptions,
    ItemMetadata, PrefetchOption, SignedInvitation, User,
};
use serde::Serialize;

use crate::xhr::XhrClient;

/// Keeps pastes apart from everything else in the account, such as EteSync calendars.
const COLLECTION_TYPE: &str = "test-etebase-rs.paste";
const PAGE_SIZE: usize = 50;

#[derive(Serialize)]
pub struct PasteSummary {
    uid: String,
    title: String,
    /// Milliseconds since the epoch
    mtime: Option<i64>,
    access: &'static str,
}

#[derive(Serialize)]
pub struct Paste {
    #[serde(flatten)]
    summary: PasteSummary,
    text: String,
}

#[derive(Serialize)]
pub struct Invitation {
    uid: String,
    sender: Option<String>,
    fingerprint: String,
}

pub struct Pastebin {
    account: Account,
    /// The collections as last seen by the user (in etebase's cache format), by UID. Edits are
    /// based on these, so that the server can reject edits of outdated pastes.
    opened: HashMap<String, Vec<u8>>,
    /// The invitations as last seen by the user
    invitations: Vec<SignedInvitation>,
}

impl Pastebin {
    fn new(account: Account) -> Self {
        Self {
            account,
            opened: HashMap::new(),
            invitations: Vec::new(),
        }
    }

    pub fn signup(server_url: &str, username: &str, email: &str, password: &str) -> Result<Self> {
        let user = User::new(username, email);
        Account::signup(client(server_url)?, &user, password).map(Self::new)
    }

    pub fn login(server_url: &str, username: &str, password: &str) -> Result<Self> {
        Account::login(client(server_url)?, username, password).map(Self::new)
    }

    /// Resumes a session from [`save`](Self::save)
    pub fn restore(session: &str) -> Result<Self> {
        // The saved session overrides the server URL
        let client = client(etebase::DEFAULT_SERVER_URL)?;
        Account::restore(client, session, None).map(Self::new)
    }

    /// The returned string gives full access to the account, including the encryption keys
    pub fn save(&self) -> Result<String> {
        self.account.save(None)
    }

    pub fn logout(&self) -> Result<()> {
        self.account.logout()
    }

    pub fn list(&self) -> Result<Vec<PasteSummary>> {
        let manager = self.account.collection_manager()?;
        let mut pastes = Vec::new();
        let mut stoken: Option<String> = None;
        loop {
            // Medium: leave out the contents, the list only needs the metadata
            let options = FetchOptions::new()
                .limit(PAGE_SIZE)
                .prefetch(&PrefetchOption::Medium)
                .stoken(stoken.as_deref());
            let page = manager.list(COLLECTION_TYPE, Some(&options))?;
            for collection in page.data().iter().filter(|x| !x.is_deleted()) {
                pastes.push(summarize(collection)?);
            }
            if page.done() {
                break;
            }
            stoken = page.stoken().map(str::to_string);
        }
        pastes.sort_by_key(|paste| std::cmp::Reverse(paste.mtime));
        Ok(pastes)
    }

    pub fn open(&mut self, uid: &str) -> Result<Paste> {
        let manager = self.account.collection_manager()?;
        let collection = manager.fetch(uid, None)?;
        // Links can contain any UID, including those of e.g. a calendar in the same account
        if collection.is_deleted() || collection.collection_type()? != COLLECTION_TYPE {
            return Err(Error::NotFound("There is no such paste.".into()));
        }
        let paste = Paste {
            summary: summarize(&collection)?,
            text: String::from_utf8_lossy(&collection.content()?).into_owned(),
        };
        self.remember(&manager, &collection)?;
        Ok(paste)
    }

    /// Returns the UID of the new paste
    pub fn create(&mut self, title: &str, text: &str, now: i64) -> Result<String> {
        let manager = self.account.collection_manager()?;
        let mut meta = ItemMetadata::new();
        meta.set_name(Some(title)).set_mtime(Some(now));
        let collection = manager.create(COLLECTION_TYPE, &meta, text.as_bytes())?;
        manager.upload(&collection, None)?;
        Ok(collection.uid().to_string())
    }

    /// Fails with [`Error::Conflict`] if the paste was changed elsewhere since it was opened
    pub fn update(&mut self, uid: &str, title: &str, text: &str, now: i64) -> Result<()> {
        let manager = self.account.collection_manager()?;
        let mut collection = self.recall(&manager, uid)?;
        let mut meta = collection.meta()?;
        meta.set_name(Some(title)).set_mtime(Some(now));
        collection.set_meta(&meta)?;
        collection.set_content(text.as_bytes())?;
        manager.transaction(&collection, None)?;
        self.remember(&manager, &collection)
    }

    /// Deletes an own paste for everyone, or leaves one that somebody else shared
    pub fn remove(&mut self, uid: &str) -> Result<()> {
        let manager = self.account.collection_manager()?;
        let mut collection = self.recall(&manager, uid)?;
        if collection.access_level() == CollectionAccessLevel::Admin {
            collection.delete()?;
            manager.transaction(&collection, None)?;
        } else {
            manager.member_manager(&collection)?.leave()?;
        }
        self.opened.remove(uid);
        Ok(())
    }

    /// The fingerprint of this account's public key, for others to compare with
    pub fn own_fingerprint(&self) -> Result<String> {
        Ok(pretty_fingerprint(
            self.account.invitation_manager()?.pubkey(),
        ))
    }

    pub fn user_fingerprint(&self, username: &str) -> Result<String> {
        let profile = self
            .account
            .invitation_manager()?
            .fetch_user_profile(username)?;
        Ok(pretty_fingerprint(profile.pubkey()))
    }

    /// Invites a user to read a paste. `fingerprint` is the one the user confirmed; checking it
    /// again keeps the server from swapping the key in the meantime.
    pub fn share(&self, uid: &str, username: &str, fingerprint: &str) -> Result<()> {
        let collection = self.recall(&self.account.collection_manager()?, uid)?;
        let manager = self.account.invitation_manager()?;
        let profile = manager.fetch_user_profile(username)?;
        if pretty_fingerprint(profile.pubkey()) != fingerprint {
            return Err(Error::Encryption("The user's public key has changed."));
        }
        manager.invite(
            &collection,
            username,
            profile.pubkey(),
            CollectionAccessLevel::ReadOnly,
        )
    }

    pub fn invitations(&mut self) -> Result<Vec<Invitation>> {
        let manager = self.account.invitation_manager()?;
        // One page is enough: the rest shows up once these are answered
        let options = FetchOptions::new().limit(PAGE_SIZE);
        let page = manager.list_incoming(Some(&options))?;
        self.invitations = page.data().clone();
        Ok(self
            .invitations
            .iter()
            .map(|invitation| Invitation {
                uid: invitation.uid().to_string(),
                sender: invitation.sender_username().map(str::to_string),
                fingerprint: pretty_fingerprint(invitation.sender_pubkey()),
            })
            .collect())
    }

    pub fn answer_invitation(&self, uid: &str, accept: bool) -> Result<()> {
        let invitation = self
            .invitations
            .iter()
            .find(|invitation| invitation.uid() == uid)
            .ok_or_else(|| Error::NotFound("There is no such invitation.".into()))?;
        let manager = self.account.invitation_manager()?;
        if accept {
            manager.accept(invitation)
        } else {
            manager.reject(invitation)
        }
    }

    fn remember(&mut self, manager: &CollectionManager, collection: &Collection) -> Result<()> {
        let cached = manager.cache_save_with_content(collection)?;
        self.opened.insert(collection.uid().to_string(), cached);
        Ok(())
    }

    fn recall(&self, manager: &CollectionManager, uid: &str) -> Result<Collection> {
        let cached = self
            .opened
            .get(uid)
            .ok_or(Error::ProgrammingError("The paste has not been opened."))?;
        manager.cache_load(cached)
    }
}

fn client(server_url: &str) -> Result<Client> {
    Client::new_with_impl(server_url, Box::new(XhrClient))
}

fn summarize(collection: &Collection) -> Result<PasteSummary> {
    let meta = collection.meta()?;
    Ok(PasteSummary {
        uid: collection.uid().to_string(),
        title: meta.name().unwrap_or_default().to_string(),
        mtime: meta.mtime(),
        access: match collection.access_level() {
            CollectionAccessLevel::Admin => "admin",
            CollectionAccessLevel::ReadWrite => "write",
            CollectionAccessLevel::ReadOnly => "read",
        },
    })
}
