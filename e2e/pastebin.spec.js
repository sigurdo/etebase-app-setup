// Runs the built site in dist/ against a real Etebase server, see playwright.config.js.
import { randomUUID } from "node:crypto";
import { expect, test } from "@playwright/test";

const SERVER = "http://localhost:3735/";
const PASSWORD = "correct horse battery staple";

const newUsername = (name) => `${name}-${randomUUID().slice(0, 8)}`;

async function fillLogin(page, username, { password = PASSWORD, url = "./" } = {}) {
  await page.goto(url);
  await page.getByText("Server", { exact: true }).click();
  await page.getByLabel("Server URL").fill(SERVER);
  await page.getByRole("textbox", { name: "Username" }).fill(username);
  await page.getByLabel("Password").fill(password);
}

async function signup(page, username, { remember = false } = {}) {
  await fillLogin(page, username);
  await page.getByLabel("Create a new account").check();
  await page.getByLabel("Email").fill(`${username}@example.com`);
  if (remember) await page.getByLabel("Stay logged in").check();
  await page.getByRole("button", { name: "Create account" }).click();
  await expect(page.getByRole("heading", { name: "Your pastes" })).toBeVisible();
}

async function createPaste(page, title, text) {
  await page.getByRole("link", { name: "New paste" }).click();
  await page.getByLabel("Title").fill(title);
  await page.getByLabel("Text", { exact: true }).fill(text);
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: title })).toBeVisible();
}

async function newPage(browser) {
  return (await browser.newContext()).newPage();
}

test("pastes can be created, edited and deleted, and survive a new login", async ({ page }) => {
  const username = newUsername("crud");
  const text = "<b>not markup</b>\n\tæøå 🦀\n";
  await signup(page, username);
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  await createPaste(page, "First", text);
  expect(await page.locator("#paste-text").textContent()).toBe(text);

  // Nothing is stored by default, so a reload logs out. The link still works afterwards.
  const link = page.url();
  await page.reload();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  await fillLogin(page, username, { url: link });
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("heading", { name: "First" })).toBeVisible();
  expect(await page.locator("#paste-text").textContent()).toBe(text);

  await page.getByRole("link", { name: "Edit" }).click();
  await page.getByLabel("Title").fill("Second");
  await page.getByLabel("Text", { exact: true }).fill("changed");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("heading", { name: "Second" })).toBeVisible();
  await expect(page.locator("#paste-text")).toHaveText("changed");

  page.on("dialog", (dialog) => dialog.accept());
  await page.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
});

test("large pastes round-trip", async ({ page }) => {
  // Large enough for etebase to split it into several chunks
  const numbers = (row) => Array.from({ length: 1000 }, (_, i) => row * 7919 + i * i).join(" ");
  const text = Array.from({ length: 100 }, (_, row) => numbers(row)).join("\n");
  await signup(page, newUsername("large"));
  await createPaste(page, "Large", text);
  await page.getByRole("link", { name: "Etebase Pastebin" }).click();
  await page.getByRole("link", { name: "Large" }).click();
  await expect(page.getByRole("heading", { name: "Large" })).toBeVisible();
  expect((await page.locator("#paste-text").textContent()) === text).toBe(true);
});

test("the list spans several server pages", async ({ page }) => {
  let listRequests = 0;
  await page.context().route(/\/list_multi\//, (route) => {
    listRequests++;
    return route.continue({ url: route.request().url().replace("limit=50", "limit=2") });
  });
  await signup(page, newUsername("list"));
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
  await signup(page, newUsername("secret"));
  await createPaste(page, "MARKER-TITLE", "MARKER-TEXT");
  expect(requests.length).toBeGreaterThan(2);
  expect(requests.some((body) => body.includes("collectionType"))).toBe(true);
  for (const body of requests) {
    expect(body).not.toContain("MARKER");
    expect(body).not.toContain(PASSWORD);
  }
});

test("staying logged in lasts until logout", async ({ page }) => {
  await signup(page, newUsername("remember"), { remember: true });
  await page.reload();
  await expect(page.getByRole("heading", { name: "Your pastes" })).toBeVisible();
  await page.getByRole("button", { name: "Log out" }).click();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  expect(await page.evaluate(() => sessionStorage.length)).toBe(0);
  await page.reload();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
});

test("login errors are shown", async ({ page }) => {
  const username = newUsername("wrong");
  await signup(page, username);
  await page.getByRole("button", { name: "Log out" }).click();
  await fillLogin(page, username, { password: "wrong password" });
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("alert")).toHaveText("Wrong password for user.");

  await page.getByLabel("Server URL").fill("http://localhost:1/");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("alert")).toContainText("Could not reach the server.");
});

test("edits of an outdated paste are rejected", async ({ page, browser }) => {
  const username = newUsername("conflict");
  await signup(page, username);
  await createPaste(page, "Original", "text");
  await page.getByRole("link", { name: "Edit" }).click();
  await expect(page.getByRole("heading", { name: "Edit paste" })).toBeVisible();

  const other = await newPage(browser);
  await fillLogin(other, username);
  await other.getByRole("button", { name: "Log in" }).click();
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

test("pastes can be shared read-only with another user", async ({ page, browser }) => {
  const [alice, bob] = [newUsername("alice"), newUsername("bob")];
  const bobPage = await newPage(browser);
  await Promise.all([signup(page, alice), signup(bobPage, bob)]);
  const fingerprint = (locator) => locator.locator(".fingerprint").textContent();
  const [aliceFingerprint, bobFingerprint] = await Promise.all([
    fingerprint(page.locator("details", { hasText: "Your fingerprint" })),
    fingerprint(bobPage.locator("details", { hasText: "Your fingerprint" })),
  ]);

  await createPaste(page, "Shared", "for bob");
  const link = page.url();
  await page.getByRole("textbox", { name: "Username" }).fill(bob);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.locator("#share-confirm")).toBeVisible();
  expect(await fingerprint(page.locator("#share-confirm"))).toBe(bobFingerprint);
  await page.getByRole("button", { name: "Fingerprint matches, share" }).click();
  await expect(page.getByRole("status")).toHaveText(`Invited ${bob}.`);

  // Leave and return to the list to refresh it
  await bobPage.getByRole("link", { name: "New paste" }).click();
  await bobPage.getByRole("link", { name: "Cancel" }).click();
  const invitation = bobPage.locator("#invitation-list li");
  await expect(invitation).toContainText(alice);
  expect(await fingerprint(invitation)).toBe(aliceFingerprint);
  await invitation.getByRole("button", { name: "Accept" }).click();
  await bobPage.getByRole("link", { name: "Shared" }).click();
  await expect(bobPage.locator("#paste-text")).toHaveText("for bob");
  expect(bobPage.url()).toBe(link);
  await expect(bobPage.getByRole("link", { name: "Edit" })).toBeHidden();
  await expect(bobPage.locator("#share-form")).toBeHidden();

  bobPage.on("dialog", (dialog) => dialog.accept());
  await bobPage.getByRole("button", { name: "Remove from my pastes" }).click();
  await expect(bobPage.getByText("Nothing here yet.")).toBeVisible();

  // It was only removed for Bob
  await page.reload();
  await fillLogin(page, alice);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("link", { name: "Shared" })).toBeVisible();
});
