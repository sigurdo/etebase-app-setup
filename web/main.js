// Loads the user interface (crates/ui). Everything else is in Rust.
import init, { start } from "./pkg/ui.js";

await init();
start(new URL("worker.js", import.meta.url).href);
