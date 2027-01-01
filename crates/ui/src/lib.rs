//! The user interface. It runs on the page's main thread, and leaves everything that involves
//! Etebase to the worker (see [`backend`]).

mod backend;
mod components;
mod demo;
mod setup;

use backend::Progress;
use demo::DemoPage;
use leptos::{mount::mount_to_body, prelude::*};
use setup::SetupPage;
use wasm_bindgen::prelude::*;

/// Called by `web/main.js`
#[wasm_bindgen]
pub fn start(worker_url: String) {
    console_error_panic_hook::set_once();
    // Both pages load this same code
    let page = document()
        .body()
        .expect("a body")
        .get_attribute("data-page");
    mount_to_body(move || {
        let progress = Progress::default();
        provide_context(progress);
        backend::start(&worker_url, progress);
        match page.as_deref() {
            Some("demo") => view! { <DemoPage /> }.into_any(),
            _ => view! { <SetupPage /> }.into_any(),
        }
    });
}
