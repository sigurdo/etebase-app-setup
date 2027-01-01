# Etebase Pastebin

An end-to-end encrypted pastebin that tests [etebase-rs](https://github.com/etesync/etebase-rs) in
the browser. It is a static site for GitHub Pages: the `etebase` crate runs as WebAssembly and talks
directly to an Etebase server.

- Create, edit, list and delete pastes.
- Share a paste read-only with another user on the same server.
- Link to a paste. Links only work for people with access: Etebase has no anonymous access, so there
  are no public pastes.

## Secrets

**GitHub needs no secrets.** Do not add your Etebase password to the repository or to GitHub
Actions. Everything that ends up in a GitHub Pages site is public.

| What | Secret? | Where it goes | What it is for |
| --- | --- | --- | --- |
| Etebase username and password | **Yes** | Typed into the login form by each user. Keep it in a password manager. | Derives the encryption keys and logs in. The password never leaves the browser. |
| Saved session (encryption keys and login token) | **Yes** | Created by the app. In memory, or in the tab's `sessionStorage` if "Stay logged in" is checked. | Avoids asking for the password again. **Gives full access to the account.** "Log out" deletes it and revokes the token. |
| `ETEBASE_SERVER_URL` | No | Optional GitHub repository *variable*: Settings → Secrets and variables → Actions → Variables | Changes the server that the login form suggests. |
| `GITHUB_TOKEN` and the Pages OIDC token | Yes | Created by GitHub for each workflow run. Nothing to set up. | Lets the workflow deploy to GitHub Pages. |
| Test accounts and the test server's key | No | Generated for each test run, which uses its own local server | End-to-end tests. They never touch the hosted service. |

### Before you log in with your main account

An Etebase login always covers the whole account. With an EteSync account, that includes your
calendars, contacts and tasks. This app only touches pastes, but whoever can change the code of the
site could steal the password from the login form. A separate account limits that risk; "Create a new
account" in the login form makes one on the selected server, subject to that server's trial and
pricing.

All GitHub Pages sites of one GitHub user share an origin (`https://<user>.github.io`), so your other
sites there can read a saved session while the tab is open. That is why it is off by default.

Deleting a paste removes it for everyone it was shared with, but the server may keep earlier
revisions in encrypted form.

## Which server to use

| Account | Server URL |
| --- | --- |
| EteSync (the "Personal" plan is one of these) | `https://api.etebase.com/partner/etesync/` (default) |
| An app of your own on Etebase | The URL in your Etebase dashboard |
| Self-hosted | The URL of your server |

If login says "User not found" although the username is right, the server URL is probably the wrong
one. It is under "Server" in the login form.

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

- `src/pastebin.rs` is the app logic on top of the etebase API. Every paste is an Etebase collection,
  because collections are what Etebase can share.
- `src/xhr.rs` implements etebase's `ClientImplementation`. The library is blocking, so requests use
  synchronous XHR, which is why everything runs in a web worker (`web/worker.js`).
- `web/` is the user interface, in plain HTML, CSS and JavaScript.
- `vendor/remove_dir_all` replaces a dependency of etebase that does not compile to WebAssembly.
  etebase itself is the unmodified release from crates.io.
