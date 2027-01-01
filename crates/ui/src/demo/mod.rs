//! The demo: a pastebin that keeps its data in a collection from the setup page.

mod login;
mod pastes;
mod route;
mod session;

use leptos::prelude::*;
use login::LoginPage;
use pastes::{EditPaste, NewPaste, PasteList, ShowPaste};
use route::{use_route, Route};
use session::{Session, State};

#[component]
pub fn DemoPage() -> impl IntoView {
    let session = Session::start();
    provide_context(session);
    let route = use_route();

    view! {
        <header>
            <a class="brand" href="#/">"Pastebin demo"</a>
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
