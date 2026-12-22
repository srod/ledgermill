#!/bin/sh
# Print, as a markdown table, bean-check's verdict on every Beancount journal of the corpus, and for a rejected one the
# first error it printed (file name, line and message). Run from the repository root.
# usage: spec/beancount/verdicts.sh [FILE...]    (default: the whole corpus)
#        spec/beancount/verdicts.sh --write      replace everything from `## Output` on in check-verdicts.md
#        spec/beancount/verdicts.sh --check      fail if a journal of the corpus has no row there, or a row no journal
set -eu

ref=spec/beancount/run-ref.sh
note=spec/beancount/check-verdicts.md
fail() {
  echo "verdicts.sh: $*" >&2
  exit 1
}
[ -f "$ref" ] || fail "run from the repository root"

mode=
case ${1-} in
  --write|--check)
    mode=$1
    [ $# -eq 1 ] || fail "$mode takes no files: the note lists the whole corpus"
    grep -qx '## Output' "$note" || fail "no '## Output' heading in $note"
    shift
    ;;
esac

# The list is found, not spelled out, so that a new folder of probes is never missed. No name in it has a blank.
if [ $# -eq 0 ]; then
  probes=$(find spec/beancount/probes -name '*.beancount') || fail "cannot list the probes"
  list=$(printf '%s\n' harness/journals/app/*.beancount "$probes" | LC_ALL=C sort)
  set -f
  # shellcheck disable=SC2086 # split on purpose, one file per word
  set -- $list
  set +f
fi

rows=
new=
trap 'rm -f "$rows" "$new"' EXIT
trap 'exit 1' HUP INT TERM
rows=$(mktemp)

# Names only, so that CI can check them without the reference tools: a verdict that changed is not seen.
if [ "$mode" = --check ]; then
  sed -n '/^## Output$/,$s/^| `\([^`]*\)` |.*/\1/p' "$note" >"$rows"
  printf '%s\n' "$@" | diff "$rows" - >&2 ||
    fail "$note is not current (> has no row, < has a row but no journal): run spec/beancount/verdicts.sh --write"
  exit 0
fi

bin=$(command -v bean-check) || fail "bean-check: not found"
ROOT=$(pwd -P) # without symlinks, as in the paths bean-check prints
export ROOT

journals=0 accepted=0 rejected=0 crashed=0
for f in "$@"; do
  # bean-check names the accounts or tags of some messages in hash order, and its shebang runs Python with -E, which
  # ignores PYTHONHASHSEED. bean-python is the same interpreter without -E, so the seed holds.
  status=0
  err=$(PYTHONHASHSEED=0 "$ref" bean-python "$bin" "$f" 2>&1 >/dev/null) || status=$?
  first=
  if [ "$status" -eq 0 ]; then
    verdict=accepts
    accepted=$((accepted + 1))
  elif [ "$status" -eq 1 ]; then
    verdict=rejects
    rejected=$((rejected + 1))
    # Absolute paths into this checkout are cut to the file name, and the entries a duplicate's message dumps are
    # shortened to `...`: both differ from one machine to another.
    first=$(printf '%s\n' "$err" | awk '
      {
        root = ENVIRON["ROOT"] "/"
        while ((i = index($0, root)) > 0) {
          rest = substr($0, i + length(root))
          sub(/^([^\/ "\047:]*\/)*/, "", rest)
          $0 = substr($0, 1, i - 1) rest
        }
      }
      /^[^ :][^:]*:[0-9]+: / {
        sub(/Duplicate entry: .*/, "Duplicate entry: ...")
        sub(/[ \t]+$/, "")
        print
        exit
      }')
    [ -n "$first" ] || fail "bean-check rejects $f but printed no error line"
  elif [ "$status" -gt 128 ]; then
    verdict=crashes
    crashed=$((crashed + 1))
  else
    fail "bean-check exited $status on $f"
  fi
  journals=$((journals + 1))
  # A code span keeps `<load>` and `*` from being read as markup; a `|` ends a cell even inside one.
  F=$f VERDICT=$verdict FIRST=$first awk '
    function code(s,   fence, pad) {
      fence = "`"
      while (index(s, fence)) fence = fence "`"
      pad = index(s, "`") ? " " : ""
      gsub(/\|/, "\\|", s)
      return fence pad s pad fence
    }
    BEGIN {
      cell = ENVIRON["FIRST"] == "" ? "" : " " code(ENVIRON["FIRST"])
      print "| " code(ENVIRON["F"]) " | " ENVIRON["VERDICT"] " |" cell " |"
    }' >>"$rows"
done

table() {
  echo "$journals journals: $accepted accepted, $rejected rejected, $crashed crashed."
  echo
  echo '| Journal | Verdict | First error line |'
  echo '|---|---|---|'
  cat "$rows"
}

if [ -z "$mode" ]; then
  table
else
  new=$(mktemp "$note.XXXXXX")
  cp -p "$note" "$new" # mktemp's file is private to its owner; the note keeps its own mode
  {
    sed '/^## Output$/q' "$note"
    echo
    table
  } >"$new"
  mv "$new" "$note"
fi
