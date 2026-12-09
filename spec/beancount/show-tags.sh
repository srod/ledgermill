#!/bin/sh
# Print what bean-check says about the journals given (one line per error, cut to 110 characters, the
# copy of the transaction it prints under some errors dropped, a duplicate's repr replaced by a pointer) and the transactions bean-query lists
# with their tags and links: the line, the date, the narration, then the tags and the links, each a
# comma-separated list (empty when there is none). A transaction an error dropped is not in the list.
# usage: spec/beancount/show-tags.sh FILE...
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
ROWS="SELECT lineno, date, narration, tags, links FROM entries WHERE type = 'transaction'"
for f in "$@"; do
  echo "== $f"
  echo "-- bean-check"
  out=$("$ref" bean-check "$f" 2>&1 | sed -E "s#[^ :]*/##" | grep -E '^[^ ]*:[0-9]+: |^<' \
    | sed -E 's/(Duplicate entry: ).*/\1(see show-duplicates.sh)/' | cut -c1-110)
  if [ -n "$out" ]; then printf '%s\n' "$out"; else echo "(no output)"; fi
  echo "-- transactions: lineno,date,narration,tags,links"
  "$ref" bean-query -f csv "$f" "$ROWS" 2>/dev/null | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//' | tail -n +2
done
