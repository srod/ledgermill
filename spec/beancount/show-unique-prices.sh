#!/bin/sh
# Print what bean-check says about the journals given, and what the plugin's errors hold, and the
# prices table of the journal and the line and file of each price entry. run-ref.sh drops the frames
# of a Python traceback, and any other line is cut to 150 characters; the directory is cut from the
# file names. Three parts:
#   -- bean-check: its error lines, in its order (the entries it prints under an error are left out)
#   -- errors:     the loader's list, one line per error in the list's order: where it points (the file
#                  and line of its source), its message, and what its `entry` holds, price entries as
#                  `date commodity number currency @line`, in the order the error lists them, any
#                  other entry as its kind and line (none: `-`)
#   -- prices, price entries: the prices table, then date, line and file of each price entry
# With -d, whether the plugin changed what bean-query lists: the postings, every entry (type, date,
# line) and the prices table of the journal and of the same journal with its unique_prices `plugin`
# lines blanked (the line numbers stay; other plugin lines stay) are compared, and `same` or the
# differing rows are printed. A missing file, or a reference tool that is not installed or crashes, stops the
# script with status 2 and a message on its standard error, not a clean-looking output.
# usage: spec/beancount/show-unique-prices.sh FILE...
#        spec/beancount/show-unique-prices.sh -d FILE...   also compare with and without the plugin lines
#        spec/beancount/show-unique-prices.sh -r FILE...   the files read as one ledger: the first is the root, an
#                                                          `include` line for each other is added at its end
#                                                          (several-files.md)
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
fail() { # fail MESSAGE: a reference tool that did not run is not a journal with nothing to say
  echo "show-unique-prices.sh: $*" >&2
  exit 2
}
usage() {
  echo "usage: show-unique-prices.sh [-d|-r] FILE..." >&2
  exit 2
}
cutname() { sed -E 's#[^ :",]*/([^/ :"]*\.beancount)#\1#g'; }
errors() { # errors FILE: bean-check's error lines; it exits 1 when it has any, so a higher status is a failure
  out=$("$ref" bean-check "$1" 2>&1) || { st=$?; [ "$st" -le 1 ] || fail "bean-check exited $st on $1"; }
  printf '%s\n' "$out" | tr -d '\r' | cutname | grep -E '^[^ ]*:[0-9]+: |^<|^\[run-ref' | cut -c1-150 | grep .
}
# The loader's errors, with the entries of each. The python reads nothing but the journal's own data.
LOADER='
import sys, os
from beancount import loader
from beancount.core import data
entries, errs, options = loader.load_file(sys.argv[1])
def one(e):
    if isinstance(e, data.Price):
        return "%s %s %s %s @%d" % (e.date, e.currency, e.amount.number, e.amount.currency, e.meta["lineno"])
    return "%s @%s" % (type(e).__name__, getattr(e, "meta", None) and e.meta.get("lineno"))
for x in errs:
    src = x.source or {}
    where = "%s:%s" % (os.path.basename(str(src.get("filename"))), src.get("lineno"))
    ent = x.entry
    if ent is None:
        held = "-"
    elif type(ent) in (list, tuple):  # an entry is a named tuple: not a list of entries
        held = "; ".join(one(e) for e in ent)
    else:
        held = one(ent)
    # An error of the loader may carry a traceback in its message: keep the text before it, as run-ref.sh does.
    msg = x.message.split("\n")[0]
    if "Traceback" in msg:
        msg = msg.split("Traceback")[0] + "[traceback hidden]"
    print("%s: %s [%s]" % (where, msg[:90], held))
'
loader() { # loader FILE: one line per error of the loader's list
  out=$("$ref" bean-python -c "$LOADER" "$1" 2>&1) || fail "the loader failed on $1: $(printf '%s\n' "$out" | tail -n 2 | tr '\n' ' ')"
  printf '%s\n' "$out" | tr -d '\r' | cutname | cut -c1-200
}
POSTINGS="SELECT date, flag, narration, account, number, currency, cost_number, cost_currency, cost_date, number(price), currency(price), lineno FROM postings"
ENTRIES="SELECT type, date, lineno FROM entries"
PRICES="SELECT date, currency, number(amount), currency(amount) FROM prices"
LINES="SELECT date, lineno, filename FROM entries WHERE type = 'price'"
clean() { tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//' | cutname; }
query() { # query FILE SQL: the rows of a query without its header; a crash of the tool is a failure
  out=$("$ref" bean-query -f csv "$1" "$2" 2>/dev/null) || fail "bean-query exited $? on $1"
  printf '%s\n' "$out" | clean | tail -n +2
}
rows() { # rows FILE: the postings, the entries and the prices, cleaned, header lines left in
  for q in "$POSTINGS" "$ENTRIES" "$PRICES"; do
    out=$("$ref" bean-query -f csv "$1" "$q" 2>/dev/null) || fail "bean-query exited $? on $1"
    printf '%s\n' "$out" | clean
  done
}
absolute() { # absolute FILE: its text with each relative include path made absolute, for a copy kept elsewhere
  dir=$(cd "$(dirname "$1")" && pwd)
  safe=$(printf '%s\n' "$dir" | sed 's/[\\&#]/\\&/g')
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
case "${1:-}" in
  -d|-r) [ $# -gt 1 ] || usage ;;
  *) [ $# -gt 0 ] || usage ;;
esac
case "$1" in
  -d) diffrows=1; shift ;;
  -r)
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
  echo "-- bean-check"
  errors "$f" || echo "(no output)"
  echo "-- errors: source, message, entries held"
  lines=$(loader "$f") || exit 2
  printf '%s\n' "$lines" | grep . || echo "(none)"
  echo "-- prices: date,currency,number(amount),currency(amount)"
  query "$f" "$PRICES"
  echo "-- price entries: date,lineno,filename"
  query "$f" "$LINES"
  if [ -n "$diffrows" ]; then
    TMP=${TMP:-$(mktemp -d)}
    absolute "$f" | sed -E 's/^plugin[[:space:]]+"beancount\.plugins\.unique_prices".*$//' > "$TMP/without.beancount"
    rows "$f" > "$TMP/with.txt"
    rows "$TMP/without.beancount" > "$TMP/without.txt"
    if diff "$TMP/with.txt" "$TMP/without.txt" > "$TMP/diff.txt"; then
      echo "-- postings, entries and prices with and without the unique_prices lines: same ($(wc -l < "$TMP/with.txt" | tr -d ' ') rows)"
    else
      echo "-- postings, entries and prices with and without the unique_prices lines: DIFFERENT"
      cat "$TMP/diff.txt"
    fi
  fi
done
