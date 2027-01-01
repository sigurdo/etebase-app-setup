// Shared by the pastebin and the setup page.

export const $ = (id) => document.getElementById(id);

// --- Worker ---

const worker = new Worker(new URL("worker.js", import.meta.url), { type: "module" });
const pendingCalls = new Map();
let lastCallId = 0;

worker.addEventListener("message", ({ data: { id, result, error, progress } }) => {
  if (progress) {
    setMessage("status", progress);
    return;
  }
  const { resolve, reject } = pendingCalls.get(id);
  pendingCalls.delete(id);
  if (error) {
    reject(Object.assign(new Error(error.message), { name: error.name }));
  } else {
    resolve(result);
  }
});
worker.addEventListener("error", () => {
  for (const { reject } of pendingCalls.values()) {
    reject(new Error("The app failed to load. Try reloading the page."));
  }
  pendingCalls.clear();
});

/** Calls a method of worker.js */
export function etebase(method, ...args) {
  return new Promise((resolve, reject) => {
    const id = ++lastCallId;
    pendingCalls.set(id, { resolve, reject });
    worker.postMessage({ id, method, args });
  });
}

// --- Messages ---

/** Sets or hides the "status" or "error" message */
export function setMessage(id, text) {
  $(id).textContent = text;
  $(id).hidden = !text;
}

const showError = (err) => setMessage("error", err.message);

/**
 * Runs an action with all buttons disabled, and reports its progress and errors. If the action
 * returns a message, that is shown when it is done.
 */
export async function run(status, action, onError = showError) {
  const buttons = [...document.querySelectorAll("button:enabled")];
  buttons.forEach((button) => (button.disabled = true));
  setMessage("error", "");
  setMessage("status", status);
  let done = "";
  try {
    done = (await action()) ?? "";
  } catch (err) {
    onError(err);
  } finally {
    buttons.forEach((button) => (button.disabled = false));
    setMessage("status", done);
  }
}
