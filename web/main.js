import { defaultServerUrl } from "./config.js";

// sessionStorage, as it is gone when the tab closes. The saved session contains the account's
// encryption keys, and all GitHub Pages sites of one GitHub user share their storage.
const SESSION_KEY = "etebase-pastebin.session";

const $ = (id) => document.getElementById(id);
const loginForm = $("login-form");
const editForm = $("edit-form");
const shareForm = $("share-form");

let loggedIn = false;
let currentPaste = null;
/** The user whose fingerprint is being confirmed: { username, fingerprint } */
let shareTarget = null;

// --- Worker ---

const worker = new Worker("worker.js", { type: "module" });
const pendingCalls = new Map();
let lastCallId = 0;

worker.addEventListener("message", ({ data: { id, result, error } }) => {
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
function etebase(method, ...args) {
  return new Promise((resolve, reject) => {
    const id = ++lastCallId;
    pendingCalls.set(id, { resolve, reject });
    worker.postMessage({ id, method, args });
  });
}

// --- Helpers ---

function setMessage(id, text) {
  $(id).textContent = text;
  $(id).hidden = !text;
}

function showView(name) {
  for (const view of document.querySelectorAll("main > section")) {
    view.hidden = view.id !== `view-${name}`;
  }
  $("nav").hidden = !loggedIn;
}

/** Runs an action with all buttons disabled, and reports its progress and errors */
async function run(status, action) {
  const buttons = [...document.querySelectorAll("button:enabled")];
  buttons.forEach((button) => (button.disabled = true));
  setMessage("error", "");
  setMessage("status", status);
  let done = "";
  try {
    done = (await action()) ?? "";
  } catch (err) {
    reportError(err);
  } finally {
    buttons.forEach((button) => (button.disabled = false));
    setMessage("status", done);
  }
}

function reportError(err) {
  // While logged in this means that the token is no longer valid, not that the password is wrong
  if (err.name === "Unauthorized" && loggedIn) {
    endSession();
    setMessage("error", "Your session has expired. Please log in again.");
  } else if (err.name === "Conflict" && !$("view-edit").hidden) {
    setMessage("error", "This paste was changed elsewhere in the meantime. Copy your text and reopen the paste to continue.");
  } else {
    setMessage("error", err.message);
  }
}

function endSession() {
  loggedIn = false;
  currentPaste = null;
  sessionStorage.removeItem(SESSION_KEY);
  // Do not leave decrypted text behind in the page
  $("paste-text").textContent = "";
  $("paste-list").replaceChildren();
  editForm.reset();
  showView("login");
}

function element(tag, properties, ...children) {
  const node = Object.assign(document.createElement(tag), properties);
  node.append(...children);
  return node;
}

const titleOf = (paste) => paste.title || "Untitled";
const dateOf = (paste) => (paste.mtime ? new Date(paste.mtime).toLocaleString() : "");

// --- Routes: #/, #/new, #/p/<uid>, #/p/<uid>/edit ---

let routeCount = 0;

async function route() {
  if (!loggedIn) {
    showView("login");
    return;
  }
  const count = ++routeCount;
  const isCurrent = () => loggedIn && count === routeCount;
  const [, page, uid, action] = location.hash.split("/");
  await run("Loading…", async () => {
    showView(null);
    if (page === "new") {
      showEditor(null);
    } else if (page === "p" && uid) {
      const paste = await etebase("open", uid);
      if (!isCurrent()) return;
      currentPaste = paste;
      if (action === "edit") showEditor(paste);
      else showPaste(paste);
    } else {
      const pastes = await etebase("list");
      const invitations = await etebase("invitations");
      const fingerprint = await etebase("ownFingerprint");
      if (!isCurrent()) return;
      showList(pastes, invitations, fingerprint);
    }
  });
}

function navigate(hash) {
  if (location.hash === hash) return route();
  location.hash = hash; // triggers route()
}

function showList(pastes, invitations, fingerprint) {
  $("paste-list").replaceChildren(...pastes.map((paste) => element("li", {},
    element("a", { href: `#/p/${paste.uid}` }, titleOf(paste)),
    element("span", { className: "muted" },
      [paste.access !== "admin" && "Shared with you", dateOf(paste)].filter(Boolean).join(" · ")),
  )));
  $("empty").hidden = pastes.length > 0;
  $("invitation-list").replaceChildren(...invitations.map(invitationItem));
  $("invitations").hidden = invitations.length === 0;
  $("own-fingerprint").textContent = fingerprint;
  showView("list");
}

function invitationItem({ uid, sender, fingerprint }) {
  const answer = (label, accept) => element("button", {
    type: "button",
    onclick: () => run("Answering…", async () => {
      await etebase("answerInvitation", uid, accept);
      navigate("#/");
    }),
  }, label);
  return element("li", {},
    element("strong", {}, sender ?? "Unknown user"),
    element("pre", { className: "fingerprint" }, fingerprint),
    element("div", { className: "actions" }, answer("Accept", true), answer("Reject", false)),
  );
}

function showPaste(paste) {
  const own = paste.access === "admin";
  $("paste-title").textContent = titleOf(paste);
  $("paste-info").textContent = [!own && "Shared with you", dateOf(paste)].filter(Boolean).join(" · ");
  $("paste-text").textContent = paste.text;
  $("edit").href = `#/p/${paste.uid}/edit`;
  $("edit").hidden = paste.access === "read";
  $("remove").textContent = own ? "Delete" : "Remove from my pastes";
  shareForm.hidden = !own;
  shareForm.reset();
  setShareTarget(null);
  showView("paste");
}

function showEditor(paste) {
  $("edit-heading").textContent = paste ? "Edit paste" : "New paste";
  $("edit-cancel").href = paste ? `#/p/${paste.uid}` : "#/";
  editForm.elements.title.value = paste?.title ?? "";
  editForm.elements.text.value = paste?.text ?? "";
  currentPaste = paste;
  showView("edit");
  editForm.elements[paste ? "text" : "title"].focus();
}

function setShareTarget(target) {
  shareTarget = target;
  $("share-confirm").hidden = !target;
  $("share-fingerprint").textContent = target?.fingerprint ?? "";
  $("share-button").textContent = target ? "Fingerprint matches, share" : "Continue";
}

// --- Actions ---

loginForm.elements.server.value = defaultServerUrl;

loginForm.elements.create.addEventListener("change", ({ target }) => {
  $("email-field").hidden = !target.checked;
  loginForm.elements.email.required = target.checked;
  loginForm.elements.password.autocomplete = target.checked ? "new-password" : "current-password";
  loginForm.querySelector("button").textContent = target.checked ? "Create account" : "Log in";
});

loginForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const { server, username, email, password, create, remember } = loginForm.elements;
  await run("Deriving your encryption key…", async () => {
    if (create.checked) {
      await etebase("signup", server.value, username.value, email.value, password.value);
    } else {
      await etebase("login", server.value, username.value, password.value);
    }
    password.value = "";
    if (remember.checked) sessionStorage.setItem(SESSION_KEY, await etebase("save"));
    loggedIn = true;
  });
  if (loggedIn) await route();
});

