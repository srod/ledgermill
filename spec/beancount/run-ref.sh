#!/bin/sh
# Run a Beancount reference CLI (bean-check, bean-query, bean-format) without ever printing the
# frames of a Python traceback, which quote upstream source lines (CONTRIBUTING.md clean-room
# rules). Standard output and standard error stay separate, each passed through the same filter
# (a stream with nothing to drop comes out byte for byte), and the exit status is the tool's. The
# last line of a traceback, the exception that was raised, is kept; so is everything outside a
# traceback. A warning's message is kept and the source line under it dropped. `bean-python` is the
# Python that runs bean-check (from its shebang), for the few helpers that call the loader
# themselves.
# usage: spec/beancount/run-ref.sh <bean-check|bean-query|bean-format|bean-python> [args...]
set -eu

if [ $# -lt 1 ]; then
  echo "usage: $0 <bean-check|bean-query|bean-format|bean-python> [args...]" >&2
  exit 2
fi

# Set $found to the program that running NAME would start, or exit with the shell's status: 127 when there is none, 126
# when it is not executable. Left to `exec`, macOS sh gives 1 for the latter; `command -v` differs between shells too.
resolve() { # resolve NAME
  found=
  status=127
  case $1 in
    */*) dirs=${1%/*}/ ;; # the slash, or `/python` would leave no directory to look in
    *) dirs=$PATH ;;
  esac
  set -f
  IFS=:
  for dir in $dirs; do
    file=${dir:-.}/${1##*/}
    [ -f "$file" ] || continue
    status=126
    if [ -x "$file" ]; then
      found=$file
      break
    fi
  done
  unset IFS
  set +f
  [ -n "$found" ] && return
  if [ "$status" -eq 126 ]; then reason="not executable"; else reason="not found"; fi
  echo "run-ref.sh: $1: $reason" >&2
  exit "$status"
}

tool=$1
shift
case "$tool" in
  bean-check|bean-query|bean-format) ;;
  bean-python)
    resolve bean-check
    interp=$(sed -n '1s/^#![[:space:]]*//p' "$found")
    case "$interp" in */env\ *) interp=${interp#* } ;; esac
    tool=${interp%% *}
    ;;
  *)
    echo "run-ref.sh: refused tool '$tool' (expected bean-check, bean-query, bean-format or bean-python)" >&2
    exit 2
    ;;
esac
resolve "$tool"
tool=$found

out=$(mktemp)
err=$(mktemp)
kept=$(mktemp)
trap 'rm -f "$out" "$err" "$kept"' EXIT
# A tool that a signal kills must add nothing to either stream, and the shell reports it (with a path and a PID in bash):
# the subshell keeps that report out of "$err", the braces discard it. `||` also stops `set -e` here.
status=0
{ (exec "$tool" "$@" >"$out" 2>"$err") || status=$?; } 2>/dev/null

# A traceback runs from its header to the first line that does not start with a blank: the
# exception. An exception group's header and frames are indented (`  + Exception Group Traceback`,
# `  | ...`), so its whole report is dropped. A warning (`FILE:LINE: SomeWarning: message`) quotes
# its source line on the indented line under it; PYTHONWARNINGS can't silence it, as bean-check runs
# Python with -E. A loader error can carry the header on its own line, after the message
# (`<load>:0: Error applying plugin "x": Traceback (most recent call last):`): the message before
# the header is kept, the header and the frames are dropped. Only a header at the start of a line, or
# after a `: `, counts: a narration that merely ends in the same words does not. awk exits 10 when it
# dropped anything; else the original is printed, as awk adds a missing final newline to its copy.
stripped=0
strip() {
  rc=0
  # LC_ALL=C: in a UTF-8 locale macOS awk fails on bytes that are not UTF-8. The patterns are ASCII.
  LC_ALL=C awk '
    /^[[:space:]+|]*(Exception Group )?Traceback \(most recent call last\):[[:space:]]*$/ || /: (Exception Group )?Traceback \(most recent call last\):[[:space:]]*$/ {
      head = $0
      sub(/[[:space:]]*(Exception Group )?Traceback \(most recent call last\):[[:space:]]*$/, "", head)
      if (head ~ /[^[:space:]+|]/) print head
      tracing = 1; dropped = 1; next
    }
    tracing && /^[^[:space:]]/ { print; tracing = 0; next }
    warned && /^[[:space:]]/ { warned = 0; dropped = 1; next }
    { warned = 0 }
    !tracing && /^[^[:space:]].*:[0-9]+: [A-Za-z]*Warning: / { print; warned = 1; next }
    !tracing { print }
    END { exit dropped ? 10 : 0 }
  ' "$1" >"$kept" || rc=$?
  if [ "$rc" -eq 10 ]; then
    stripped=1
    cat "$kept"
  elif [ "$rc" -eq 0 ]; then
    cat "$1"
  else
    exit "$rc"
  fi
}

strip "$out"
strip "$err" >&2
if [ "$stripped" -eq 1 ]; then
  echo "[run-ref.sh: Python source lines stripped to preserve clean-room isolation; exit $status]" >&2
fi
exit "$status"
