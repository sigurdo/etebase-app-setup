//! Stand-in for the `remove_dir_all` crate, which does not compile for `wasm32-unknown-unknown`.
//!
//! etebase only uses it in `fs_cache`, which needs a filesystem and is never called by this app.

pub use std::fs::remove_dir_all;