$("logout").addEventListener("click", () => run("Logging out…", async () => {
  try {
    await etebase("logout");
  } finally {
    endSession();
    history.replaceState(null, "", "#/");
  }
}));

editForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const title = editForm.elements.title.value.trim();
  const text = editForm.elements.text.value;
  run("Encrypting and saving…", async () => {
    let uid = currentPaste?.uid;
    if (uid) await etebase("update", uid, title, text);
    else uid = await etebase("create", title, text);
    navigate(`#/p/${uid}`);
  });
});

$("remove").addEventListener("click", () => {
  const { uid, access } = currentPaste;
  const question = access === "admin"
    ? "Delete this paste for everyone?"
    : "Remove this paste from your account?";
  if (!confirm(question)) return;
  run("Removing…", async () => {
    await etebase("remove", uid);
    navigate("#/");
  });
});

$("copy-text").addEventListener("click", () => run("", async () => {
  await navigator.clipboard.writeText(currentPaste.text);
  return "Text copied.";
}));

$("copy-link").addEventListener("click", () => run("", async () => {
  await navigator.clipboard.writeText(location.href);
  return "Link copied.";
}));

// A confirmation only counts for the user it was shown for
shareForm.elements.username.addEventListener("input", () => setShareTarget(null));

shareForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const username = shareForm.elements.username.value.trim();
  run(shareTarget ? "Sharing…" : "Looking up the user…", async () => {
    if (!shareTarget) {
      setShareTarget({ username, fingerprint: await etebase("userFingerprint", username) });
      return;
    }
    await etebase("share", currentPaste.uid, username, shareTarget.fingerprint);
    shareForm.reset();
    setShareTarget(null);
    return `Invited ${username}.`;
  });
});

window.addEventListener("hashchange", route);

// --- Start ---

const savedSession = sessionStorage.getItem(SESSION_KEY);
if (savedSession) {
  await run("Restoring your session…", async () => {
    try {
      await etebase("restore", savedSession);
      loggedIn = true;
    } catch (err) {
      sessionStorage.removeItem(SESSION_KEY);
      throw err;
    }
  });
}
await route();
