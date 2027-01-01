//! The pastebin demo, written against the public etebase-rs API.
//!
//! All pastes are items in one Etebase collection. Its owner creates it on the setup page and shares
//! it with a separate account, which the app then logs in with.

use std::{collections::HashMap, iter};

use demo_protocol::{Paste, PasteSummary};
use etebase::{
    error::{Error, Result},
    managers::ItemManager,
    Account, FetchOptions, Item, ItemMetadata, PrefetchOption,
};
use shared_protocol::Login;
use shared_worker::account::{client, collections, PAGE_SIZE};

/// Has to be entered on the setup page, which mentions it, as does the README
const COLLECTION_TYPE: &str = "etebase-app-setup.pastebin";

pub struct Pastebin {
    account: Account,
    items: ItemManager,
    /// The pastes as last seen by the user (in etebase's cache format), by UID. Edits are based on
    /// these, so that the server can reject edits of outdated pastes.
    opened: HashMap<String, Vec<u8>>,
}

impl Pastebin {
    fn new(account: Account) -> Result<Self> {
        let Some(collection) = collections(&account, COLLECTION_TYPE)?.into_iter().next() else {
            // The session is of no use, so do not leave its token behind
            account.logout()?;
            return Err(Error::NotFound(
                "This account has no access to a pastebin. Use the setup page to give it access."
                    .into(),
            ));
        };
        Ok(Self {
            items: account.collection_manager()?.item_manager(&collection)?,
            account,
            opened: HashMap::new(),
        })
    }

    pub fn login(server_url: &str, login: &Login) -> Result<Self> {
        Self::new(Account::login(
            client(server_url)?,
            &login.username,
            &login.password,
        )?)
    }

    /// Resumes a session from [`save`](Self::save)
    pub fn restore(session: &str) -> Result<Self> {
        // The saved session overrides the server URL
        let client = client(etebase::DEFAULT_SERVER_URL)?;
        Self::new(Account::restore(client, session, None)?)
    }

    /// The returned string gives full access to the account, including the encryption keys
    pub fn save(&self) -> Result<String> {
        self.account.save(None)
    }

    pub fn logout(&self) -> Result<()> {
        self.account.logout()
    }

    pub fn list(&self) -> Result<Vec<PasteSummary>> {
        let mut pastes = Vec::new();
        let mut stoken: Option<String> = None;
        loop {
            // Medium: leave out the contents, the list only needs the metadata
            let options = FetchOptions::new()
                .limit(PAGE_SIZE)
                .prefetch(&PrefetchOption::Medium)
                .stoken(stoken.as_deref());
            let page = self.items.list(Some(&options))?;
            for item in page.data().iter().filter(|x| !x.is_deleted()) {
                pastes.push(summarize(item)?);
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
        let item = self.items.fetch(uid, None)?;
        if item.is_deleted() {
            return Err(Error::NotFound("This paste has been deleted.".into()));
        }
        let paste = Paste {
            summary: summarize(&item)?,
            text: String::from_utf8_lossy(&item.content()?).into_owned(),
        };
        self.remember(&item)?;
        Ok(paste)
    }

    /// Returns the UID of the new paste
    pub fn create(&self, title: &str, text: &str, now: i64) -> Result<String> {
        let mut meta = ItemMetadata::new();
        meta.set_name(Some(title)).set_mtime(Some(now));
        let item = self.items.create(&meta, text.as_bytes())?;
        self.items.batch(iter::once(&item), None)?;
        Ok(item.uid().to_string())
    }

    /// Fails with [`Error::Conflict`] if the paste was changed elsewhere since it was opened
    pub fn update(&mut self, uid: &str, title: &str, text: &str, now: i64) -> Result<()> {
        let mut item = self.recall(uid)?;
        let mut meta = item.meta()?;
        meta.set_name(Some(title)).set_mtime(Some(now));
        item.set_meta(&meta)?;
        item.set_content(text.as_bytes())?;
        self.items.transaction(iter::once(&item), None)?;
        self.remember(&item)
    }

    pub fn delete(&mut self, uid: &str) -> Result<()> {
        let mut item = self.recall(uid)?;
        item.delete()?;
        self.items.transaction(iter::once(&item), None)?;
        self.opened.remove(uid);
        Ok(())
    }

    fn remember(&mut self, item: &Item) -> Result<()> {
        let cached = self.items.cache_save_with_content(item)?;
        self.opened.insert(item.uid().to_string(), cached);
        Ok(())
    }

    fn recall(&self, uid: &str) -> Result<Item> {
        let cached = self
            .opened
            .get(uid)
            .ok_or(Error::ProgrammingError("The paste has not been opened."))?;
        self.items.cache_load(cached)
    }
}

fn summarize(item: &Item) -> Result<PasteSummary> {
    let meta = item.meta()?;
    Ok(PasteSummary {
        uid: item.uid().to_string(),
        title: meta.name().unwrap_or_default().to_string(),
        mtime: meta.mtime(),
    })
}
