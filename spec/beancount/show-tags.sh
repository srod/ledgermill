#!/bin/sh
# Print what bean-check says about the journals given (one line per error, cut to 110 characters, the
# copy of the transaction it prints under some errors dropped, a duplicate's repr replaced by a pointer) and the transactions bean-query lists
# with their tags and links: the line, the date, the narration, then the tags and the links, each a
# comma-separated list (empty when there is none). A transaction an error dropped is not in the list.
# A crash is marked, so that it is not read as a clean journal: `[traceback hidden]` when run-ref.sh
# dropped Python frames, `[bean-query exits N]` for a failed query, and `[bean-check exits N, no errors
# listed]` when bean-check failed without an error line (it exits non-zero for any error, which is normal).
# usage: spec/beancount/show-tags.sh FILE...
here="$(cd "$(dirname "$0")" && pwd)"
ref="$here/run-ref.sh"
ROWS="SELECT lineno, date, narration, tags, links FROM entries WHERE type = 'transaction'"
errors() { # errors FILE: bean-check's error lines, cut, and a marker for a failure that listed none
  raw=$(mktemp)
  status=0
  "$ref" bean-check "$1" >"$raw" 2>&1 || status=$?
  out=$(awk -f "$here/error-lines.awk" "$raw" \
    | sed -E 's/(Duplicate entry: ).*/\1(see show-duplicates.sh)/' | cut -c1-110)
  if [ -n "$out" ]; then printf '%s\n' "$out"; elif [ "$status" -eq 0 ]; then echo "(no output)"; fi
  if grep -qE '^\[run-ref\.sh: Python source lines stripped' "$raw"; then echo '[traceback hidden]'; fi
  if [ "$status" -ne 0 ] && [ -z "$out" ]; then echo "[bean-check exits $status, no errors listed]"; fi
  rm -f "$raw"
}
trim() { # trim: drop the padding around the commas of a CSV row and at its end, outside double quotes only
  awk '{
    out = ""; pend = ""; q = 0; after = 0
    for (i = 1; i <= length($0); i++) {
      c = substr($0, i, 1)
      if (q) { out = out c; if (c == "\"") q = 0; continue }
      if (c == "\"") { out = out pend c; pend = ""; q = 1; after = 0 }
      else if (c == " ") { if (!after) pend = pend c }
      else if (c == ",") { out = out c; pend = ""; after = 1 }
      else { out = out pend c; pend = ""; after = 0 }
    }
    print out
  }'
}
transactions() { # transactions FILE: the rows of the query; its stderr keeps a marker, and so does its exit status
  err=$(mktemp)
  rows=$(mktemp)
  status=0
  "$ref" bean-query -f csv "$1" "$ROWS" >"$rows" 2>"$err" || status=$?
  tr -d '\r' <"$rows" | trim | tail -n +2
  if grep -qE '^\[run-ref\.sh: Python source lines stripped' "$err"; then echo '[traceback hidden]'; fi
  if [ "$status" -ne 0 ]; then echo "[bean-query exits $status]"; fi
  rm -f "$err" "$rows"
}
for f in "$@"; do
  echo "== $f"
  echo "-- bean-check"
  errors "$f"
  echo "-- transactions: lineno,date,narration,tags,links"
  transactions "$f"
done
