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

# A cycle must not hang the probe run.
bounded() {
  timeout -s KILL 3 hledger --no-conf "$@"
}

show() (
  label=$1
  cd "$2"
  main=$3
  reason=${4:-}
  # Anything after the reason goes to hledger, as further -f files.
  if [ "$#" -gt 3 ]; then shift 4; else shift 3; fi
  here=$(pwd -P)
  if [ ! -r "$main" ]; then
    printf 'Missing main journal: %s/%s\n' "$here" "$main" >&2
    exit 1
  fi
  printf '\n== %s ==\n' "$label"
  status=0
  bounded -f "$main" "$@" print -O json >"$tmp/stdout" 2>"$tmp/stderr" || status=$?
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

# Any report that must succeed quietly.
report() (
  label=$1
  cd "$2"
  shift 2
  printf '\n== %s ==\n' "$label"
  if ! bounded "$@" >"$tmp/stdout" 2>"$tmp/stderr" || [ -s "$tmp/stderr" ]; then
    printf 'Unexpected result for %s\n' "$label" >&2
    cat "$tmp/stderr" >&2
    exit 1
  fi
  cat "$tmp/stdout"
)

# File names that are awkward to keep in a repository are written here. Each file holds one
# transaction whose description is its own path, so a result lists the files that were read.
plant() {
  root=$1
  shift
  for name in "$@"; do
    mkdir -p "$(dirname "$root/$name")"
    printf '2026-05-01 %s\n    a  1 EUR\n    b\n' "$name" >"$root/$name"
  done
}

# Includes each target in turn from ROOT/probe-main and prints what was read, or the first error.
targets() (
  cd "$1"
  shift
  for target in "$@"; do
    printf 'include %s\n' "$target" >probe-main
    status=0
    bounded -f journal:probe-main print -O json >"$tmp/stdout" 2>"$tmp/stderr" || status=$?
    if [ "$status" -eq 0 ]; then
      # A timedot entry has no description; its account stands in.
      result=$(jq -r '[.[] | if .tdescription == "" then .tpostings[0].paccount else .tdescription end]
        | join(" | ")' "$tmp/stdout")
    elif [ "$status" -eq 1 ]; then
      result=$(awk -v prefix="$(pwd -P)/" '
        { while (start = index($0, prefix)) $0 = substr($0, 1, start - 1) substr($0, start + length(prefix)) }
        /:[0-9]+:[0-9]+:$/ { at = $0; sub(/^hledger: Error: /, "", at) }
        caret && NF { print "error at " at " " $0; exit }
        /^ +\| +\^/ { caret = 1 }
      ' "$tmp/stderr")
    else
      printf 'include %s: hledger status %s\n' "$target" "$status" >&2
      exit 1
    fi
    printf 'include %s => %s\n' "$target" "$result"
  done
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

marks="$probes/marks"
for form in main control up up-format restored again cleared sample-control; do
  show "marks: $form" "$marks" "$form.journal"
done
show 'marks: sample read with the inherited mark' "$marks" sample.journal 'Please include a decimal point'
report 'marks: two -f files that both include the mark' "$marks" -f start-a.journal -f start-b.journal \
  print -x
report 'marks: a later -f file' "$marks" -f up.journal -f plain.journal print -x
for form in inline format default decimal-mark own nested sibling; do
  show "marks: sample read again, $form" "$marks" "twice-$form.journal" 'Please include a decimal point'
done
report 'marks: sample read again after the child cleared the mark' "$marks" -f twice-cleared.journal print
show 'marks: a later -f file reads the sample again' "$marks" start-resample.journal \
  'Please include a decimal point' -f resample-other.journal
report 'marks: an earlier -f file leaves no mark' "$marks" \
  -f start-pointed.journal -f start-resample.journal print

types="$probes/account-types"
for form in later-line from-child to-child siblings default-names; do
  show "account types: $form" "$types" "$form.journal"
done
show 'account types: none' "$types" none.journal 'transaction is unbalanced.'
show 'account types: default names replaced' "$types" default-replaced.journal 'transaction is unbalanced.'
# The declaring file is given with -f, not included: it does not reach the other file.
show 'account types: separate -f files' "$types" declare.journal 'transaction is unbalanced.' -f swap.journal

prices="$probes/prices"
for form in order order-back; do
  report "prices: $form" "$prices" -f "$form.journal" prices
  report "prices: $form, valued" "$prices" -f "$form.journal" bal assets --value=2026-05-02,EUR -N
done
report 'prices: child scope' "$prices" -f scope.journal prices
report 'prices: inherited scope' "$prices" -f inherit.journal prices
report 'prices: leaked mark' "$prices" -f mark.journal bal assets --value=2026-05-02,EUR -N

report 'declared payees' "$probes/declarations" -f main.journal payees --declared
report 'declared tags' "$probes/declarations" -f main.journal tags --declared

balances="$probes/balances"
for form in ties assign posting-date; do
  show "balances: $form" "$balances" "$form.journal"
done
show 'balances: ties, wrong total' "$balances" ties-wrong.journal 'the asserted balance is:'

errors="$probes/errors"
for form in parse-parent-early parse-parent-late parse-then-missing parse-then-cycle; do
  show "errors: $form" "$errors" "$form.journal" 'This is not a valid date'
done
show 'errors: missing-then-parse' "$errors" missing-then-parse.journal 'No files were matched by:'
show 'errors: cycle-then-parse' "$errors" cycle-then-parse.journal 'forms a cycle:'
show 'errors: unbalanced-then-missing' "$errors" unbalanced-then-missing.journal 'No files were matched by:'
show 'errors: unbalanced-then-parse' "$errors" unbalanced-then-parse.journal 'This is not a valid date'
for form in unbalanced-parent-first unbalanced-child-first assertion-then-unbalanced; do
  show "errors: $form" "$errors" "$form.journal" 'transaction is unbalanced.'
done
for form in assertion-dates assertion-tie-parent assertion-tie-child; do
  show "errors: $form" "$errors" "$form.journal" 'the asserted balance is:'
done

for form in main dot through; do
  show "self include: $form" "$probes/self" "$form.journal"
done

lines="$probes/lines"
for form in indented-comment indented-blank in-comment open-comment open-apply child-ends-apply \
  child-ends-alias alias-runs-over-include alias-inside-child; do
  show "lines: $form" "$lines" "$form.journal"
done
for form in indented-text indented-posting splits-transaction; do
  show "lines: $form" "$lines" "$form.journal" 'expecting newline'
done
show 'lines: indented-after-missing' "$lines" indented-after-missing.journal 'No files were matched by:'
show 'lines: indented-after-bad-child' "$lines" indented-after-bad-child.journal 'This is not a valid date'
show 'lines: ends-transaction' "$lines" ends-transaction.journal 'transaction is unbalanced.'
show 'lines: open-alias' "$lines" open-alias.journal "expecting '='"

# Bytes that an editor would normalise.
bytes="$tmp/bytes"
plant "$bytes" child.journal
printf 'include child.journal' >"$bytes/no-newline.journal"
printf 'include child.journal ; note\r\n2026-05-02 parent\r\n    a  1 EUR\r\n    b\r\n' >"$bytes/crlf.journal"
printf '\357\273\2772026-05-01 bom\n    a  1 EUR\n    b\n' >"$bytes/bom.journal"
: >"$bytes/empty.journal"
printf '\n== bytes ==\n'
for form in no-newline crlf; do
  bounded -f "$bytes/$form.journal" print -O json | jq -r '[.[].tdescription] | join(" | ")'
done
targets "$bytes" bom.journal empty.journal 'child.journal   '

# Wildcards.
names="$tmp/names"
plant "$names" p/10.journal p/9.journal p/B.journal 'p/[k].journal' 'p/].journal' p/a-b.journal \
  p/a.journal p/ab.journal p/z.journal 'p/{a,b}.journal' p/é.journal p/x01.journal p/x1.journal \
  p/x2.journal p/x10.journal p/a/x.journal p/sub/c.journal p/sub/deep/d.journal p/n.txt p/noext
printf '\n== wildcard forms ==\n'
targets "$names" 'p/*.journal' 'p/?.journal' 'p/[ab].journal' 'p/[a-c].journal' 'p/[!a].journal' \
  'p/[^a].journal' 'p/[]a].journal' 'p/[!]a].journal' 'p/[-a].journal' 'p/{a,b}.journal' \
  'p/\[k\].journal' 'p/[k.journal' 'p/[].journal' 'p/[z-a].journal' 'p/x<1-10>.journal' \
  'p/x<1->.journal' 'p/x<10-1>.journal' 'p/x<a-b>.journal' 'p/<.journal' 'p/**' 'p/*' 'p/***.journal' \
  'p/**.journal' 'p/**/*.journal' 'p/**/c.journal' 'p/s**.journal' 'p/*/*.journal' './p//a.journal' \
  'p/sub/../a.journal'

classes="$tmp/classes"
plant "$classes" k.journal '[k].journal' x.journal
printf '\n== one-character classes ==\n'
targets "$classes" '[k].journal' '[[]k].journal' '[k]*.journal' '[x].journal' '[xx].journal' \
  '[x-x].journal' '[x].journa?'
rm "$classes/[k].journal"
targets "$classes" '[k].journal'

hidden="$tmp/hidden"
plant "$hidden" a.journal .h.journal d/.h2.journal d/x.journal .hd/g.journal d/.in/y.journal \
  d/.in/.z.journal d/e/.in2/w.journal d/e/v.journal
printf '\n== hidden names ==\n'
targets "$hidden" '*.journal' '?h.journal' '[!a]h.journal' '.?.journal' 'd/.*.journal' '*/*.journal' \
  '.hd/*.journal' '**.journal' '**/*.journal' 'd/**/*.journal' 'd/**.journal' '**/.*.journal' \
  '**/y.journal' 'd/**/y.journal' '**/g.journal' 'd/.*/*.journal'

order="$tmp/sorting"
plant "$order" p/a/x.journal p/a-b/x.journal p/a.d/x.journal p/aa/x.journal p/a.journal p/é.journal \
  'p/～.journal' p/😀.journal
printf '\n== sorting ==\n'
targets "$order" 'p/**/*.journal'

stars="$tmp/stars"
plant "$stars" a.journal n.txt d/b.journal d/e/f.journal
printf '\n== bare stars ==\n'
# probe-main is in the tree and matches too; a file skips itself.
targets "$stars" '*' '**' '**/' '**/*' 'd/**'

kinds="$tmp/kinds"
plant "$kinds" noext t.txt j.hledger d.csv upper.CSV d.tsv d.ssv d.rules d.timeclock as.timedot \
  d.journal 'foo:d.journal' p/a.txt café.journal
printf '2026-05-01\nwork 1\n' >"$kinds/t.timedot"
printf '\n== names, extensions, prefixes ==\n'
targets "$kinds" noext t.txt j.hledger d.csv upper.CSV d.tsv d.ssv d.rules d.timeclock t.timedot \
  journal:d.csv journal:as.timedot timedot:d.journal csv:d.journal foo:d.journal 'journal:p/*.txt' p p/ \
  '?' café.journal

# Which file a wildcard may reach again.
loops="$tmp/loops"
plant "$loops" z.journal
printf 'include *.journal\n' >"$loops/self.journal"
printf '\n== wildcard matching its own file ==\n'
targets "$loops" self.journal
rm "$loops/z.journal"
targets "$loops" self.journal
mkdir "$loops/two" "$loops/up"
printf 'include *.journal\n' >"$loops/two/a.journal"
printf 'include *.journal\n' >"$loops/two/b.journal"
printf 'include *.journal\n' >"$loops/up/c.journal"
printf 'include up/c.journal\n' >"$loops/outer.journal"
printf 'include ../*.journal\n' >"$loops/up/d.journal"
targets "$loops" 'two/a.journal' up/d.journal
printf '\n== wildcard matching a finished sibling ==\n'
plant "$tmp/again" d.journal e.journal
printf 'include e.journal\ninclude [de].journal\n' >"$tmp/again/both.journal"
targets "$tmp/again" both.journal

# Forms found while comparing random patterns.
odd="$tmp/odd"
plant "$odd" p/a p/1 p/: 'p/]' 'p/[' p/- p/! p/x1 p/x d/b.j d/.x.j d/e/c.j d/e/.y.j d/e/f/g.j d/e/f/.z.j
printf '\n== more classes, numbers and dots ==\n'
targets "$odd" 'p/[[:digit:]]' 'p/[[:alpha:]]' 'p/[[:bogus:]]' 'p/[!-a]' 'p/[x/]*' 'p/x<a-b>' 'p/x<1>' \
  'p/x<->' 'p/*/../a' 'd/*/../b.j' '**.j' '**/**/*.j' '**/*/**.j' '**/e/**.j'

# Two directories after `**/` can reach into the name of the starting directory (`after`); three
# stars are invalid inside brackets too.
after="$tmp/after"
plant "$after" b.j x/b.j 1/x/b.j d/x/b.j d/e/x/b.j x/y/b.j
printf '\n== directories after two stars ==\n'
targets "$after" '*/x/b.j' '**/x/b.j' '**/*/x/b.j' '**/?/x/b.j' '**/after/x/b.j' '**/after/b.j' \
  '**/x*/x/b.j' 'q/[***]'

# A cycle is found before the matches that sort ahead of it are read.
printf '\n== wildcard cycle and parse error ==\n'
mkdir -p "$tmp/first/sub"
printf 'include sub/inc.journal\n' >"$tmp/first/top.journal"
printf 'include ../*.journal\n' >"$tmp/first/sub/inc.journal"
printf 'not a journal\n' >"$tmp/first/a.journal"
targets "$tmp/first" top.journal
