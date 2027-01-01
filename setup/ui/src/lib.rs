//! The user interface of the setup page. It runs on the page's main thread, and leaves everything that
//! involves Etebase to the worker.

mod page;

use leptos::{mount::mount_to_body, prelude::*};
use page::{Progress, SetupPage};
use shared_ui::backend;
use wasm_bindgen::prelude::*;

/// Called by `main.js`
#[wasm_bindgen]
pub fn start(worker_url: String) {
    console_error_panic_hook::set_once();
    mount_to_body(move || {
        let progress = Progress::default();
        provide_context(progress);
        backend::start(&worker_url, move |message| progress.0.set(message));
        view! { <SetupPage /> }
    });
}
