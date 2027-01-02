import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { expect } from "@playwright/test";

export const SERVER = "http://localhost:3735/";
export const OWNER_PASSWORD = "correct horse battery staple";
export const APP_PASSWORD = "a different password";
export const TYPE = "etebase-app-setup.pastebin";

/** Runs Python code on the server, with `args` as a variable */
function runOnServer(code, args) {
  execFileSync(".venv/bin/python", ["manage.py", "shell", "-c", `
import json, os
args = json.loads(os.environ["ARGS"])
${code}
`], { cwd: ".etebase-server", env: { ...process.env, ARGS: JSON.stringify(args) } });
}

/**
 * Creates accounts on the server, without going through Etebase's signup. Like accounts from a
 * dashboard, they get their keys at the first login.
 */
export function createUsers(...names) {
  const usernames = names.map((name) => `${name}-${randomUUID().slice(0, 8)}`);
  runOnServer(`
from django.contrib.auth import get_user_model
for name in args:
    get_user_model().objects.create_user(name, name + "@example.com")
`, usernames);
  return usernames;
}

/** Hides the collection that a user created as number `index` from them, or shows it again */
export function setMembership(username, index, visible) {
  runOnServer(`
from django.contrib.auth import get_user_model
from etebase_server.django.models import Collection, CollectionMember
username, index, visible = args
user = get_user_model().objects.get(username=username)
collection = Collection.objects.filter(owner=user).order_by("id")[index]
# Access level 1: the owner
CollectionMember.objects.filter(collection=collection, accessLevel=1).update(user=user if visible else None)
`, [username, index, visible]);
}

async function fillSetup(form, fields) {
  await form.getByText("Server", { exact: true }).click();
  await form.getByLabel("Server URL").fill(SERVER);
  for (const [name, value] of Object.entries(fields)) await form.locator(`[name=${name}]`).fill(value);
}

/** Fills in and submits "Create and share". `fields` overrides the values of its fields. */
export async function share(page, owner, app, fields = {}) {
  await page.goto("./");
  await fillSetup(page.locator("#share-form"), {
    type: TYPE, name: "Pastebin", owner, ownerPassword: OWNER_PASSWORD, app, appPassword: APP_PASSWORD, ...fields,
  });
  await page.getByRole("button", { name: "Create and share" }).click();
}

export async function revoke(page, owner, app, type = TYPE) {
  await page.goto("./");
  await fillSetup(page.locator("#revoke-form"), { type, owner, ownerPassword: OWNER_PASSWORD, app });
  await page.getByRole("button", { name: "Revoke access" }).click();
}

/** Accepts all following dialogs. Returns the list that their messages get added to. */
export function acceptDialogs(page) {
  const messages = [];
  page.on("dialog", (dialog) => {
    messages.push(dialog.message());
    return dialog.accept();
  });
  return messages;
}

export const expectDone = (page) => expect(page.getByRole("status")).toContainText("Done.", { timeout: 15_000 });

export async function login(page, username, { password = APP_PASSWORD, url = "demo/", remember = false } = {}) {
  await page.goto(url);
  await page.getByText("Server", { exact: true }).click();
  await page.getByLabel("Server URL").fill(SERVER);
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  if (remember) await page.getByLabel("Stay logged in").check();
  await page.getByRole("button", { name: "Log in" }).click();
}

export const expectList = (page) => expect(page.getByRole("heading", { name: "Your pastes" })).toBeVisible();

/** Sets up a pastebin and logs in to it. Returns the usernames. */
export async function start(page, options) {
  const [owner, app] = createUsers("owner", "app");
  await share(page, owner, app);
  await expectDone(page);
  await login(page, app, options);
  await expectList(page);
  return { owner, app };
}

export async function createPaste(page, title, text) {
  await page.getByRole("link", { name: "New paste" }).click();
  await page.getByLabel("Title").fill(title);
  await page.getByLabel("Text", { exact: true }).fill(text);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
}
