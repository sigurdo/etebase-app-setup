use leptos::{ev::SubmitEvent, prelude::*};
use shared_protocol::Login;
use shared_ui::components::{default_server, ActionStatus, Outcome, ServerField};

use crate::session::Session;

#[component]
pub fn LoginPage() -> impl IntoView {
    let session = expect_context::<Session>();
    let server = RwSignal::new(default_server());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let remember = RwSignal::new(false);

    let login = Action::new_local(move |_: &()| {
        let login = Login {
            username: username.get_untracked().trim().to_string(),
            password: password.get_untracked(),
        };
        let result = session.login(server.get_untracked(), login, remember.get_untracked());
        async move {
            // Success replaces this page, so there is no message
            Outcome::from(result.await.map(|()| String::new()).map_err(|x| x.message))
        }
    });
    let on_submit = move |event: SubmitEvent| {
        event.prevent_default();
        login.dispatch_local(());
    };

    view! {
        <h1>"Log in"</h1>
        <p>
            "Use the app account that you gave access on the " <a href="../">"setup page"</a>
            ", not your main Etebase account. Pastes are encrypted in your browser: the server never sees your password or your text."
        </p>
        <Show when=move || !session.notice().is_empty()>
            <p role="alert">{move || session.notice()}</p>
        </Show>
        <ActionStatus action=login pending="Deriving your encryption key…" />
        <form id="login-form" on:submit=on_submit>
            <label>
                "Username "
                <input
                    name="username"
                    autocomplete="username"
                    autocapitalize="none"
                    required
                    bind:value=username
                />
            </label>
            <label>
                "Password "
                <input
                    name="password"
                    type="password"
                    autocomplete="current-password"
                    required
                    bind:value=password
                />
            </label>
            <label class="check">
                <input name="remember" type="checkbox" bind:checked=remember />
                " Stay logged in when this tab reloads"
            </label>
            <ServerField server />
            <button class="primary" disabled=login.pending()>
                "Log in"
            </button>
        </form>
    }
}
