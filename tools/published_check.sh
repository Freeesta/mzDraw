#!/usr/bin/env bash
# The published site is the built one, file by file.
#   tools/published_check.sh manifest <dir>            prints one line per file of the built site: "<sha256>  <path>"
#   tools/published_check.sh wait <URL> <manifest>     waits until every file of the manifest is served at the URL with those bytes
# The live job of pages.yml runs `wait` before the tests of the published page: a CDN edge can lag behind the deploy, and a test run
# against a mix of old and new files says nothing true. Every file is compared, not only the page and the module: a deploy that
# changes only a script or the stylesheet leaves those two as they were. `wait` tries PUBLISHED_TRIES times (30), PUBLISHED_SLEEP
# seconds apart (10), and fails with the names of the files that still differ. Tested by tools/test_published_check.sh.
set -euo pipefail
case "${1:-}" in
  manifest)
    [ -d "${2:-}" ] || { echo "published_check: no such folder: ${2:-}" >&2; exit 2; }
    cd "$2"; find . -type f | LC_ALL=C sort | sed 's#^\./##' | xargs sha256sum ;;
  wait)
    url=${2:?published_check: wait <URL> <manifest>}; manifest=${3:?published_check: wait <URL> <manifest>}
    list=$(cat "$manifest"); [ -n "$list" ] || { echo "published_check: the manifest is empty" >&2; exit 2; }
    # curl itself retries a refused or reset connection; a failed fetch gives the word "unreachable", never the digest of an error
    # page (-f); each try asks for a fresh copy (query string + no-cache) so that a stale edge is not what is compared
    fetch() { local out; out=$(curl -fsS --retry 3 --retry-delay 2 --retry-all-errors --max-time 60 -H 'Cache-Control: no-cache' "${url%/}/$1?t=$(date +%s%N)" | sha256sum | cut -d' ' -f1; exit "${PIPESTATUS[0]}") && echo "$out" || echo unreachable; }
    tries=${PUBLISHED_TRIES:-30}; pause=${PUBLISHED_SLEEP:-10}
    for i in $(seq 1 "$tries"); do
      stale=""
      while read -r sha file; do
        [ -n "$file" ] || continue
        [ "$(fetch "$file")" = "$sha" ] || stale="$stale $file"
      done <<< "$list"
      [ -n "$stale" ] || { echo "the published files are the built ones ($(wc -l <<< "$list") files)"; exit 0; }
      echo "try $i: not the built ones yet:$stale"
      [ "$i" = "$tries" ] || sleep "$pause"
    done
    echo "the published files are not the built ones after $tries tries: $url:$stale" >&2; exit 1 ;;
  *) echo "usage: published_check.sh manifest <dir> | wait <URL> <manifest>" >&2; exit 2 ;;
esac
