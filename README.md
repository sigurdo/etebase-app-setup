# Etebase Pastebin

An end-to-end encrypted pastebin that tests [etebase-rs](https://github.com/etesync/etebase-rs) in
the browser. It is a static site for GitHub Pages: the `etebase` crate runs as WebAssembly and talks
directly to an Etebase server.

All pastes live in one encrypted collection, which belongs to your main Etebase account. The app logs
in with a separate *pastebin account* that only has access to that collection, so it never sees your
main password or your other data. Links to pastes only work after logging in: Etebase has no
anonymous access, so there are no public pastes.

## Setup

Etebase has no API tokens that are limited to one collection. The separate account takes their place.

1. Create the pastebin account. With EteSync, an "Associate" account should do: get the invitation
   link from your [EteSync dashboard](https://www.etesync.com/) and sign up with it. Use a new, strong
   password.
2. Open `setup/` below the address of the site, e.g. `https://<user>.github.io/<repository>/setup/`.
   The app does not link to it. Fill in "Create and share" with both logins and:
   - Collection type: `test-etebase-rs.pastebin`
   - Collection name: anything, e.g. `Pastebin`

   This creates the collection, shares it with the pastebin account and tests that the account can
   write to it.
3. Log in to the app with the pastebin account.

To take the access away again, use "Revoke access" on the same page. The pastes stay in your main
account, and you can share them with another account. Revoking relies on the server to refuse
access: it does not change the encryption key, and cannot take back what was already read.

### Using the setup page for other apps

The setup page is not specific to the pastebin. It can set up any app that keeps its data in one
collection:

- Choose a collection type that starts with something of your own, such as `yourname.recipes`. The app
  finds its collection by this type. Types that start with `etebase.` are refused, as they are for
  calendars, contacts, tasks and notes.
- Use a separate account for each app. The account is what limits the access, not the type: apps that
  share an account can read each other's data.
- The test at the end writes an item and deletes it, so the app has to ignore deleted items.
- Keep a list of the types you use. Etebase cannot list collections without knowing their type, so you
  need it to revoke access.

### Running the setup page on your own computer

The setup page needs the password of your main account, which protects everything in it. Typing that
into a website means trusting whatever the site serves at that moment. To avoid that, check out the
code, review it, build it as described under [Development](#development), and open
<http://localhost:4173/setup/> instead. It does exactly the same.

If you use the hosted page, open it in a private window, which keeps out most browser extensions, and
protect your GitHub account and domain with two-factor authentication. The unlinked address is not a
protection, as this repository is public.

## Secrets

**GitHub needs no secrets.** Do not add Etebase passwords to the repository or to GitHub Actions.
Everything that ends up in a GitHub Pages site is public.

| What | Secret? | Where it goes | What it is for |
| --- | --- | --- | --- |
| Main Etebase username and password | **Yes** | Only the setup page, for sharing and revoking. Never the app itself. | Owns the collections of the apps. **Gives access to everything in the account**, such as EteSync calendars and contacts. Not stored; the setup page logs out when it is done. |
| Pastebin account username and password | **Yes** | The setup page once, then the app's login form | Reads, changes and deletes pastes, and nothing in your main account |
| Saved session (encryption keys and login token) | **Yes** | Created by the app. In memory, or in the tab's `sessionStorage` if "Stay logged in" is checked. | Avoids asking for the password again. Gives full access to the pastebin account. "Log out" deletes it and revokes the token. |
| `ETEBASE_SERVER_URL` | No | Optional GitHub repository *variable*: Settings → Secrets and variables → Actions → Variables | Changes the server that the forms suggest |
| `GITHUB_TOKEN` and the Pages OIDC token | Yes | Created by GitHub for each workflow run. Nothing to set up. | Lets the workflow deploy to GitHub Pages |
| Test accounts and the test server's key | No | Generated for each test run, which uses its own local server | End-to-end tests. They never touch the hosted service. |

Passwords never leave the browser: they are used there to derive the encryption keys.

All GitHub Pages sites on one domain share an origin, so your other sites there can read a saved
session while the tab is open. That is why it is off by default.

Deleting a paste hides it, but the server may keep earlier revisions in encrypted form.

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

To try the site at <http://localhost:4173/>:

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

### The user interface

Good places to start reading, and the Leptos concepts they use:

| File in `crates/ui/src` | What it shows |
| --- | --- |
| `login.rs` | A component with signals bound to input fields, and an `Action` for submitting |
| `pastes.rs` | `LocalResource` for loading data, lists, and components with properties |
| `components.rs` | Reusable components, and a generic one |
| `session.rs` | State that all components share through a context |
| `route.rs` | A signal that follows the URL, in place of `leptos_router` |
| `backend.rs` | Turning the worker's messages into `async` calls |
| `lib.rs` | How it all comes together |

### The worker

- `pastebin.rs` is the app logic on top of the etebase API. Every paste is an item in the shared
  collection.
- `setup.rs` creates and shares collections for any app, and revokes access to them.
- `account.rs` has what both of them need.
- `xhr.rs` implements etebase's `ClientImplementation` with synchronous XHR.
