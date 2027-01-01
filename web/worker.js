// Runs etebase-rs. It has to live in a worker: it blocks on key derivation and on HTTP requests.
import init, { revokePastebin, Session, sharePastebin } from "./pkg/etebase_pastebin.js";

const ready = init();
let session = null;

const startSession = (start) => (...args) => {
  session = start(...args);
};
const call = (method) => (...args) => session[method](...args);
const callJson = (method) => (...args) => JSON.parse(session[method](...args));
const reportProgress = (progress) => postMessage({ progress });

const methods = {
  login: startSession(Session.login),
  restore: startSession(Session.restore),
  save: call("save"),
  logout: call("logout"),
  list: callJson("list"),
  open: callJson("open"),
  create: call("create"),
  update: call("update"),
  remove: call("remove"),
  sharePastebin: (...args) => sharePastebin(...args, reportProgress),
  revokePastebin: (...args) => revokePastebin(...args, reportProgress),
};

addEventListener("message", async ({ data: { id, method, args } }) => {
  try {
    await ready;
    postMessage({ id, result: methods[method](...args) });
  } catch (err) {
    postMessage({ id, error: { name: err.name, message: err.message } });
  }
});
