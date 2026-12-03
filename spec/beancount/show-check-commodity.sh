#!/bin/sh
# Print what bean-check says about the journals given: one line per error, cut to 150 characters (the blank line
# bean-check leaves after each error of this plugin, and the frames of a Python traceback, which run-ref.sh strips,
# are dropped; the file name is cut to its last part, and the two entries a duplicate's message prints are left out). Then, with -d, whether the plugin changed what bean-query
# lists: the postings, every entry (type, date, line) and the prices table of the journal and of the same journal
# with its `plugin` lines blanked (the line numbers stay) are compared, and `same` or the differing rows are
# printed. The query keeps neither the id nor the file name, which differ between two files. The copies are kept
# in a temporary folder, so each relative `include` path in them is made absolute. A missing file, or a reference
# tool that crashes or is not installed, stops the script with status 2 and a message on its standard error,
# instead of printing what looks like a clean file.
# usage: spec/beancount/show-check-commodity.sh FILE...
#        spec/beancount/show-check-commodity.sh -d FILE...   also compare the lists with and without the plugin lines
#        spec/beancount/show-check-commodity.sh -r FILE...   the files read as one ledger: the first is the root, an
#                                                            `include` line for each other is added at its end
#                                                            (several-files.md)
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
fail() { # fail MESSAGE: a reference tool that did not run is not a journal with nothing to say
  echo "show-check-commodity.sh: $*" >&2
  exit 2
}
usage() {
  echo "usage: show-check-commodity.sh [-d|-r] FILE..." >&2
  exit 2
}
errors() { # errors FILE: bean-check's errors, one line each; it exits 1 when it has any, so a higher status is a failure
  out=$("$ref" bean-check "$1" 2>&1) || { st=$?; [ "$st" -le 1 ] || fail "bean-check exited $st on $1"; }
  printf '%s\n' "$out" | sed -E "s#[^ :]*/##; s/(Duplicate entry:) .*/\1 .../" | grep -E '^[^ ]*:[0-9]+: |^<|^\[run-ref' | cut -c1-150 | grep .
}
POSTINGS="SELECT date, flag, narration, account, number, currency, cost_number, cost_currency, cost_date, number(price), currency(price), lineno FROM postings"
ENTRIES="SELECT type, date, lineno FROM entries"
PRICES="SELECT date, currency, number(amount), currency(amount) FROM prices"
rows() { # rows FILE: the postings, the entries and the prices, cleaned; the errors bean-query repeats on its standard error are left out
  for q in "$POSTINGS" "$ENTRIES" "$PRICES"; do
    out=$("$ref" bean-query -f csv "$1" "$q" 2>/dev/null) || fail "bean-query exited $? on $1"
    printf '%s\n' "$out" | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//'
  done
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
label=
case "$1" in
  -d|-r) [ $# -gt 1 ] || usage ;;
  *) [ $# -gt 0 ] || usage ;;
esac
case "$1" in
  -d) diffrows=1; shift ;;
  -r)
    # The header names the files as given, not the temporary root.
    shift
    label="$(basename "$1") (root)"
    first=$1
    shift
    for g in "$@"; do label="$label + $(basename "$g")"; done
    set -- "$first" "$@"
    for f in "$@"; do [ -r "$f" ] || fail "cannot read $f"; done
    TMP=$(mktemp -d)
    set -- "$(root "$@")" ;;
esac
for f in "$@"; do
  echo "== ${label:-$f}"
  [ -r "$f" ] || fail "cannot read $f"
  errors "$f" || echo "(no output)"
  if [ -n "$diffrows" ]; then
    TMP=${TMP:-$(mktemp -d)}
    absolute "$f" | sed -E 's/^plugin[[:space:]].*$//' > "$TMP/without.beancount"
    rows "$f" > "$TMP/with.txt"
    rows "$TMP/without.beancount" > "$TMP/without.txt"
    if diff "$TMP/with.txt" "$TMP/without.txt" > "$TMP/diff.txt"; then
      echo "-- postings, entries and prices with and without the plugin lines: same ($(wc -l < "$TMP/with.txt" | tr -d ' ') rows)"
    else
      echo "-- postings, entries and prices with and without the plugin lines: DIFFERENT"
      cat "$TMP/diff.txt"
    fi
  fi
done
