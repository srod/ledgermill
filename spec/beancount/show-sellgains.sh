#!/bin/sh
# Print what bean-check says about the journals given: one line per error, cut to 150 characters (the sellgains
# message is short; the copy of the transaction that bean-check prints under it, the blank lines and the frames of
# a Python traceback are dropped; run-ref.sh strips the frames). Then, with -d, whether the plugin changed the
# entries: the postings bean-query lists for the journal and for the same journal with its `plugin` lines blanked
# (the line numbers stay) are compared, and `same` or the differing rows are printed. The query keeps neither the
# id nor the file name, which differ between two files.
# usage: spec/beancount/show-sellgains.sh FILE...
#        spec/beancount/show-sellgains.sh -d FILE...   also compare the entries with and without the plugin lines
#        spec/beancount/show-sellgains.sh -r FILE...   the files read as one ledger: the first is the root, an
#                                                      `include` line for each other is added at its end
#                                                      (several-files.md)
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
errors() { # errors FILE: bean-check's errors, one line each
  "$ref" bean-check "$1" 2>&1 | sed -E "s#[^ :]*/##" | grep -E '^[^ ]*:[0-9]+: |^<|^\[run-ref' | cut -c1-150
}
POSTINGS="SELECT date, flag, narration, account, number, currency, cost_number, cost_currency, cost_date, number(price), currency(price), lineno FROM postings"
rows() { # rows FILE: the postings, cleaned; the errors bean-query repeats on its standard error are left out
  "$ref" bean-query -f csv "$1" "$POSTINGS" 2>/dev/null | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//'
}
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
diffrows=
case "$1" in
  -d) diffrows=1; shift ;;
  -r) TMP=$(mktemp -d); shift; set -- "$(root "$@")" ;;
esac
for f in "$@"; do
  echo "== $f"
  errors "$f" || echo "(no output)"
  if [ -n "$diffrows" ]; then
    TMP=${TMP:-$(mktemp -d)}
    sed -E 's/^plugin[[:space:]].*$//' "$f" > "$TMP/without.beancount"
    rows "$f" > "$TMP/with.txt"
    rows "$TMP/without.beancount" > "$TMP/without.txt"
    if diff "$TMP/with.txt" "$TMP/without.txt" > "$TMP/diff.txt"; then
      echo "-- postings with and without the plugin lines: same ($(wc -l < "$TMP/with.txt" | tr -d ' ') rows)"
    else
      echo "-- postings with and without the plugin lines: DIFFERENT"
      cat "$TMP/diff.txt"
    fi
  fi
done
