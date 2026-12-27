#!/bin/sh
# Run only the main journal of each include probe. See includes.md for the output columns.
set -eu
export LC_ALL=C

if [ "$#" -ne 0 ]; then
  printf 'Usage: %s\n' "$0" >&2
  exit 2
fi
for tool in hledger jq timeout; do
  command -v "$tool" >/dev/null || { printf 'Missing tool: %s\n' "$tool" >&2; exit 1; }
done

probes=$(cd "$(dirname "$0")/probes/includes" && pwd -P)
tmp=$(mktemp -d "${TMPDIR:-/tmp}/hledger-includes.XXXXXXXX")
trap 'rm -rf "$tmp"' 0
trap 'exit 1' HUP INT TERM

# Bound both cycle probes even on a reference version that recurses instead of rejecting them.
bounded() {
  timeout -s KILL 3 hledger --no-conf "$@"
}

show() (
  label=$1
  cd "$2"
  main=$3
  reason=${4:-}
  here=$(pwd -P)
  if [ ! -r "$main" ]; then
    printf 'Missing main journal: %s/%s\n' "$here" "$main" >&2
    exit 1
  fi
  printf '\n== %s ==\n' "$label"
  status=0
  bounded -f "$main" print -O json >"$tmp/stdout" 2>"$tmp/stderr" || status=$?
  if [ "$status" -eq 0 ] && [ -z "$reason" ] && [ ! -s "$tmp/stderr" ]; then
    jq -er --arg prefix "$here/" '.[] | [
      (.tsourcepos[0].sourceName | ltrimstr($prefix)), .tsourcepos[0].sourceLine,
      .tdate, .tdescription, .tpostings[0].paccount,
      (.tpostings[0].pamount[0] | .acommodity, .aquantity.decimalMantissa, .aquantity.decimalPlaces)
    ] | @tsv' "$tmp/stdout"
  elif [ "$status" -eq 1 ] && [ -n "$reason" ] && [ ! -s "$tmp/stdout" ] &&
      grep -q '^hledger: Error: ' "$tmp/stderr" && grep -Fq -- "$reason" "$tmp/stderr"; then
    awk -v prefix="$here/" -v reason="$reason" '
      /^hledger: Error: |^in file included from / || index($0, prefix) == 1 ||
      index($0, reason) || /^but the calculated balance is:/ {
        start = index($0, prefix)
        if (start) $0 = substr($0, 1, start - 1) substr($0, start + length(prefix))
        print
      }
    ' "$tmp/stderr"
    printf 'exit %s\n' "$status"
  else
    printf 'Unexpected result for %s (hledger status %s)\n' "$label" "$status" >&2
    exit 1
  fi
)

wildcard() {
  dir="$tmp/$1-$2"
  mkdir -p "$dir/parts"
  cp "$probes/wildcard/main.journal" "$dir/"
  cp "$probes/wildcard/parts/$1.journal" "$dir/parts/"
  cp "$probes/wildcard/parts/$2.journal" "$dir/parts/"
  show "wildcard (created $1 then $2)" "$dir" main.journal
}

bounded --version
show order "$probes/order" main.journal
show scope "$probes/scope" main.journal
wildcard z a
wildcard a z
show repeats "$probes/repeats" main.journal
show shared "$probes/shared" main.journal
show 'out of set' "$probes/out-of-set/supplied" main.journal
show 'empty glob' "$probes/empty-glob" main.journal 'No files were matched by:'
show missing "$probes/missing" main.journal 'No files were matched by:'
show 'rooted cycle' "$probes/rooted-cycle" main.journal 'This included file forms a cycle:'
show 'rootless cycle' "$probes/rootless-cycle" main.journal 'This included file forms a cycle:'
show 'child parse error' "$probes/findings/parse" main.journal 'This is not a valid date'
show 'child assertion failure' "$probes/findings/assertion" main.journal 'the asserted balance is:'

spellings="$probes/spellings"
for form in plain bang tab comment prefix; do
  show "spelling: $form" "$spellings" "$form-main.journal"
done
for form in quoted single-quoted bang-missing; do
  show "spelling: $form" "$spellings" "$form-main.journal" 'No files were matched by:'
done
show 'spelling: no path' "$spellings" no-path-main.journal 'include needs a file path'
show 'spelling: uppercase' "$spellings" uppercase-main.journal "unexpected 'I'"
