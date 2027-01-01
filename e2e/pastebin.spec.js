// Runs the built site in dist/ against a real Etebase server, see playwright.config.js.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";

const SERVER = "http://localhost:3735/";
const OWNER_PASSWORD = "correct horse battery staple";
const APP_PASSWORD = "a different password";
const TYPE = "test-etebase-rs.pastebin";

/**
 * Creates accounts on the server, without going through Etebase's signup. Like accounts from a
 * dashboard, they get their keys at the first login.
 */
function createUsers(...names) {
  const usernames = names.map((name) => `${name}-${randomUUID().slice(0, 8)}`);
  execFileSync(".venv/bin/python", ["manage.py", "shell", "-c", `
import json, os
from django.contrib.auth import get_user_model
for name in json.loads(os.environ["USERNAMES"]):
    get_user_model().objects.create_user(name, name + "@example.com")
`], { cwd: ".etebase-server", env: { ...process.env, USERNAMES: JSON.stringify(usernames) } });
  return usernames;
}

async function fillSetup(form, fields) {
  await form.getByText("Server", { exact: true }).click();
  await form.getByLabel("Server URL").fill(SERVER);
  for (const [name, value] of Object.entries(fields)) await form.locator(`[name=${name}]`).fill(value);
}

/** Fills in and submits "Create and share". `fields` overrides the values of its fields. */
async function share(page, owner, app, fields = {}) {
  await page.goto("setup/");
  await fillSetup(page.locator("#share-form"), {
    type: TYPE, name: "Pastebin", owner, ownerPassword: OWNER_PASSWORD, app, appPassword: APP_PASSWORD, ...fields,
  });
  await page.getByRole("button", { name: "Create and share" }).click();
}

async function revoke(page, owner, app, type = TYPE) {
  await page.goto("setup/");
  await fillSetup(page.locator("#revoke-form"), { type, owner, ownerPassword: OWNER_PASSWORD, app });
  await page.getByRole("button", { name: "Revoke access" }).click();
}

/** Accepts all following dialogs. Returns the list that their messages get added to. */
function acceptDialogs(page) {
  const messages = [];
  page.on("dialog", (dialog) => {
    messages.push(dialog.message());
    return dialog.accept();
  });
  return messages;
}

const expectDone = (page) => expect(page.getByRole("status")).toContainText("Done.", { timeout: 15_000 });

async function login(page, username, { password = APP_PASSWORD, url = "./", remember = false } = {}) {
  await page.goto(url);
  await page.getByText("Server", { exact: true }).click();
  await page.getByLabel("Server URL").fill(SERVER);
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password").fill(password);
  if (remember) await page.getByLabel("Stay logged in").check();
  await page.getByRole("button", { name: "Log in" }).click();
}

const expectList = (page) => expect(page.getByRole("heading", { name: "Your pastes" })).toBeVisible();

/** Sets up a pastebin and logs in to it. Returns the usernames. */
async function start(page, options) {
  const [owner, app] = createUsers("owner", "app");
  await share(page, owner, app);
  await expectDone(page);
  await login(page, app, options);
  await expectList(page);
  return { owner, app };
}

async function createPaste(page, title, text) {
  await page.getByRole("link", { name: "New paste" }).click();
  await page.getByLabel("Title").fill(title);
  await page.getByLabel("Text", { exact: true }).fill(text);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
}

test("pastes can be created, edited and deleted, and survive a new login", async ({ page }) => {
  const text = "<b>not markup</b>\n\tæøå 🦀\n";
  const { app } = await start(page);
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  await createPaste(page, "First", text);
  expect(await page.locator("#paste-text").textContent()).toBe(text);

  // Nothing is stored by default, so a reload logs out. The link still works afterwards.
  const link = page.url();
  await page.reload();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  await login(page, app, { url: link });
  await expect(page.getByRole("heading", { name: "First" })).toBeVisible();
  expect(await page.locator("#paste-text").textContent()).toBe(text);

  await page.getByRole("link", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("Second");
  await page.getByLabel("Text", { exact: true }).fill("changed");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: "Second" })).toBeVisible();
  await expect(page.locator("#paste-text")).toHaveText("changed");

  acceptDialogs(page);
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
});

