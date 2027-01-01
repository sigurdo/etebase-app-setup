# Etebase app setup

A web page that gives an app access to one collection in your [Etebase](https://www.etebase.com/) or
EteSync account, and to nothing else.

Etebase has no API tokens that are limited to one collection. This page uses a separate account in
their place: your main account owns the collection and shares it with an *app account*, which the app
logs in with. The app never sees your main password or your other data, and you can revoke its access.

The repository also has a demo app that works this way: an end-to-end encrypted pastebin.

| Page | Address |
| --- | --- |
| Setup | `https://<user>.github.io/<repository>/` |
| Pastebin demo | `https://<user>.github.io/<repository>/demo/` |

It is a static site for GitHub Pages. [etebase-rs](https://github.com/etesync/etebase-rs) runs in the
browser as WebAssembly and talks directly to the Etebase server.

## Setting up an app

1. Create an app account. With EteSync, an "Associate" account should do: get the invitation link from
   your [EteSync dashboard](https://www.etesync.com/) and sign up with it. Use a new, strong password,
   and a separate account for each app.
2. On the setup page, fill in "Create and share" with both logins and:
   - Collection type: the one that the app looks for. For the demo that is `test-etebase-rs.pastebin`.
   - Collection name: anything, e.g. `Pastebin`.

   This creates the collection, shares it with the app account and tests that the account can write to
   it.
3. Log in to the app with the app account.

To take the access away again, use "Revoke access" on the same page. The data stays in your main
account, and you can share it with another account. Revoking relies on the server to refuse access:
it does not change the encryption key, and cannot take back what was already read.

### Protecting your main password

The setup page needs the password of your main account, which protects everything in it. Typing that
into a website means trusting whatever the site serves at that moment.

- Open the page in a private window, which keeps out most browser extensions.
- Protect the GitHub account and the domain of the site with two-factor authentication.
- To not depend on the website at all, check out the code, review it, build it as described under
  [Development](#development), and use <http://localhost:4173/> instead. It does exactly the same.

## Writing an app for this

Any app can use this that keeps its data in one collection. What is in the collection is up to the app.

- Choose a collection type that starts with something of your own, such as `yourname.recipes`, and tell
  the user to enter it on the setup page. Types that start with `etebase.` are refused, as they are for
  calendars, contacts, tasks and notes.
- Log in with the app account and list the collections of your type. There should be one.
- Do not create collections. The app account may not be allowed to, and they would not belong to the
  main account.
- Ignore deleted items. The access test of the setup page leaves one behind.

The account is what limits the access, not the type: apps that share an account can read each other's
data. Etebase cannot list collections without knowing their type, so users need to remember the type to
revoke access.

The demo does all of this in `crates/worker/src/pastebin.rs`.

## The pastebin demo

Pastes are items in the collection. Links to pastes only work after logging in with an account that has
access: Etebase has no anonymous access, so there are no public pastes. Deleting a paste hides it, but
the server may keep earlier revisions in encrypted form.

## Secrets

**GitHub needs no secrets.** Do not add Etebase passwords to the repository or to GitHub Actions.
Everything that ends up in a GitHub Pages site is public.

| What | Secret? | Where it goes | What it is for |
| --- | --- | --- | --- |
| Main Etebase username and password | **Yes** | Only the setup page, for sharing and revoking. Never an app. | Owns the collections of the apps. **Gives access to everything in the account**, such as EteSync calendars and contacts. Not stored; the setup page logs out when it is done. |
| App account username and password | **Yes** | The setup page once, then the login form of the app | Reads, changes and deletes the data of the app, and nothing else in your main account |
| Saved session of the demo (encryption keys and login token) | **Yes** | Created by the demo. In memory, or in the tab's `sessionStorage` if "Stay logged in" is checked. | Avoids asking for the password again. Gives full access to the app account. "Log out" deletes it and revokes the token. |
| `ETEBASE_SERVER_URL` | No | Optional GitHub repository *variable*: Settings → Secrets and variables → Actions → Variables | Changes the server that the forms suggest |
| `GITHUB_TOKEN` and the Pages OIDC token | Yes | Created by GitHub for each workflow run. Nothing to set up. | Lets the workflow deploy to GitHub Pages |
| Test accounts and the test server's key | No | Generated for each test run, which uses its own local server | End-to-end tests. They never touch the hosted service. |

Passwords never leave the browser: they are used there to derive the encryption keys.

All GitHub Pages sites on one domain share an origin, so your other sites there can read a saved
session while the tab is open. That is why it is off by default.

## Which server to use

| Account | Server URL |
| --- | --- |
| EteSync (the "Personal" plan is one of these) | `https://api.etebase.com/partner/etesync/` (default) |
| An app of your own on Etebase | The URL in your Etebase dashboard |
| Self-hosted | The URL of your server |

If login says "User not found" although the username is right, the server URL is probably the wrong
one. It is under "Server" in each form.

## Deploying

1. In the repository settings, under Pages, set the source to **GitHub Actions**.
2. Push to `main`. The workflow builds the site, tests it and deploys it to
   `https://<user>.github.io/<repository>/`.

## Development

Needs Rust (with rustup), Node.js, Python 3 and [uv](https://docs.astral.sh/uv/).

```bash
rustup target add wasm32-unknown-unknown
```

```bash
scripts/build.sh
```

To try the site at <http://localhost:4173/>, with the demo at <http://localhost:4173/demo/>:

```bash
python3 -m http.server 4173 --directory dist
```

To run a local Etebase server at `http://localhost:3735/`, which starts out empty every time:

```bash
scripts/test-server.sh
```

To run the end-to-end tests, which start both servers themselves:

```bash
npm ci && npx playwright install chromium && npm test
```

## How it works

Nearly everything is Rust, compiled to two WebAssembly modules that exchange messages:

- `crates/ui` is the user interface, built with [Leptos](https://leptos.dev/). It runs on the page's
  main thread.
- `crates/worker` runs etebase-rs in a web worker. The library is blocking, so on the main thread it
  would freeze the page.
- `crates/protocol` has the types of the messages between them.
- `web/` has the HTML, the CSS and two small scripts that load the modules.
- `vendor/remove_dir_all` replaces a dependency of etebase that does not compile to WebAssembly.
  etebase itself is the unmodified release from crates.io.

Both pages use the same modules:

| Where | What it does |
| --- | --- |
| `crates/ui/src/setup.rs` | The setup page |
| `crates/ui/src/demo/` | The pages of the demo |
| `crates/worker/src/setup.rs` | Creates and shares collections, and revokes access to them |
| `crates/worker/src/pastebin.rs` | Lists, reads, writes and deletes pastes |
| `crates/worker/src/xhr.rs` | Implements etebase's `ClientImplementation` with synchronous XHR |

### Learning Leptos from this

Good places to start reading in `crates/ui/src`, and the concepts they use:

| File | What it shows |
| --- | --- |
| `demo/login.rs` | A component with signals bound to input fields, and an `Action` for submitting |
| `demo/pastes.rs` | `LocalResource` for loading data, lists, and components with properties |
| `demo/session.rs` | State that all components share through a context |
| `demo/route.rs` | A signal that follows the URL, in place of `leptos_router` |
| `components.rs` | Reusable components, and a generic one |
| `backend.rs` | Turning the worker's messages into `async` calls |
