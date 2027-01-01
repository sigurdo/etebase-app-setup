//! The pages for listing, reading, writing and deleting pastes.

use demo_protocol::{Paste, PasteSummary, Request, Response};
use leptos::{ev::SubmitEvent, html::Input, prelude::*};
use shared_protocol::{Failure, FailureKind};
use shared_ui::components::{ActionStatus, Outcome};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use crate::{route::Route, session::Session};

#[component]
pub fn PasteList() -> impl IntoView {
    let session = expect_context::<Session>();
    let pastes = LocalResource::new(move || async move {
        match session.call(Request::List).await? {
            Response::Pastes(pastes) => Ok(pastes),
            _ => unreachable!("the response matches the request"),
        }
    });

    view! {
        <h1>"Your pastes"</h1>
        {when_loaded(pastes, |pastes: Vec<PasteSummary>| {
            if pastes.is_empty() {
                return view! {
                    <p>
                        "Nothing here yet. " <a href=Route::New.href()>"Create your first paste."</a>
                    </p>
                }
                    .into_any();
            }
            let items = pastes
                .into_iter()
                .map(|paste| {
                    view! {
                        <li>
                            <a href=Route::Show(paste.uid.clone()).href()>{title(&paste)}</a>
                            <span class="muted">{date(&paste)}</span>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul id="paste-list">{items}</ul> }.into_any()
        })}
    }
}

#[component]
pub fn ShowPaste(uid: String) -> impl IntoView {
    when_loaded(load(uid), |paste| view! { <PasteText paste /> })
}

#[component]
pub fn NewPaste() -> impl IntoView {
    view! { <Editor paste=None /> }
}

#[component]
pub fn EditPaste(uid: String) -> impl IntoView {
    when_loaded(load(uid), |paste| view! { <Editor paste=Some(paste) /> })
}

fn load(uid: String) -> LocalResource<Result<Paste, Failure>> {
    let session = expect_context::<Session>();
    LocalResource::new(move || {
        let request = Request::Open { uid: uid.clone() };
        async move {
            match session.call(request).await? {
                Response::Paste(paste) => Ok(paste),
                _ => unreachable!("the response matches the request"),
            }
        }
    })
}

#[component]
fn PasteText(paste: Paste) -> impl IntoView {
    let session = expect_context::<Session>();
    let Paste { summary, text } = paste;
    let uid = summary.uid.clone();

    let delete = Action::new_local(move |_: &()| {
        let request = Request::Delete { uid: uid.clone() };
        async move {
            session.call(request).await.map_err(|x| x.message)?;
            Route::List.navigate();
            Ok(String::new())
        }
    });
    let on_delete = move |_| {
        if window().confirm_with_message("Delete this paste?") == Ok(true) {
            delete.dispatch_local(());
        }
    };

    // One action for both buttons, so that the latest message replaces the previous one
    let copy = Action::new_local(|(text, done): &(String, &'static str)| copy(text.clone(), done));
    let copied_text = text.clone();
    let on_copy_text = move |_| {
        copy.dispatch_local((copied_text.clone(), "Text copied."));
    };
    let on_copy_link = move |_| {
        copy.dispatch_local((location().href().unwrap_or_default(), "Link copied."));
    };

    view! {
        <h1>{title(&summary)}</h1>
        <p class="muted">{date(&summary)}</p>
        <div class="actions">
            <button type="button" on:click=on_copy_text>
                "Copy text"
            </button>
            <button type="button" on:click=on_copy_link>
                "Copy link"
            </button>
            <a class="button" href=Route::Edit(summary.uid.clone()).href()>
                "Edit"
            </a>
            <button type="button" class="danger" disabled=delete.pending() on:click=on_delete>
                "Delete"
            </button>
        </div>
        <ActionStatus action=delete pending="Deleting…" />
        <ActionStatus action=copy pending="" />
        <pre id="paste-text">{text}</pre>
    }
}

/// Creates a paste, or changes the given one
#[component]
fn Editor(paste: Option<Paste>) -> impl IntoView {
    let session = expect_context::<Session>();
    let (uid, old_title, old_text) = match paste {
        Some(paste) => (Some(paste.summary.uid), paste.summary.title, paste.text),
        None => (None, String::new(), String::new()),
    };
    let title = RwSignal::new(old_title);
    let text = RwSignal::new(old_text);

    let heading = if uid.is_some() {
        "Edit paste"
    } else {
        "New paste"
    };
    let cancel = uid.clone().map_or(Route::List, Route::Show).href();

    let save = Action::new_local(move |_: &()| {
        let uid = uid.clone();
        let title = title.get_untracked().trim().to_string();
        let text = text.get_untracked();
        async move {
            let request = match uid.clone() {
                Some(uid) => Request::Update { uid, title, text },
                None => Request::Create { title, text },
            };
            let uid = match session.call(request).await.map_err(explain)? {
                Response::Created(uid) => Some(uid),
                _ => uid,
            };
            uid.map_or(Route::List, Route::Show).navigate();
            Ok(String::new())
        }
    });
    let on_submit = move |event: SubmitEvent| {
        event.prevent_default();
        save.dispatch_local(());
    };

    let title_input = NodeRef::<Input>::new();
    title_input.on_load(|input| {
        let _ = input.focus();
    });

    view! {
        <h1>{heading}</h1>
        <ActionStatus action=save pending="Encrypting and saving…" />
        <form on:submit=on_submit>
            <label>
                "Title "
                <input
                    name="title"
                    autocomplete="off"
                    placeholder="Untitled"
                    node_ref=title_input
                    bind:value=title
                />
            </label>
            <label>
                "Text " <textarea name="text" rows="20" spellcheck="false" required bind:value=text />
            </label>
            <div class="actions">
                <button class="primary" disabled=save.pending()>
                    "Save"
                </button>
                <a class="button" href=cancel>
                    "Cancel"
                </a>
            </div>
        </form>
    }
}

fn explain(failure: Failure) -> String {
    match failure.kind {
        FailureKind::Conflict => "This paste was changed elsewhere in the meantime. Copy your \
             text and reopen the paste to continue."
            .into(),
        _ => failure.message,
    }
}

async fn copy(text: String, done: &str) -> Outcome {
    JsFuture::from(window().navigator().clipboard().write_text(&text))
        .await
        .map(|_| done.to_string())
        .map_err(|_| "The browser did not allow copying.".to_string())
}

fn title(paste: &PasteSummary) -> String {
    if paste.title.is_empty() {
        "Untitled".into()
    } else {
        paste.title.clone()
    }
}

/// In the format and time zone of the user
fn date(paste: &PasteSummary) -> Option<String> {
    let date = js_sys::Date::new(&JsValue::from_f64(paste.mtime? as f64));
    Some(date.to_locale_string("default", &JsValue::UNDEFINED).into())
}

/// Shows something once it is loaded
fn when_loaded<T, V>(
    resource: LocalResource<Result<T, Failure>>,
    view: impl Fn(T) -> V + Send + 'static,
) -> impl IntoView
where
    T: Clone + 'static,
    V: IntoView + 'static,
{
    move || match resource.get() {
        None => view! { <p role="status">"Loading…"</p> }.into_any(),
        Some(Ok(value)) => view(value).into_any(),
        Some(Err(failure)) => view! { <p role="alert">{failure.message}</p> }.into_any(),
    }
}
