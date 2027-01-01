//! The user interface. It runs on the page's main thread, and leaves everything that involves
//! Etebase to the worker (see [`backend`]).

mod backend;
mod components;
mod login;
mod pastes;
mod route;
mod session;
mod setup;

use backend::Progress;
use leptos::{mount::mount_to_body, prelude::*};
use login::LoginPage;
use pastes::{EditPaste, NewPaste, PasteList, ShowPaste};
use route::{use_route, Route};
use session::{Session, State};
use setup::SetupPage;
use wasm_bindgen::prelude::*;

/// Called by `web/main.js`
#[wasm_bindgen]
pub fn start(worker_url: String) {
    console_error_panic_hook::set_once();
    // Both pages load this same code
    let is_setup = document()
        .body()
        .expect("a body")
        .get_attribute("data-page")
        == Some("setup".to_string());
    mount_to_body(move || {
        let progress = Progress::default();
        provide_context(progress);
        backend::start(&worker_url, progress);
        if is_setup {
            view! { <SetupPage /> }.into_any()
        } else {
            view! { <Pastebin /> }.into_any()
        }
    });
}

#[component]
fn Pastebin() -> impl IntoView {
    let session = Session::start();
    provide_context(session);
    let route = use_route();

    view! {
        <header>
            <a class="brand" href="#/">"Etebase Pastebin"</a>
            <Show when=move || session.state() == State::LoggedIn>
                <nav>
                    <a class="button primary" href="#/new">"New paste"</a>
                    <LogoutButton />
                </nav>
            </Show>
        </header>
        <main>
            // Runs again, and thereby replaces the page, whenever the state or the route changes
            {move || match session.state() {
                State::Restoring => view! { <p role="status">"Restoring your session…"</p> }.into_any(),
                State::LoggedOut => view! { <LoginPage /> }.into_any(),
                State::LoggedIn => match route.get() {
                    Route::List => view! { <PasteList /> }.into_any(),
                    Route::New => view! { <NewPaste /> }.into_any(),
                    Route::Show(uid) => view! { <ShowPaste uid /> }.into_any(),
                    Route::Edit(uid) => view! { <EditPaste uid /> }.into_any(),
                },
            }}
        </main>
    }
}

#[component]
fn LogoutButton() -> impl IntoView {
    let session = expect_context::<Session>();
    let logout = Action::new_local(move |_: &()| session.logout());
    view! {
        <button
            type="button"
            disabled=logout.pending()
            on:click=move |_| { logout.dispatch_local(()); }
        >
            "Log out"
        </button>
    }
}
