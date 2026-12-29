#!/bin/sh
# Reproduce leafonly's diagnostics and check whether it changes the queried entries or postings.
set -eu
export LC_ALL=C
spec=$(CDPATH='' cd -- "$(dirname "$0")" && pwd)
ref=$spec/run-ref.sh
probes=$spec/probes
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' HUP INT TERM

error_lines() {
  awk 'match($0, /^([^[:space:]].*\.beancount|<[^>]+>):[0-9]+: /) {
    source = substr($0, 1, RLENGTH)
    message = substr($0, RLENGTH + 1)
    sub(/^.*\//, "", source)
    sub(/^File does not exist: ".*\//, "File does not exist: \"", message)
    sub(/^Duplicate entry: .*/, "Duplicate entry: ...", message)
    print source message
  }'
}

check() {
  status=0
  out=$("$ref" bean-check "$1" 2>&1) || status=$?
  printf '%s\n' "$out" | error_lines
  printf 'bean-check exit %s\n' "$status"
  if [ "$status" -gt 1 ]; then
    printf '%s\n' "$out" >&2
    exit 2
  fi
}

query() {
  if ! "$ref" bean-query -f csv "$1" "$2" >"$tmp/query.csv" 2>"$tmp/query.err"; then
    cat "$tmp/query.err" >&2
    exit 2
  fi
  tr -d '\r' <"$tmp/query.csv"
}

"$ref" bean-check --version
"$ref" bean-query --version
for f in "$probes"/leafonly*.beancount "$probes"/refused/leafonly-config.beancount \
  "$probes"/several-files/leafonly*.beancount; do
  printf '\n== %s\n' "${f##*/}"
  check "$f"
done

main=$probes/leafonly.beancount
control=$tmp/leafonly.beancount
# Keep the line numbers so that the entry and posting locations can be compared.
sed 's/^plugin "beancount\.plugins\.leafonly"$//' "$main" >"$control"
printf '\n== leafonly.beancount without the plugin line\n'
check "$control"

for table in entries postings; do
  case $table in
    entries) sql='SELECT type, date, lineno FROM entries' ;;
    postings) sql='SELECT date, flag, narration, account, number, currency, lineno FROM postings' ;;
  esac
  query "$main" "$sql" >"$tmp/with.csv"
  if [ "$table" = postings ]; then
    printf '%s\n' '-- bean-query stderr with leafonly'
    error_lines <"$tmp/query.err"
  fi
  query "$control" "$sql" >"$tmp/without.csv"
  diff -u "$tmp/without.csv" "$tmp/with.csv"
  printf '%s with and without leafonly: same (%s rows)\n' "$table" "$(awk 'END {print NR - 1}' "$tmp/with.csv")"
done

printf '\n== leafonly-directives.beancount padding postings\n'
query "$probes/leafonly-directives.beancount" "SELECT flag, account, number, currency FROM postings WHERE flag = 'P'"
