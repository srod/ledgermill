#!/bin/sh
# Print what bean-check says about the journals given: one line per error, cut to 150 characters (the sellgains
# message is short; the copy of the transaction that bean-check prints under it, the blank lines and the frames of
# a Python traceback are dropped; run-ref.sh strips the frames). Then, with -d, whether the plugin changed the
# entries: the postings bean-query lists for the journal and for the same journal with its `plugin` lines blanked
# (the line numbers stay) are compared, and `same` or the differing rows are printed. The query keeps neither the
# id nor the file name, which differ between two files. The copies are kept in a temporary folder, so each relative
# `include` path in them is made absolute. A missing file, or a reference tool that crashes or is not installed, stops the
# script with status 2 and a message on its standard error, instead of printing what looks like a clean file.
# usage: spec/beancount/show-sellgains.sh FILE...
#        spec/beancount/show-sellgains.sh -d FILE...   also compare the entries with and without the plugin lines
#        spec/beancount/show-sellgains.sh -r FILE...   the files read as one ledger: the first is the root, an
#                                                      `include` line for each other is added at its end
#                                                      (several-files.md)
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
fail() { # fail MESSAGE: a reference tool that did not run is not a journal with nothing to say
  echo "show-sellgains.sh: $*" >&2
  exit 2
}
usage() {
  echo "usage: show-sellgains.sh [-d|-r] FILE..." >&2
  exit 2
}
errors() { # errors FILE: bean-check's errors, one line each; it exits 1 when it has any, so a higher status is a failure
  out=$("$ref" bean-check "$1" 2>&1) || { st=$?; [ "$st" -le 1 ] || fail "bean-check exited $st on $1"; }
  printf '%s\n' "$out" | sed -E "s#[^ :]*/##" | grep -E '^[^ ]*:[0-9]+: |^<|^\[run-ref' | cut -c1-150 | grep .
}
POSTINGS="SELECT date, flag, narration, account, number, currency, cost_number, cost_currency, cost_date, number(price), currency(price), lineno FROM postings"
rows() { # rows FILE: the postings, cleaned; the errors bean-query repeats on its standard error are left out
  out=$("$ref" bean-query -f csv "$1" "$POSTINGS" 2>/dev/null) || fail "bean-query exited $? on $1"
  printf '%s\n' "$out" | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//'
}
absolute() { # absolute FILE: its text with each relative include path made absolute, for a copy kept elsewhere
  dir=$(cd "$(dirname "$1")" && pwd)
  safe=$(printf '%s\n' "$dir" | sed 's/[\\&#]/\\&/g') # the path is a sed replacement: escape its \, & and the # delimiter
  sed -E "s#^(include[[:space:]]+\")([^/])#\1$safe/\2#" "$1"
}
TMP=
trap 'test -n "$TMP" && rm -rf "$TMP"' EXIT
root() { # root FILE...: the first file, then an include line for each other, in $TMP
  name=$(basename "$1")
  absolute "$1" > "$TMP/$name"
  printf '\n' >> "$TMP/$name"
  shift
  for f in "$@"; do
    printf 'include "%s/%s"\n' "$(cd "$(dirname "$f")" && pwd)" "$(basename "$f")" >> "$TMP/$name"
  done
  echo "$TMP/$name"
}
diffrows=
case "$1" in
  -d|-r) [ $# -gt 1 ] || usage ;;
  *) [ $# -gt 0 ] || usage ;;
esac
case "$1" in
  -d) diffrows=1; shift ;;
  -r)
    shift
    for f in "$@"; do [ -r "$f" ] || fail "cannot read $f"; done
    TMP=$(mktemp -d)
    set -- "$(root "$@")" ;;
esac
for f in "$@"; do
  echo "== $f"
  [ -r "$f" ] || fail "cannot read $f"
  errors "$f" || echo "(no output)"
  if [ -n "$diffrows" ]; then
    TMP=${TMP:-$(mktemp -d)}
    absolute "$f" | sed -E 's/^plugin[[:space:]].*$//' > "$TMP/without.beancount"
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
