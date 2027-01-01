//! The setup page, for creating and sharing the pastebin and for revoking access to it.

use leptos::{ev::SubmitEvent, prelude::*};
use protocol::{Login, Request};

use crate::{
    backend::{self, Progress},
    components::{default_server, ActionStatus, ServerField},
};

#[component]
pub fn SetupPage() -> impl IntoView {
    view! {
        <header>
            <span class="brand">"Etebase Pastebin setup"</span>
        </header>
        <main>
            <p>
                "This page asks for the password of your main account, which protects everything in it. Use a private window, or run the page on your own computer as described in the README. Nothing you enter is stored."
            </p>
            <ShareForm />
            <RevokeForm />
        </main>
    }
}

/// The contents of the input fields for an account
#[derive(Clone, Copy, Default)]
struct LoginFields {
    username: RwSignal<String>,
    password: RwSignal<String>,
}

impl LoginFields {
    fn get(self) -> Login {
        Login {
            username: self.username.get_untracked().trim().to_string(),
            password: self.password.get_untracked(),
        }
    }

    fn clear(self) {
        self.username.set(String::new());
        self.password.set(String::new());
    }
}

#[component]
fn LoginFieldset(
    legend: &'static str,
    /// Prefix for the names of the input fields
    name: &'static str,
    fields: LoginFields,
) -> impl IntoView {
    view! {
        <fieldset>
            <legend>{legend}</legend>
            <label>
                "Username "
                <input
                    name=name
                    autocomplete="off"
                    autocapitalize="none"
                    required
                    bind:value=fields.username
                />
            </label>
            <label>
                "Password "
                <input
                    name=format!("{name}Password")
                    type="password"
                    autocomplete="off"
                    required
                    bind:value=fields.password
                />
            </label>
        </fieldset>
    }
}

#[component]
fn ShareForm() -> impl IntoView {
    let Progress(progress) = expect_context();
    let server = RwSignal::new(default_server());
    let owner = LoginFields::default();
    let app = LoginFields::default();

    let share = Action::new_local(move |_: &()| {
        let app_login = app.get();
        let username = app_login.username.clone();
        let request = Request::Share {
            server: server.get_untracked(),
            owner: owner.get(),
            app: app_login,
        };
        async move {
            backend::call(request).await.map_err(|x| x.message)?;
            owner.clear();
            app.clear();
            Ok(format!(
                "Done. You can now log in to the pastebin as {username}."
            ))
        }
    });
    let on_submit = move |event: SubmitEvent| {
        event.prevent_default();
        share.dispatch_local(());
    };

    view! {
        <form id="share-form" on:submit=on_submit>
            <h1>"Create and share"</h1>
            <p>
                "Creates a pastebin in your main account, unless it already has one, and gives the pastebin account access to it."
            </p>
            <LoginFieldset legend="Main account" name="owner" fields=owner />
            <LoginFieldset legend="Pastebin account" name="app" fields=app />
            <ServerField server />
            <button class="primary" disabled=share.pending()>
                "Create and share"
            </button>
            <ActionStatus action=share pending=progress />
        </form>
    }
}

#[component]
fn RevokeForm() -> impl IntoView {
    let Progress(progress) = expect_context();
    let server = RwSignal::new(default_server());
    let owner = LoginFields::default();
    let app_username = RwSignal::new(String::new());

    let revoke = Action::new_local(move |_: &()| {
        let username = app_username.get_untracked().trim().to_string();
        let request = Request::Revoke {
            server: server.get_untracked(),
            owner: owner.get(),
            app_username: username.clone(),
        };
        async move {
            backend::call(request).await.map_err(|x| x.message)?;
            owner.clear();
            app_username.set(String::new());
            Ok(format!(
                "Done. {username} no longer has access to the pastebin."
            ))
        }
    });
    let on_submit = move |event: SubmitEvent| {
        event.prevent_default();
        revoke.dispatch_local(());
    };

    view! {
        <form id="revoke-form" on:submit=on_submit>
            <h1>"Revoke access"</h1>
            <p>
                "Removes the pastebin account from the pastebin. The pastes stay in your main account, and you can share them with another account afterwards."
            </p>
            <LoginFieldset legend="Main account" name="owner" fields=owner />
            <label>
                "Pastebin account to remove "
                <input
                    name="app"
                    autocomplete="off"
                    autocapitalize="none"
                    required
                    bind:value=app_username
                />
            </label>
            <ServerField server />
            <button class="danger" disabled=revoke.pending()>
                "Revoke access"
            </button>
            <ActionStatus action=revoke pending=progress />
        </form>
    }
}
