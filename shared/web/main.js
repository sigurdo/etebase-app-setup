// Loads the user interface (setup/ui or demo/ui, as each app gets its own copy of this). Everything else is in Rust.
import init, { start } from "./pkg/ui.js";

await init();
start(new URL("worker.js", import.meta.url).href);
