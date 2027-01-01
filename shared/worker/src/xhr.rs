//! An etebase HTTP client on top of the browser's `XMLHttpRequest`.
//!
//! etebase-rs is a blocking library, but browsers only offer blocking HTTP as *synchronous* XHR.
//! Binary responses to those are only allowed inside a web worker, so this has to run in one.

use etebase::{
    error::{Error, Result},
    http_custom_client::{ClientImplementation, Response},
};
use js_sys::Uint8Array;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{XmlHttpRequest, XmlHttpRequestResponseType};

pub struct XhrClient;

impl ClientImplementation for XhrClient {
    fn get(&self, url: &str, auth_token: Option<&str>) -> Response {
        request("GET", url, auth_token, None)
    }

    fn post(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> Response {
        request("POST", url, auth_token, Some(body))
    }

    fn put(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> Response {
        request("PUT", url, auth_token, Some(body))
    }

    fn patch(&self, url: &str, auth_token: Option<&str>, body: Vec<u8>) -> Response {
        request("PATCH", url, auth_token, Some(body))
    }

    fn delete(&self, url: &str, auth_token: Option<&str>) -> Response {
        request("DELETE", url, auth_token, None)
    }
}

fn request(method: &str, url: &str, auth_token: Option<&str>, body: Option<Vec<u8>>) -> Response {
    try_request(method, url, auth_token, body).unwrap_or_else(Response::new_err)
}

fn try_request(
    method: &str,
    url: &str,
    auth_token: Option<&str>,
    body: Option<Vec<u8>>,
) -> Result<Response> {
    let setup_error = |err: JsValue| Error::Generic(format!("Invalid request: {}", describe(&err)));

    let xhr = XmlHttpRequest::new().map_err(setup_error)?;
    xhr.open_with_async(method, url, false)
        .map_err(setup_error)?;
    xhr.set_response_type(XmlHttpRequestResponseType::Arraybuffer);
    for (name, value) in [
        ("Content-Type", "application/msgpack"),
        ("Accept", "application/msgpack"),
    ] {
        xhr.set_request_header(name, value).map_err(setup_error)?;
    }
    if let Some(token) = auth_token {
        xhr.set_request_header("Authorization", &format!("Token {token}"))
            .map_err(setup_error)?;
    }

    // Browsers deliberately do not say why a request failed (offline, DNS, CORS, ...).
    xhr.send_with_opt_u8_array(body.as_deref()).map_err(|_| {
        Error::Connection("Could not reach the server. Check the URL and your connection.".into())
    })?;

    let status = xhr.status().map_err(setup_error)?;
    let bytes = match xhr.response() {
        Ok(response) if response.is_object() => Uint8Array::new(&response).to_vec(),
        _ => Vec::new(),
    };
    Ok(Response::new(bytes, status))
}

fn describe(err: &JsValue) -> String {
    err.dyn_ref::<js_sys::Error>()
        .map(|err| String::from(err.message()))
        .unwrap_or_else(|| format!("{err:?}"))
}
