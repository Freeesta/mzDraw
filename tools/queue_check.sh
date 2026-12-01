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
# Rule 8: no document or comment writes a size figure of the module (the build prints the real size and checks the cap).
# docs/built/size.md is the frozen history of the old hand-written figures; the two queue_check scripts name the pattern.
figs=$(cd "$root" && { grep -rnE '([0-9]{1,3}(,[0-9]{3})+ ?B\b|\b[0-9]{5,7} ?B\b|[0-9.]+ ?kB\b)' crates docs/built docs/mzdraw.md README.md tools --include='*.rs' --include='*.md' --include='*.sh' --include='*.mjs' 2>/dev/null || true; } | grep -vE '^(docs/built/size.md|tools/(test_)?queue_check.sh):' | grep -iE 'wasm|module|\bcap\b' || true)
[ -z "$figs" ] || { echo "queue_check: a size figure is written (rule 8; say \"build_site ok, under the cap\"):" >&2; printf '%s\n' "$figs" >&2; bad=1; }
[ "$bad" = 0 ] || exit 1
echo "queue_check: ok ($(printf '%s\n' "$files" | wc -l | tr -d ' ') prompts, one row each)"
