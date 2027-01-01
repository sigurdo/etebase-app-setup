#!/usr/bin/env bash
# Runs a throwaway Etebase server on http://localhost:3735 for development and tests.
# Needs uv (https://docs.astral.sh/uv/).
set -euo pipefail
cd "$(dirname "$0")/.."

commit=85c2f1ad136f259efd39d2d3a0e746c59e7038e3
dir="$PWD/.etebase-server"

if [[ "$(cat "$dir/commit" 2>/dev/null || true)" != "$commit" ]]; then
  rm -rf "$dir"
  mkdir -p "$dir"
  curl -fsSL "https://codeload.github.com/etesync/server/tar.gz/$commit" |
    tar -xz -C "$dir" --strip-components=1
  cat > "$dir/etebase-server.ini" <<INI
[global]
secret_file = $dir/secret.txt
debug = true
static_root = $dir/static
media_root = $dir/media

[allowed_hosts]
allowed_host1 = *

[database]
engine = django.db.backends.sqlite3
name = $dir/db.sqlite3

[database-options]
; Without this, parallel requests fail with "database is locked" instead of waiting
transaction_mode = IMMEDIATE
INI
  echo "$commit" > "$dir/commit"
fi

cd "$dir"
uv sync --locked --no-dev
# Start from scratch on every run. Signup is blocked by default, so allow it.
rm -rf db.sqlite3 media
mkdir -p static media
echo 'ETEBASE_CREATE_USER_FUNC = None' > etebase_server_settings.py
uv run --no-sync ./manage.py migrate --verbosity 0
exec uv run --no-sync uvicorn etebase_server.asgi:application --port 3735
