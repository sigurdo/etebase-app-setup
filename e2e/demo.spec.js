// The pastebin demo. Runs the built site against a real Etebase server, see playwright.config.js.
import { expect, test } from "@playwright/test";
import {
  acceptDialogs, APP_PASSWORD, createPaste, createUsers, login, OWNER_PASSWORD, SERVER, start,
} from "./helpers.js";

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
  await page.getByRole("link", { name: "Pastebin demo" }).click();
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
  await page.getByRole("link", { name: "Pastebin demo" }).click();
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
