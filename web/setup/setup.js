import { $, etebase, run } from "../common.js";
import { defaultServerUrl } from "../config.js";

const shareForm = $("share-form");
const revokeForm = $("revoke-form");

/** Empties a form, and with that the passwords in it */
function clear(form) {
  form.reset();
  form.elements.server.value = defaultServerUrl;
}

clear(shareForm);
clear(revokeForm);

shareForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const { server, owner, ownerPassword, app, appPassword } = shareForm.elements;
  const username = app.value.trim();
  run("Starting…", async () => {
    await etebase("sharePastebin", server.value, owner.value.trim(), ownerPassword.value,
      username, appPassword.value);
    clear(shareForm);
    return `Done. You can now log in to the pastebin as ${username}.`;
  });
  scrollTo(0, 0);
});

revokeForm.addEventListener("submit", (event) => {
  event.preventDefault();
  const { server, owner, ownerPassword, app } = revokeForm.elements;
  const username = app.value.trim();
  run("Starting…", async () => {
    await etebase("revokePastebin", server.value, owner.value.trim(), ownerPassword.value, username);
    clear(revokeForm);
    return `Done. ${username} no longer has access to the pastebin.`;
  });
  scrollTo(0, 0);
});
