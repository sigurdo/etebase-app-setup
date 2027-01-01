//! Which page to show, from the part of the URL after the `#`.
//!
//! This does not use `leptos_router`, which needs a server that answers every path with the same
//! page. GitHub Pages does not do that.

use leptos::{ev, prelude::*};

#[derive(Clone, PartialEq)]
pub enum Route {
    /// `#/`, and anything unknown
    List,
    /// `#/new`
    New,
    /// `#/p/<uid>`
    Show(String),
    /// `#/p/<uid>/edit`
    Edit(String),
}

impl Route {
    fn current() -> Self {
        let hash = location().hash().unwrap_or_default();
        let parts: Vec<&str> = hash.split('/').skip(1).collect();
        match parts[..] {
            ["new"] => Self::New,
            ["p", uid] => Self::Show(uid.to_string()),
            ["p", uid, "edit"] => Self::Edit(uid.to_string()),
            _ => Self::List,
        }
    }

    /// For links
    pub fn href(&self) -> String {
        match self {
            Self::List => "#/".into(),
            Self::New => "#/new".into(),
            Self::Show(uid) => format!("#/p/{uid}"),
            Self::Edit(uid) => format!("#/p/{uid}/edit"),
        }
    }

    pub fn navigate(&self) {
        // Triggers the event that `use_route` listens to
        let _ = location().set_hash(&self.href());
    }
}

/// The current route, as a signal that follows the URL
pub fn use_route() -> ReadSignal<Route> {
    let (route, set_route) = signal(Route::current());
    let listener = window_event_listener(ev::hashchange, move |_| set_route.set(Route::current()));
    on_cleanup(move || listener.remove());
    route
}
