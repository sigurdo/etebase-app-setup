//! Talks to the worker of the app, which does everything that involves Etebase.

use std::{cell::RefCell, collections::HashMap};

use futures_channel::oneshot;
use serde_json::Value;
use shared_protocol::{Call, Failure, FailureKind, FromWorker, Request};
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};

struct Backend {
    worker: Worker,
    last_id: u32,
    /// The calls that the worker has not replied to yet, by ID. Only [`call`] knows the types of the responses.
    pending: HashMap<u32, oneshot::Sender<Result<Value, Failure>>>,
}

thread_local! {
    static BACKEND: RefCell<Option<Backend>> = const { RefCell::new(None) };
}

/// Starts the worker. Has to be called once, before [`call`]. `on_progress` gets what the worker
/// says it is doing, which only some requests report.
pub fn start(worker_url: &str, on_progress: impl Fn(String) + 'static) {
    let options = WorkerOptions::new();
    options.set_type(WorkerType::Module);
    let worker =
        Worker::new_with_options(worker_url, &options).expect("browsers support module workers");

    let on_message = Closure::<dyn Fn(MessageEvent)>::new(move |event: MessageEvent| {
        let json = event.data().as_string().expect("the worker sends strings");
        match serde_json::from_str(&json).expect("the worker sends valid messages") {
            FromWorker::Progress(message) => on_progress(message),
            FromWorker::Reply { id, result } => {
                let call = with_backend(|backend| backend.pending.remove(&id));
                if let Some(call) = call {
                    // Fails if nobody is waiting for the result any more, which is fine
                    let _ = call.send(result);
                }
            }
        }
    });
    worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    // The worker lives as long as the page, and so must its callbacks
    on_message.forget();

    // Dropping the senders makes all pending calls fail
    let on_error = Closure::<dyn Fn()>::new(|| with_backend(|backend| backend.pending.clear()));
    worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    on_error.forget();

    BACKEND.set(Some(Backend {
        worker,
        last_id: 0,
        pending: HashMap::new(),
    }));
}

/// Sends a request to the worker and waits for the response
pub async fn call<R: Request>(request: R) -> Result<R::Response, Failure> {
    let (sender, receiver) = oneshot::channel();
    with_backend(|backend| {
        backend.last_id += 1;
        let id = backend.last_id;
        backend.pending.insert(id, sender);
        let json =
            serde_json::to_string(&Call { id, request }).expect("requests can be serialized");
        backend
            .worker
            .post_message(&json.into())
            .expect("strings can be posted");
    });
    let response = receiver.await.unwrap_or_else(|_| {
        Err(Failure {
            kind: FailureKind::Other,
            message: "The app failed. Try reloading the page.".into(),
        })
    })?;
    Ok(serde_json::from_value(response).expect("the worker sends the matching response"))
}

fn with_backend<T>(action: impl FnOnce(&mut Backend) -> T) -> T {
    BACKEND.with_borrow_mut(|backend| action(backend.as_mut().expect("the worker was started")))
}
