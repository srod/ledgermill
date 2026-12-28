#!/bin/sh
# Run only the main journal of each include probe. See includes.md for queries and output.
set -eu
export LC_ALL=C

if [ "$#" -ne 0 ]; then
  printf 'Usage: %s\n' "$0" >&2
  exit 2
fi

fail() {
  printf 'show-includes.sh: %s\n' "$*" >&2
  exit 1
}

for tool in bean-check bean-query timeout; do
  command -v "$tool" >/dev/null || fail "$tool not found"
done
base=$(cd "$(dirname "$0")" && pwd -P)
ref="$base/run-ref.sh"
probes="$base/probes/includes"
probe_prefix=$probes
tmp=$(mktemp -d "${TMPDIR:-/tmp}/beancount-includes.XXXXXXXX")
trap 'rm -rf "$tmp"' 0
trap 'exit 1' HUP INT TERM
tmp=$(cd "$tmp" && pwd -P)
# Keep run-ref.sh buffers under our cleanup trap even if timeout kills it.
TMPDIR=$tmp
export TMPDIR

bounded() {
  timeout -s KILL 5 "$ref" "$@"
}

clean() {
  PREFIX=$prefix awk '{
    gsub(/\r$/, "")
    prefix = ENVIRON["PREFIX"] "/"
    while ((i = index($0, prefix)) > 0)
      $0 = substr($0, 1, i - 1) substr($0, i + length(prefix))
    print
  }'
}

findings() {
  # The entry excerpts below the diagnostics are indented.
  awk '/^[^[:space:]]/' "$1" | clean
}

show() (
  label=$1 dir=$2 main=$3 kind=$4
  shift 4
  prefix=$probe_prefix
  cd "$dir"
  [ -f "$main" ] && [ -r "$main" ] || fail "$label: missing or unreadable main journal ($main)"
  printf '\n== %s ==\n' "$label"

  status=0
  bounded bean-check "$main" >"$tmp/check.out" 2>"$tmp/check.err" || status=$?
  [ ! -s "$tmp/check.out" ] || fail "$label: unexpected bean-check stdout"
  if [ "$#" -eq 0 ]; then
    [ "$status" -eq 0 ] && [ ! -s "$tmp/check.err" ] || fail "$label: expected clean check (exit $status)"
  else
    [ "$status" -eq 1 ] || fail "$label: expected a finding (bean-check exit $status)"
  fi
  findings "$tmp/check.err" >"$tmp/findings"
  for reason do
    grep -Fq -- "$reason" "$tmp/findings" || fail "$label: missing finding: $reason"
  done
  if grep -qvE '^[^[:space:]].*:[0-9]+: ' "$tmp/findings"; then
    fail "$label: unexpected bean-check diagnostic format"
  fi
  printf 'bean-check exit %s\n' "$status"
  awk '{print}' "$tmp/findings"

  case $kind in
    transactions)
      query="SELECT date, filename, lineno, narration, tags FROM entries WHERE type = 'transaction'"
      header=date,filename,lineno,narration,tags
      ;;
    accounts)
      query='SELECT filename, lineno, account, narration FROM postings'
      header=filename,lineno,account,narration
      ;;
    sale)
      query="SELECT filename, lineno, number, cost_number FROM postings WHERE narration = 'Sell compass' AND account = 'Assets:Compass'"
      header=filename,lineno,number,cost_number
      ;;
    *) fail "$label: unknown query ($kind)" ;;
  esac
  bounded bean-query -f csv "$main" "$query" >"$tmp/query.out" 2>"$tmp/query.err" ||
    fail "$label: bean-query exited $?"
  if [ -s "$tmp/query.err" ]; then
    findings "$tmp/query.err" >"$tmp/query-findings"
    cmp -s "$tmp/findings" "$tmp/query-findings" || fail "$label: unexpected bean-query diagnostics"
  fi
  clean <"$tmp/query.out" >"$tmp/rows"
  IFS= read -r first <"$tmp/rows" && [ "$first" = "$header" ] || fail "$label: missing $kind CSV header"
  awk '{print}' "$tmp/rows"
)

wildcard() (
  dir="$tmp/wildcard-$1-$2"
  mkdir -p "$dir/parts"
  cp "$probes/wildcard/main.bean" "$dir/"
  cp "$probes/wildcard/parts/$1.bean" "$dir/parts/"
  cp "$probes/wildcard/parts/$2.bean" "$dir/parts/"
  printf '\nDirectory order after creating %s.bean then %s.bean (ls -1f):\n' "$1" "$2"
  listing=$(ls -1f "$dir/parts")
  printf '%s\n' "$listing" | grep '\.bean$'
  probe_prefix=$dir
  show "wildcard ($1 then $2)" "$dir" main.bean transactions

  # Keep the root, target files, dates and lines fixed; force only the traversal order.
  {
    awk 'NR < 3' "$probes/wildcard/main.bean"
    printf 'include "parts/%s.bean"\n' "$1" "$2"
  } >"$dir/main.bean"
  show "explicit includes ($1 then $2)" "$dir" main.bean transactions
  paths=$(awk -F, 'NR > 1 { print $2 }' "$tmp/rows")
  [ "$paths" = "$(printf 'parts/%s.bean\n' "$1" "$2")" ] || fail 'explicit include tie order changed'
)

