#!/usr/bin/env bash
# Tests of tools/published_check.sh on a small synthetic site served on a local port (python3 -m http.server).
#  1. the served files are the built ones: the check passes; 2. only a script differs (the page and the module are the built ones,
#  which is all the check used to compare): it fails and names the script; 3. a file is not served: it fails and names it;
#  4. the files become the built ones while the check waits: it passes; 5. an empty manifest is refused.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
fail() { echo "FAIL: $*" >&2; exit 1; }
tmp=$(mktemp -d); pid=""
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true; rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/built/pkg"
printf '<!doctype html><title>t</title>\n' > "$tmp/built/index.html"
printf 'export const a = 1;\n' > "$tmp/built/page.js"
printf '\0asm\1\0\0\0' > "$tmp/built/pkg/module.wasm"
: > "$tmp/built/.nojekyll"
"$here/published_check.sh" manifest "$tmp/built" > "$tmp/manifest"
[ "$(wc -l < "$tmp/manifest")" = 4 ] || fail "the manifest has not one line per file: $(cat "$tmp/manifest")"
cp -r "$tmp/built" "$tmp/served"
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$tmp/served" >/dev/null 2>&1 & pid=$!
url="http://127.0.0.1:$port/"
for _ in $(seq 1 100); do curl -fsS -o /dev/null "$url" 2>/dev/null && break; sleep 0.1; done
check() { PUBLISHED_TRIES=${TRIES:-2} PUBLISHED_SLEEP=1 "$here/published_check.sh" wait "$url" "$tmp/manifest" 2>&1; }
expect_fail() {   # expect_fail NAME
  if out=$(check); then fail "$1: the check passed"; fi
  echo "$out" | tail -1 | grep -qF -- "$1" || fail "$1 is not named: $out"
}
check >/dev/null || fail "the built files, served, do not pass"
echo "ok 1: the served files are the built ones"
printf 'export const a = 0;\n' > "$tmp/served/page.js"; expect_fail page.js
echo "ok 2: a stale script is found though the page and the module are the built ones"
cp "$tmp/built/page.js" "$tmp/served/page.js"; rm "$tmp/served/pkg/module.wasm"; expect_fail pkg/module.wasm
echo "ok 3: a file that is not served is found"
( sleep 2; cp "$tmp/built/pkg/module.wasm" "$tmp/served/pkg/module.wasm" ) &
TRIES=10 check >/dev/null || fail "the files became the built ones and the check did not pass"; wait $!
echo "ok 4: the check waits for the files to become the built ones"
: > "$tmp/empty"; if PUBLISHED_TRIES=1 "$here/published_check.sh" wait "$url" "$tmp/empty" >/dev/null 2>&1; then fail "an empty manifest passed"; fi
echo "ok 5: an empty manifest is refused"
