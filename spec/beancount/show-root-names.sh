#!/bin/sh
# Print what bean-check says about the renamed-roots probes, the five names the loader ends with
# (the options name_assets, name_liabilities, name_equity, name_income, name_expenses), and the
# accounts of the postings bean-query lists.
# usage: spec/beancount/show-root-names.sh [FILE...]    (default: every root-names probe)
# Cleaned for reading only: the directory is cut from the file names, and so are the copies of the
# directive that bean-check prints under each error and the blank lines.
here="$(cd "$(dirname "$0")" && pwd)"
ref="$here/run-ref.sh"
if [ $# -eq 0 ]; then
  set -- "$here"/probes/root-names-*.beancount "$here"/probes/refused/root-names-*.beancount \
    "$here"/probes/refused/option-unknown.beancount
fi
for f in "$@"; do
  echo "== $(basename "$f")"
  "$ref" bean-check "$f" 2>&1 | grep -E '^[^ ]*:[0-9]+: ' | sed -E 's#^[^ :]*/##'
  "$ref" bean-python -c "
import sys
from beancount import loader
entries, errors, options = loader.load_file(sys.argv[1])
names = [options['name_' + k] for k in ('assets', 'liabilities', 'equity', 'income', 'expenses')]
print('names:', ' '.join(names), '| entries:', len(entries), '| errors:', len(errors))
" "$f"
  # The load errors bean-query repeats on stderr are bean-check's, shown above; a failing query shows here.
  rows=$("$ref" bean-query -f csv "$f" "SELECT date, account, number FROM postings" 2>/dev/null) \
    || echo "  bean-query failed"
  printf '%s\n' "$rows" | tr -d '\r' | sed -E 's/ +,/,/g; s/, +/,/g; s/ +$//' | grep -Ev '^(date,|$)' | sed 's/^/  /'
done
