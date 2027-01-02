//! The setup page. It creates a collection for any app and shares it with the account of that app, and
//! can take that access away again.

use leptos::{ev::SubmitEvent, prelude::*};
use setup_protocol::{NewCollection, Request, Response};
use shared_protocol::Login;
use shared_ui::{
    backend,
    components::{default_server, ActionStatus, ServerField},
};

/// What the worker says it is doing
#[derive(Clone, Copy, Default)]
pub struct Progress(pub RwSignal<String>);

#[component]
pub fn SetupPage() -> impl IntoView {
    view! {
        <header>
            <span class="brand">"Etebase app setup"</span>
        </header>
        <main>
            <p>
                "This page gives an app access to one collection in your Etebase account, and nothing else. The app then logs in with a separate account. Use one such account for each app, as apps could otherwise read each other's data."
            </p>
            <p>
                "It asks for the password of your main account, which protects everything in it. Use a private window, or run the page on your own computer as described in the README. Nothing you enter is stored."
            </p>
            <p>
                "To try it out, use the collection type " <code>"etebase-app-setup.pastebin"</code>
                " and then log in to the " <a href="demo/">"pastebin demo"</a> "."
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
            username: trimmed(self.username),
            password: self.password.get_untracked(),
        }
    }

    fn clear(self) {
        self.username.set(String::new());
        self.password.set(String::new());
    }
}

fn trimmed(value: RwSignal<String>) -> String {
    value.get_untracked().trim().to_string()
}

#[component]
fn TypeField(value: RwSignal<String>) -> impl IntoView {
    view! {
        <label>
            "Collection type "
            <input
                name="type"
                autocomplete="off"
                autocapitalize="none"
                spellcheck="false"
                placeholder="yourname.recipes"
                required
                bind:value=value
            />
            <small class="muted">"The app looks for its data by this, so see its documentation."</small>
        </label>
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
    let collection_type = RwSignal::new(String::new());
    let name = RwSignal::new(String::new());

    let share = Action::new_local(move |_: &()| {
        // Read the fields only once, so that the confirmation is for what then gets shared
        let server = server.get_untracked();
        let owner_login = owner.get();
        let app_login = app.get();
        let collection = NewCollection {
            collection_type: trimmed(collection_type),
            name: trimmed(name),
        };
        let username = app_login.username.clone();
        let request = move |confirmed: Option<String>| Request::Share {
            server: server.clone(),
            owner: owner_login.clone(),
            app: app_login.clone(),
            collection: collection.clone(),
            confirmed,
        };
        async move {
            let mut confirmed = None;
            // Asks again if there suddenly is another collection
            while let Response::NeedsConfirmation { uid, name } =
                backend::call(request(confirmed.take()))
                    .await
                    .map_err(|x| x.message)?
            {
                let question = format!(
                    "Your main account already has a collection of this type, named \"{name}\". Give {username} access to it and everything in it?"
                );
                if window().confirm_with_message(&question) != Ok(true) {
                    return Ok("Nothing was shared.".into());
                }
                confirmed = Some(uid);
            }
            owner.clear();
            app.clear();
            collection_type.set(String::new());
            name.set(String::new());
            Ok(format!(
                "Done. You can now log in to the app as {username}."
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
                "Creates a collection in your main account and gives the app account access to it."
            </p>
            <TypeField value=collection_type />
            <label>
                "Collection name "
                <input
                    name="name"
                    autocomplete="off"
                    placeholder="Recipes"
                    required
                    bind:value=name
                />
            </label>
            <LoginFieldset legend="Main account" name="owner" fields=owner />
            <LoginFieldset legend="App account" name="app" fields=app />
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
    let collection_type = RwSignal::new(String::new());

    let revoke = Action::new_local(move |_: &()| {
        let username = trimmed(app_username);
        let request = Request::Revoke {
            server: server.get_untracked(),
            owner: owner.get(),
            app_username: username.clone(),
            collection_type: trimmed(collection_type),
        };
        async move {
            backend::call(request).await.map_err(|x| x.message)?;
            owner.clear();
            app_username.set(String::new());
            collection_type.set(String::new());
            Ok(format!(
                "Done. {username} no longer has access to the collection."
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
                "Removes an app account from a collection. The data stays in your main account, and you can share it with another account afterwards."
            </p>
            <TypeField value=collection_type />
            <LoginFieldset legend="Main account" name="owner" fields=owner />
            <label>
                "App account to remove "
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
