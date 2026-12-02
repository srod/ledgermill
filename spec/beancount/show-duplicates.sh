#!/bin/sh
# Print what bean-check says about the journals given and the transaction rows bean-query lists,
# so that a copy the plugin reports and a copy it keeps are both visible. A Python traceback
# becomes a marker, and any other line is cut to 110 characters. The message of a duplicate is a
# Python repr of the two entries, several hundred characters each, so it is printed short: the kind
# of entry and its line on each side.
# usage: spec/beancount/show-duplicates.sh FILE...
#        spec/beancount/show-duplicates.sh -r FILE...   the files read as one ledger: the first is
#        the root, an `include` line for each other is added at its end (several-files.md).
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
hide() {
  awk '/Traceback/ { sub(/Traceback.*/, "[traceback hidden]"); print; skip = 1; next }
       skip && /^[ \t]/ { next }
       { skip = 0; print }'
}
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
  "$ref" bean-check "$1" 2>&1 | hide | sed -E "s#[^ :]*/##" \
    | grep -E '^[^ ]*:[0-9]+: |^<' | short
}
transactions() { # transactions FILE: the rows of the query; its stderr keeps only the traceback marker
  err=$(mktemp)
  "$ref" bean-query -f csv "$1" "$2" 2>"$err" | hide \
    | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//; s/^([0-9a-f]{6})[0-9a-f]{26},/\1,/; s#[^,"]*/([^/,"]*\.beancount)#\1#' \
    | tail -n +2
  hide <"$err" | grep -F '[traceback hidden]'
  rm -f "$err"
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
if [ "$1" = "-r" ]; then
  shift
  TMP=$(mktemp -d)
  set -- "$(root "$@")"
fi
for f in "$@"; do
  echo "== $f"
  echo "-- bean-check   (a duplicate: the kind and line of each side of its message)"
  errors "$f" || echo "(no output)"
  echo "-- transactions: id,type,filename,lineno,date,flag,payee,narration"
  transactions "$f" "$ENTRIES"
done
