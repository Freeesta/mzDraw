#!/usr/bin/env bash
# Checks docs/plan/queue.md against docs/prompts/: tools/queue_check.sh [ROOT]   (ROOT defaults to the repository)
# Fails (exit 1, names on stderr) if a file of docs/prompts/ has no row in queue.md, or a row names a prompt file that does not exist.
# A row is a table line that starts with the prompt id in backticks: | `plan-01-op-table` | ...
set -euo pipefail
root=${1:-$(cd "$(dirname "$0")/.." && pwd)}
queue=$root/docs/plan/queue.md
[ -f "$queue" ] || { echo "queue_check: $queue is missing" >&2; exit 1; }
ids=$(sed -n 's/^| `\([^`]*\)` |.*/\1/p' "$queue" | sort)
files=$(cd "$root/docs/prompts" && ls -1 *.md | sed 's/\.md$//' | sort)
bad=0
for f in $files; do
  printf '%s\n' "$ids" | grep -qxF -- "$f" || { echo "queue_check: docs/prompts/$f.md has no row in docs/plan/queue.md" >&2; bad=1; }
done
for i in $ids; do
  printf '%s\n' "$files" | grep -qxF -- "$i" || { echo "queue_check: queue.md names $i, which is not a file of docs/prompts/" >&2; bad=1; }
done
dup=$(printf '%s\n' "$ids" | uniq -d)
[ -z "$dup" ] || { echo "queue_check: more than one row for: $dup" >&2; bad=1; }
# Offline truth checks (no network): the header counts, no "this PR", and the built files a MERGED row cites.
# Status is the third cell of a row in both tables; the prompt rows are the ones whose first cell is `id`.
hdr=$(grep -m1 '^Checked against `main`' "$queue" || true)
[ -n "$hdr" ] || { echo "queue_check: the header line 'Checked against `main` ...' is missing" >&2; bad=1; }
if [ -n "$hdr" ]; then
  for st in MERGED RUNNING QUEUED SUPERSEDED WITHDRAWN GATED; do
    said=$(printf '%s\n' "$hdr" | sed -n "s/.*[ .]$st \([0-9][0-9]*\).*/\1/p")
    real=$(awk -F' [|] ' -v st="$st" '/^\| `[^`]*` \|/ && $3==st {n++} END{print n+0}' "$queue")
    [ "${said:-x}" = "$real" ] || { echo "queue_check: the header says $st ${said:-none}, the rows are $real" >&2; bad=1; }
  done
  said=$(printf '%s\n' "$hdr" | sed -n 's/.*Prompt files: \([0-9][0-9]*\).*/\1/p')
  real=$(printf '%s\n' "$files" | wc -l | tr -d ' ')
  [ "${said:-x}" = "$real" ] || { echo "queue_check: the header says ${said:-none} prompt files, there are $real" >&2; bad=1; }
fi
tp=$( { grep -nE '^\|.*this PR' "$queue" || true; } | cut -d: -f1 | tr '\n' ' ')
[ -z "$tp" ] || { echo "queue_check: a row says \"this PR\" (a row must name a number): line(s) $tp" >&2; bad=1; }
while IFS= read -r ref; do
  [ -f "$root/docs/built/$ref" ] || { echo "queue_check: a MERGED row cites built/$ref, which does not exist" >&2; bad=1; }
done < <(awk -F' [|] ' '/^\| / && $3=="MERGED"' "$queue" | { grep -oE 'built/[A-Za-z0-9._-]+\.md' || true; } | sed 's|^built/||' | sort -u)
# Rule 8: no document or comment writes a size figure of the module (the build prints the real size and checks the cap).
# docs/built/size.md is the frozen history of the old hand-written figures; the two queue_check scripts name the pattern.
figs=$(cd "$root" && { grep -rnE '([0-9]{1,3}(,[0-9]{3})+ ?B\b|\b[0-9]{5,7} ?B\b|[0-9.]+ ?kB\b)' crates docs/built docs/mzdraw.md README.md tools --include='*.rs' --include='*.md' --include='*.sh' --include='*.mjs' 2>/dev/null || true; } | grep -vE '^(docs/built/size.md|tools/(test_)?queue_check.sh):' | grep -iE 'wasm|module|\bcap\b' || true)
[ -z "$figs" ] || { echo "queue_check: a size figure is written (rule 8; say \"build_site ok, under the cap\"):" >&2; printf '%s\n' "$figs" >&2; bad=1; }
[ "$bad" = 0 ] || exit 1
echo "queue_check: ok ($(printf '%s\n' "$files" | wc -l | tr -d ' ') prompts, one row each)"
