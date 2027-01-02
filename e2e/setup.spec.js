// The setup page. Runs the built site against a real Etebase server, see playwright.config.js.
import { expect, test } from "@playwright/test";
import {
  acceptDialogs, createPaste, createUsers, expectDone, expectList, login, OWNER_PASSWORD, revoke, setMembership, share, start,
} from "./helpers.js";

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
  await page.getByRole("link", { name: "Pastebin demo" }).click();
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

test("a dishonest server cannot pass off another collection as the requested one", async ({ page }) => {
  test.slow();
  const [owner, calendarApp, app] = createUsers("owner", "calendar", "app");
  const lists = /\/collection\/list_multi\//;
  // Types are encrypted, but the server can tell that requests are for the same one
  let calendarRequest;
  await page.context().route(lists, (route) => {
    calendarRequest ??= route.request().postDataBuffer(); // The first one is from the main account
    return route.continue();
  });
  await share(page, owner, calendarApp, { type: "somebody.calendar", name: "Calendar" });
  await expectDone(page);
  await page.context().unroute(lists);

  let invited = false;
  page.on("request", (request) => { invited ||= /\/invitation\/outgoing\/$/.test(request.url()); });
  const dialogs = acceptDialogs(page);
  await page.context().route(lists, (route) => route.continue({ postData: calendarRequest }));
  await share(page, owner, app);
  await expect(page.getByRole("alert")).toContainText("a collection of another type", { timeout: 15_000 });
  expect(dialogs).toEqual([]);
  expect(invited).toBe(false);
});

test("only the confirmed collection is shared", async ({ page }) => {
  test.slow();
  const [owner, app, second, other] = createUsers("owner", "app", "second", "other");
  await share(page, owner, app, { name: "First" });
  await expectDone(page);
  // Hide the first collection, to get a second one of the same type
  setMembership(owner, 0, false);
  await share(page, owner, second, { name: "Second" });
  await expectDone(page);
  setMembership(owner, 0, true);
  setMembership(owner, 1, false);

  // The server replaces the collection while the user is looking at the question
  const questions = [];
  page.on("dialog", (dialog) => {
    questions.push(dialog.message());
    if (questions.length > 1) return dialog.dismiss();
    setMembership(owner, 0, false);
    setMembership(owner, 1, true);
    return dialog.accept();
  });
  await share(page, owner, other);
  await expect(page.getByRole("status")).toHaveText("Nothing was shared.", { timeout: 15_000 });
  expect(questions).toEqual([expect.stringContaining('"First"'), expect.stringContaining('"Second"')]);
});
