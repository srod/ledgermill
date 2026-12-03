#!/bin/sh
# Print what bean-check says and what bean-query's prices table and PRINT list for the journals
# given, with the frames of a Python traceback dropped by run-ref.sh and a marker in their place.
# usage: spec/beancount/show-implicit.sh FILE...
# Cleaned for reading only: CRs and the padding spaces are dropped and the directory is cut from
# the file name.
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
# run-ref.sh says on stderr that it stripped a traceback; that line becomes the marker.
hide() {
  sed -E 's/^\[run-ref\.sh: Python source lines stripped.*/[traceback hidden]/'
}
clean() {
  tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//; s#[^,"]*/([^/,"]*\.beancount)#\1#'
}
# The rows of a query on stdout. Its stderr (load errors, a crash) is read for the traceback marker
# only, so a crash is not taken for an empty table.
query() {
  err=$(mktemp)
  "$ref" bean-query -f csv "$1" "$2" 2>"$err" | clean | tail -n +2
  hide <"$err" | grep -F '[traceback hidden]'
  rm -f "$err"
}
PRICES="SELECT date, currency, number(amount), currency(amount) FROM prices"
LINES="SELECT date, lineno, filename FROM entries WHERE type = 'price'"
for f in "$@"; do
  echo "== $f"
  echo "-- bean-check"
  "$ref" bean-check "$f" 2>&1 | hide | sed -E "s#[^ :]*/##" | grep -E '^[^ ]*:[0-9]+: |^<|hidden' || echo "(no output)"
  echo "-- prices: date,currency,number(amount),currency(amount)"
  query "$f" "$PRICES"
  echo "-- price entries: date,lineno,filename"
  query "$f" "$LINES"
done
