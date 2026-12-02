#!/bin/sh
# Print what bean-check says about each journal (one line per error, the copy of the directive after
# it dropped, the frames of a Python traceback dropped by run-ref.sh and a marker in their place)
# and the `open` and `close` directives
# bean-query's PRINT lists, with the plugin's own ones among them.
# usage: spec/beancount/show-opens.sh FILE...
ref="$(cd "$(dirname "$0")" && pwd)/run-ref.sh"
# run-ref.sh says on stderr that it stripped a traceback; that line becomes the marker.
hide() {
  sed -E 's/^\[run-ref\.sh: Python source lines stripped.*/[traceback hidden]/'
}
for f in "$@"; do
  echo "== $f"
  echo "-- bean-check"
  "$ref" bean-check "$f" 2>&1 | hide | sed -E "s#[^ :]*/##" | grep -E '^[^ ]*:[0-9]+: |^<|^\[traceback hidden\]' || echo "(no output)"
  echo "-- open and close directives"
  "$ref" bean-query "$f" "PRINT" 2>&1 | hide | grep -E '^[0-9-]+ (open|close) |^\[traceback hidden\]' || echo "(no output)"
done