test("large pastes round-trip", async ({ page }) => {
  // Large enough for etebase to split it into several chunks
  const numbers = (row) => Array.from({ length: 1000 }, (_, i) => row * 7919 + i * i).join(" ");
  const text = Array.from({ length: 100 }, (_, row) => numbers(row)).join("\n");
  await start(page);
  await createPaste(page, "Large", text);
  await page.getByRole("link", { name: "Etebase Pastebin" }).click();
  await page.getByRole("link", { name: "Large" }).click();
  await expect(page.getByRole("heading", { name: "Large" })).toBeVisible();
  expect((await page.locator("#paste-text").textContent()) === text).toBe(true);
});

test("the list spans several server pages", async ({ page }) => {
  let listRequests = 0;
  await page.context().route(/\/item\/\?/, (route) => {
    listRequests++;
    return route.continue({ url: route.request().url().replace("limit=50", "limit=2") });
  });
  await start(page);
  for (const title of ["One", "Two", "Three"]) await createPaste(page, title, "x");
  listRequests = 0;
  await page.getByRole("link", { name: "Etebase Pastebin" }).click();
  await expect(page.locator("#paste-list a")).toHaveText(["Three", "Two", "One"]);
  expect(listRequests).toBe(2);
});

test("the plaintext never reaches the server", async ({ page }) => {
  const requests = [];
  page.context().on("request", (request) => {
    if (request.url().startsWith(SERVER)) requests.push(request.postDataBuffer()?.toString("latin1") ?? "");
  });
  await start(page);
  await createPaste(page, "MARKER-TITLE", "MARKER-TEXT");
  expect(requests.length).toBeGreaterThan(2);
  expect(requests.some((body) => body.includes("chunks"))).toBe(true);
  for (const body of requests) {
    expect(body).not.toContain("MARKER");
    expect(body).not.toContain(OWNER_PASSWORD);
    expect(body).not.toContain(APP_PASSWORD);
  }
});

test("staying logged in lasts until logout", async ({ page }) => {
  await start(page, { remember: true });
  await page.reload();
  await expect(page.getByRole("heading", { name: "Your pastes" })).toBeVisible();
  await page.getByRole("button", { name: "Log out" }).click();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  expect(await page.evaluate(() => sessionStorage.length)).toBe(0);
  await page.reload();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
});

test("login errors are shown", async ({ page }) => {
  const [user] = createUsers("user");
  const error = page.getByRole("alert");
  await login(page, user);
  await expect(error).toContainText("This account has no access to a pastebin.");

  await login(page, user, { password: "wrong password" });
  await expect(error).toHaveText("Wrong password for user.");

  await page.getByLabel("Server URL").fill("http://localhost:1/");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(error).toContainText("Could not reach the server.");
});

test("edits of an outdated paste are rejected", async ({ page, browser }) => {
  const { app } = await start(page);
  await createPaste(page, "Original", "text");
  await page.getByRole("link", { name: "Edit" }).click();
  await expect(page.getByRole("heading", { name: "Edit paste" })).toBeVisible();

  const other = await (await browser.newContext()).newPage();
  await login(other, app);
  await other.getByRole("link", { name: "Original" }).click();
  await other.getByRole("link", { name: "Edit" }).click();
  await other.getByLabel("Title").fill("Theirs");
  await other.getByRole("button", { name: "Save" }).click();
  await expect(other.getByRole("heading", { name: "Theirs" })).toBeVisible();

  // Retrying must not overwrite the other change either
  for (let i = 0; i < 2; i++) {
    await page.getByLabel("Title").fill(`Mine ${i}`);
    await page.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("alert")).toContainText("changed elsewhere");
  }
  await page.getByRole("link", { name: "Cancel" }).click();
  await expect(page.getByRole("heading", { name: "Theirs" })).toBeVisible();
});

