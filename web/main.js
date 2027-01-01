import { $, etebase, run as runAction, setMessage } from "./common.js";
import { defaultServerUrl } from "./config.js";

// sessionStorage, as it is gone when the tab closes. The saved session contains the account's
// encryption keys, and all GitHub Pages sites of one GitHub user share their storage.
const SESSION_KEY = "etebase-pastebin.session";

const loginForm = $("login-form");
const editForm = $("edit-form");

let loggedIn = false;
let currentPaste = null;

// --- Helpers ---

function showView(name) {
  for (const view of document.querySelectorAll("main > section")) {
    view.hidden = view.id !== `view-${name}`;
  }
  $("nav").hidden = !loggedIn;
}

const run = (status, action) => runAction(status, action, reportError);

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
      if (!isCurrent()) return;
      showList(pastes);
    }
  });
}

function navigate(hash) {
  if (location.hash === hash) return route();
  location.hash = hash; // triggers route()
}

function showList(pastes) {
  $("paste-list").replaceChildren(...pastes.map((paste) => element("li", {},
    element("a", { href: `#/p/${paste.uid}` }, titleOf(paste)),
    element("span", { className: "muted" }, dateOf(paste)),
  )));
  $("empty").hidden = pastes.length > 0;
  showView("list");
}

function showPaste(paste) {
  $("paste-title").textContent = titleOf(paste);
  $("paste-info").textContent = dateOf(paste);
  $("paste-text").textContent = paste.text;
  $("edit").href = `#/p/${paste.uid}/edit`;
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

// --- Actions ---

loginForm.elements.server.value = defaultServerUrl;

loginForm.addEventListener("submit", async (event) => {
  event.preventDefault();
  const { server, username, password, remember } = loginForm.elements;
  await run("Deriving your encryption key…", async () => {
    await etebase("login", server.value, username.value, password.value);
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
  if (!confirm("Delete this paste?")) return;
  run("Deleting…", async () => {
    await etebase("remove", currentPaste.uid);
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

window.addEventListener("hashchange", route);

// --- Start ---

const savedSession = sessionStorage.getItem(SESSION_KEY);
if (savedSession) {
  await run("Restoring your session…", async () => {
    try {
      await etebase("restore", savedSession);
      loggedIn = true;
    } catch (err) {
      // Keep it if only the connection failed, so that reloading can try again
      if (err.name !== "Connection") sessionStorage.removeItem(SESSION_KEY);
      throw err;
    }
  });
}
await route();
