//! Building blocks that several pages use.

use leptos::prelude::*;
use protocol::Failure;

/// The server that the forms suggest. `scripts/build.sh` can override it with an environment
/// variable. The default is the one behind EteSync accounts. This is public, not a secret.
const DEFAULT_SERVER_URL: &str = match option_env!("ETEBASE_SERVER_URL") {
    Some(url) if !url.is_empty() => url,
    _ => "https://api.etebase.com/partner/etesync/",
};

pub fn default_server() -> String {
    DEFAULT_SERVER_URL.to_string()
}

/// What an action tells the user when it is done: an (optional) message or an error
pub type Outcome = Result<String, String>;

/// Shows how an action is going
#[component]
pub fn ActionStatus<I: Send + Sync + 'static>(
    action: Action<I, Outcome>,
    /// Shown while the action is running
    #[prop(into)]
    pending: Signal<String>,
) -> impl IntoView {
    let text = |role, text: String| (!text.is_empty()).then(|| view! { <p role=role>{text}</p> });
    move || {
        if action.pending().get() {
            return text("status", pending.get());
        }
        match action.value().get() {
            None => None,
            Some(Ok(message)) => text("status", message),
            Some(Err(message)) => text("alert", message),
        }
    }
}

/// Shows something once it is loaded
pub fn when_loaded<T, V>(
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

#[component]
pub fn ServerField(server: RwSignal<String>) -> impl IntoView {
    view! {
        <details>
            <summary>"Server"</summary>
            <label>"Server URL " <input name="server" type="url" required bind:value=server /></label>
        </details>
    }
}
