#!/bin/sh
# Print what bean-check says about the journals given and the transaction rows bean-query lists,
# so that a copy the plugin reports and a copy it keeps are both visible. run-ref.sh drops the
# frames of a Python traceback, and any other line is cut to 110 characters. The message of a
# duplicate is a Python repr of the two entries, several hundred characters each, so it is printed
# short: the kind of entry and its line on each side.
# usage: spec/beancount/show-duplicates.sh FILE...
#        spec/beancount/show-duplicates.sh -r FILE...   the files read as one ledger: the first is
#        the root, an `include` line for each other is added at its end (several-files.md).
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
short() { # short: a duplicate's message, printed as the kind and line of each side; else as is
  awk '
    /Duplicate entry: / {
      loc = $0; sub(/: Duplicate entry: .*/, "", loc)
      i = index($0, " == ")
      printf "%s: Duplicate entry: %s == %s\n", loc, kind(substr($0, 1, i - 1)), kind(substr($0, i + 4))
      next
    }
    { print substr($0, 1, 110) }
    function kind(s,   t, n) {
      t = s; sub(/^.*Duplicate entry: /, "", t); sub(/\(.*/, "", t)
      n = "?"; if (match(s, /lineno.: [0-9]+/)) { n = substr(s, RSTART, RLENGTH); sub(/[^0-9]+/, "", n) }
      return t " at line " n
    }
  '
}
errors() { # errors FILE: bean-check's errors, cut, and the short form of each duplicate
  out=$("$ref" bean-check "$1" 2>&1 | sed -E "s#[^ :]*/##" \
    | grep -E '^[^:]+:[0-9]+: |^<' | short)
  if [ -n "$out" ]; then printf '%s\n' "$out"; else echo "(no output)"; fi
}
transactions() { # transactions FILE: the rows of the query; its stderr keeps a marker, and so does its exit status
  err=$(mktemp)
  rows=$(mktemp)
  status=0
  "$ref" bean-query -f csv "$1" "$2" >"$rows" 2>"$err" || status=$?
  tr -d '\r' <"$rows" \
    | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//; s/^([0-9a-f]{6})[0-9a-f]{26},/\1,/; s#[^,"]*/([^/,"]*\.beancount)#\1#' \
    | tail -n +2
  if grep -F 'Python source lines stripped' "$err" >/dev/null; then echo '[traceback hidden]'; fi
  if [ "$status" -ne 0 ]; then echo "[bean-query exits $status]"; fi
  rm -f "$err" "$rows"
}
ENTRIES="SELECT id, type, filename, lineno, date, flag, payee, narration FROM entries WHERE type = 'transaction'"
TMP=
trap 'test -n "$TMP" && rm -rf "$TMP"' EXIT
root() { # root FILE...: the first file, then an include line for each other, in $TMP
  name=$(basename "$1")
  cp "$1" "$TMP/$name"
  printf '\n' >> "$TMP/$name"
  shift
  for f in "$@"; do
    printf 'include "%s/%s"\n' "$(cd "$(dirname "$f")" && pwd)" "$(basename "$f")" >> "$TMP/$name"
  done
  echo "$TMP/$name"
}
label=
if [ "$1" = "-r" ]; then
  shift
  # The header names the files as given, not the temporary root.
  first=$1
  label="$(basename "$first") (root)"
  shift
  for g in "$@"; do label="$label + $(basename "$g")"; done
  set -- "$first" "$@"
  TMP=$(mktemp -d)
  set -- "$(root "$@")"
fi
for f in "$@"; do
  echo "== ${label:-$f}"
  echo "-- bean-check   (a duplicate: the kind and line of each side of its message)"
  errors "$f"
  echo "-- transactions: id,type,filename,lineno,date,flag,payee,narration"
  transactions "$f" "$ENTRIES"
done
