// Loads the worker (setup/worker or demo/worker). Messages can arrive before that is done, so they wait for it.
import init, { handle } from "./pkg/worker.js";

const ready = init();

addEventListener("message", async ({ data }) => {
  try {
    await ready;
    handle(data);
  } catch (err) {
    reportError(err); // Triggers the worker's error event in the page
  }
});