marker() {
  printf '2034-05-03 * "%s"\n  Assets:Drawer  1 EUR\n  Equity:Drawer\n' "$1"
}

pattern() (
  directive=$1
  shift
  printf '2034-05-01 open Assets:Drawer\n2034-05-01 open Equity:Drawer\n%s\n' \
    "$directive" >"$probe_prefix/main.bean"
  show "$directive" "$probe_prefix" main.bean transactions "$@"
)

globs() (
  probe_prefix="$tmp/globs"
  cd "$tmp"
  mkdir -p globs/parts/shelf1/deep globs/parts/shelf2 globs/parts/shelf3 globs/parts/.shelf
  cd globs
  for path in parts/a parts/b parts/c parts/aa parts/.a 'parts/[tag]' 'parts/[open' \
      parts/shelf1/a parts/shelf1/b parts/shelf1/deep/a parts/shelf2/a parts/shelf3/a parts/.shelf/a; do
    marker "$path" >"$path.bean"
  done
  pattern 'include "parts/*.bean"'
  pattern 'include "parts/*/*.bean"'
  pattern 'include "parts/**/*.bean"'
  pattern 'include "parts/**.bean"'
  pattern 'include "parts/shelf[1-2]/[!b].bean"'
  pattern 'include "parts/[a].bean"'
  pattern 'include "parts/?.bean"'
  pattern 'include "parts/.*.bean"'
  pattern 'include "parts/.*/?.bean"'
  pattern 'include "parts/[.]a.bean"' 'does not match any files'
  pattern 'include "parts/[[]tag].bean"'
  pattern 'include "parts/[open.bean"'
)

escaped_paths() (
  probe_prefix="$tmp/escaped"
  mkdir "$probe_prefix"
  cd "$probe_prefix"
  marker 'Quote and semicolon in name' >'quote"; room.bean'
  marker 'Backslash in name' >'back\slash.bean'
  marker 'Without backslash' >plainq.bean
  marker 'With backslash' >'plain\q.bean'
  marker 'Tab in name' >"$(printf 'room\treceipt.bean')"
  marker 'Literal star' >'star*.bean'
  marker 'Other star match' >starfish.bean
  pattern 'include "quote\"; room.bean" ; comment'
  pattern 'include "back\\slash.bean"'
  pattern 'include "plain\q.bean"'
  pattern 'include "room\treceipt.bean"'
  pattern 'include "star\*.bean"'
  pattern 'include "star[*].bean"'
)

self_match() (
  probe_prefix="$tmp/self"
  mkdir "$probe_prefix"
  cd "$probe_prefix"
  for target in main.bean '*.bean'; do
    printf '2034-05-01 open Assets:Drawer\n2034-05-01 open Equity:Drawer\ninclude "%s"\n' "$target" >main.bean
    marker 'Main only' >>main.bean
    show "self match ($target)" "$probe_prefix" main.bean transactions 'Duplicate filename parsed'
  done
)

bounded bean-check --version
bounded bean-query --version
show order "$probes/order" main.bean transactions
show 'scope of tags and dated directives' "$probes/scope" main.bean transactions
show 'scope of account names' "$probes/scope" names-main.bean accounts
show 'root settings' "$probes/controls" root-main.bean sale
show 'child settings' "$probes/controls" child-main.bean sale \
  'Ambiguous matches' "unknown account 'Expenses:Repairs'"
show 'child balance finding' "$probes/findings" main.bean transactions 'Balance failed'
show 'child parse finding' "$probes/findings/parse" main.bean transactions 'Invalid token'
wildcard z a
wildcard a z
globs
escaped_paths
self_match
show 'empty glob' "$probes/empty-glob" main.bean transactions 'does not match any files'
show missing "$probes/missing" main.bean transactions 'does not match any files'
show repeats "$probes/repeats" main.bean transactions 'Duplicate filename parsed'
show 'shared target' "$probes/shared" main.bean transactions 'Duplicate filename parsed'
show 'rooted cycle' "$probes/rooted-cycle" main.bean transactions 'Duplicate filename parsed'
show 'rootless cycle' "$probes/rootless-cycle" main.bean transactions 'Duplicate filename parsed'
show 'out of set: target on disk' "$probes/out-of-set/supplied" main.bean transactions
mkdir -p "$tmp/supplied-only/out-of-set/supplied"
cp "$probes/out-of-set/supplied/main.bean" "$tmp/supplied-only/out-of-set/supplied/"
(
  probe_prefix="$tmp/supplied-only"
  show 'out of set: only supplied main on disk' "$tmp/supplied-only/out-of-set/supplied" \
    main.bean transactions 'does not match any files'
)

spellings="$probes/spellings"
for form in double tab comment bang bang-missing; do
  show "spelling: $form" "$spellings" "$form-main.bean" transactions
done
for form in unquoted single uppercase; do
  show "spelling: $form" "$spellings" "$form-main.bean" transactions 'Invalid token'
done
for form in no-path prefix indented; do
  show "spelling: $form" "$spellings" "$form-main.bean" transactions 'syntax error'
done