test("revoking locks an account out, and the pastes can be shared again", async ({ page, browser }) => {
  test.slow();
  const { owner, app } = await start(page, { remember: true });
  await createPaste(page, "Kept", "text");

  const setup = await (await browser.newContext()).newPage();
  await revoke(setup, owner, "somebody-else");
  await expect(setup.getByRole("alert")).toContainText(`These accounts do: ${app}`);
  await revoke(setup, owner, app);
  await expectDone(setup);
  expect(await setup.evaluate(() => sessionStorage.length + localStorage.length)).toBe(0);
  await expect(setup.locator("#revoke-form [name=ownerPassword]")).toHaveValue("");

  // Neither the running session nor a new one has access any more
  await page.getByRole("link", { name: "Etebase Pastebin" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  await page.reload();
  await expect(page.getByRole("alert")).toContainText("This account has no access to a pastebin.");

  const [next] = createUsers("next");
  const questions = acceptDialogs(setup);
  await share(setup, owner, next);
  await expectDone(setup);
  expect(questions).toEqual([expect.stringContaining(`named "Pastebin". Give ${next} access`)]);
  await login(setup, next);
  await setup.getByRole("link", { name: "Kept" }).click();
  await expect(setup.locator("#paste-text")).toHaveText("text");
});

test("sharing can be repeated after an interruption", async ({ page }) => {
  test.slow();
  const [owner, app] = createUsers("owner", "app");
  await page.context().route(/\/accept\//, (route) => route.abort());
  await share(page, owner, app);
  await expect(page.getByRole("alert")).toContainText("Could not reach the server.", { timeout: 15_000 });
  await page.context().unroute(/\/accept\//);
  acceptDialogs(page);
  for (let i = 0; i < 2; i++) {
    await share(page, owner, app);
    await expectDone(page);
  }
  await login(page, app);
  await expectList(page);
  // The access test cleans up after itself
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
});

test("sharing explains what went wrong", async ({ page }) => {
  test.slow();
  const [owner, app] = createUsers("owner", "app");
  const error = page.getByRole("alert");
  await share(page, owner, app);
  await expectDone(page);

  await share(page, owner, app, { ownerPassword: "wrong password" });
  await expect(error).toHaveText(`${owner}: Wrong password for user.`, { timeout: 15_000 });

  await share(page, owner, owner, { appPassword: OWNER_PASSWORD });
  await expect(error).toContainText("must be different accounts", { timeout: 15_000 });

  acceptDialogs(page);
  // As if the server did not let this kind of account write
  await page.context().route(/\/item\/batch\//, (route) => (route.request().method() === "POST"
    ? route.fulfill({ status: 403, headers: { "Access-Control-Allow-Origin": "*" } })
    : route.continue()));
  await share(page, owner, app);
  await expect(error).toContainText("not allowed to write", { timeout: 15_000 });
});

test("other apps get their own collections", async ({ page }) => {
  test.slow();
  const [owner, app, other] = createUsers("owner", "app", "other");
  await share(page, owner, app);
  await expectDone(page);
  await share(page, owner, other, { type: "somebody.recipes", name: "Recipes" });
  await expectDone(page);

  // The account of the other app has no access to the pastebin
  await login(page, other);
  await expect(page.getByRole("alert")).toContainText("This account has no access to a pastebin.");

  // Revoking is limited to the given type
  await revoke(page, owner, app, "somebody.recipes");
  await expect(page.getByRole("alert")).toContainText(`These accounts do: ${other}`);
  await revoke(page, owner, other, "somebody.recipes");
  await expectDone(page);
  await login(page, app);
  await expectList(page);
});

test("existing data is not shared by accident", async ({ page }) => {
  test.slow();
  const [owner, app, other] = createUsers("owner", "app", "other");
  await share(page, owner, app, { type: "Etebase.vevent" });
  await expect(page.getByRole("alert")).toContainText("are for calendars");

  await share(page, owner, app);
  await expectDone(page);
  page.on("dialog", (dialog) => dialog.dismiss());
  await share(page, owner, other);
  await expect(page.getByRole("status")).toHaveText("Nothing was shared.", { timeout: 15_000 });
  await login(page, other);
  await expect(page.getByRole("alert")).toContainText("This account has no access to a pastebin.");
});
