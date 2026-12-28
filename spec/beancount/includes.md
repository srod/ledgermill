# Including Beancount files

Reference: `bean-check` from Beancount 3.2.3 and `bean-query` from beanquery 0.2.0.
Observed on macOS arm64 with APFS on 2026-12-27. The rules below describe these reference runs,
not how a caller-supplied file set chooses a root or resolves a glob.

## Run the probes

The original `.bean` journals are in [probes/includes](probes/includes/), outside the flat corpus.
The script creates the component, escape and self-match journals in a temporary directory.
From the repository root, run:

```sh
spec/beancount/show-includes.sh
```

The script needs `bean-check`, `bean-query`, and `timeout`. It runs each tool's `--version`
and the commands below through [run-ref.sh](run-ref.sh), with a five-second hard limit per
invocation. `REF` is the absolute path to that wrapper. Each check or query runs in the main
journal's directory and takes only that journal as input. No included journal is passed
separately.

```sh
"$REF" bean-check "$MAIN"
"$REF" bean-query -f csv "$MAIN" \
  "SELECT date, filename, lineno, narration, tags FROM entries WHERE type = 'transaction'"
```

The account-name and booking cases use these queries in place of the transaction query:

```sh
"$REF" bean-query -f csv "$MAIN" 'SELECT filename, lineno, account, narration FROM postings'
"$REF" bean-query -f csv "$MAIN" \
  "SELECT filename, lineno, number, cost_number FROM postings WHERE narration = 'Sell compass' AND account = 'Assets:Compass'"
```

The script prints the check status, diagnostic lines without the indented entry excerpts,
and the CSV rows in query order. It shortens paths relative to the probe directory. A CSV
header with no rows means the query found no matching entries. Some rejected journals still
return rows, so use `bean-check` for the acceptance verdict.

## Rule and output

### Order and original locations

A relative include resolves from the directory of the file that contains it. In
[`order`](probes/includes/order/), main includes `branch/z-first.bean` and `a-sibling.bean` in
that order. The first child includes `./deep/middle.bean`, a path that exists only relative to
the child. The check exits 0. The transaction query gives these rows, with paths relative to
`order/`:

| Date | Header | Narration |
| --- | --- | --- |
| 2034-05-07 | `branch/deep/middle.bean:9` | Nested earlier date |
| 2034-05-08 | `a-sibling.bean:1` | Sibling earlier line |
| 2034-05-08 | `main.bean:5` | Main before includes |
| 2034-05-08 | `branch/z-first.bean:5` | First child tie |
| 2034-05-08 | `a-sibling.bean:5` | Sibling tie |
| 2034-05-08 | `branch/deep/middle.bean:5` | Nested tie |
| 2034-05-08 | `main.bean:11` | Main after includes |

Transaction rows keep their own header locations. They sort by date, then by header line,
regardless of the source file. On the shared date and line, main comes first, then its two
children in include order, then the grandchild. That matches breadth-first discovery for this
tree. The grandchild does not appear immediately after its parent, and the sibling does not
sort ahead of the first child by filename.

Two controls use the journals written by the public Rust tests, on the same reference versions:

- `fifo_books_a_siblings_lot_before_a_grandchilds_tied_lot`: `bean-check` exits 0. The posting
  query above, with narration `Sale`, gives `main.bean:7` at cost 10, not the grandchild's 14.
  The purchases tie on both date and line, so the sibling's lot is available first for FIFO.
- `later_starts_are_discovered_after_the_first_roots_direct_includes`: append
  `include "later.bean"` to `main.bean` in a reference copy. `bean-check` exits 0.
  `bean-query -f csv "$MAIN" 'SELECT filename, lineno FROM entries WHERE type = "price"'`
  lists `main.bean`, `first.bean`, `later.bean`, `deep.bean`, `later-leaf.bean`, all on line 2.
  Run both commands through `run-ref.sh` as above.

[`findings/main.bean`](probes/includes/findings/main.bean) and
[`findings/parse/main.bean`](probes/includes/findings/parse/main.bean) each exit 1. The check
points at the original included file in both cases:

```text
findings/child.bean:5: Balance failed for 'Assets:Box': expected 8 EUR != accumulated 5 EUR (3 too little)
findings/parse/child.bean:2: Invalid token: 'nonsense'
```

The failing balance sees 2 EUR from main and 3 EUR from the child. Both transactions remain
in the query. The separate parse probe has no transaction rows.

### Directive scope

Dated directives apply across files. In [`scope/main.bean`](probes/includes/scope/main.bean),
main opens `Assets:Jar` and the child opens `Equity:Counters`. Both files transact on both
accounts. The child's balance sees main's earlier 2 EUR, and main's later balance sees
12 EUR across both files. The check exits 0.

The active `pushtag` in main does not tag the included transactions. The child can push a
local tag. After the include, main still has its own tag. The query shows:

| Header | Tag |
| --- | --- |
| `scope/main.bean:4` | `main` |
| `scope/child.bean:4` | none |
| `scope/child.bean:8` | `child` |
| `scope/main.bean:9` | `main` |

Some options affect parsing within their own file. In
[`scope/names-main.bean`](probes/includes/scope/names-main.bean), main changes `name_assets`
to `Holdings` and the child changes `name_expenses` to `Outlays`. The child still parses
`Assets:ChildJar`. Main still parses `Expenses:Receipts` after the include. The check exits 0
and the query returns these postings:

```text
scope/names-child.bean,6,Assets:ChildJar,Child account names
scope/names-child.bean,7,Outlays:Supplies,Child account names
scope/names-main.bean,7,Holdings:Jar,Main account names
scope/names-main.bean,8,Expenses:Receipts,Main account names
```

Ledger-wide settings in the tested pair come from the root. Both
[`controls`](probes/includes/controls/) mains reach the same `activity.bean`. When main sets
`booking_method` to `FIFO` and enables `auto_accounts`, the check exits 0. The sale posting
is `controls/activity.bean,10,-1,10`: it uses the first 10 EUR lot. The transaction using
unopened `Expenses:Repairs` passes validation.

When only the included `settings.bean` sets the option and plugin, even though it also
includes `activity.bean`, the check exits 1. It reports `Ambiguous matches` at
`controls/activity.bean:9` and `Invalid reference to unknown account 'Expenses:Repairs'` at
`controls/activity.bean:12`. There is no booked sale row. This tests that option and plugin,
not every option a file can set.

### Glob order

In [`wildcard`](probes/includes/wildcard/), `parts/*.bean` matches two files with transactions
on the same date and header line. The script copies the fixtures into fresh directories
in opposite creation orders. It prints each directory's enumeration with `ls -1f` before
loading main. These are the observed orders:

| Creation order | Directory order | Query order |
| --- | --- | --- |
| `z.bean`, `a.bean` | `z.bean`, `a.bean` | `Z match`, `A match` |
| `a.bean`, `z.bean` | `z.bean`, `a.bean` | `Z match`, `A match` |

Both checks exit 0. The query follows directory order in these runs, not lexical order or
necessarily creation order. The directory's order can differ on another filesystem.

In each copy the script replaces the wildcard at the end of `main.bean` with two literal
includes, in the order the files were created. Nothing else in the journals changes.
Both checks exit 0; the transactions still share date `2034-05-03` and line 1:

| Explicit includes | Query order |
| --- | --- |
| `parts/z.bean`, `parts/a.bean` | `Z match`, `A match` |
| `parts/a.bean`, `parts/z.bean` | `A match`, `Z match` |

This controls the tie independently of directory order. The supplied set uses
[manifest order within each wildcard](../includes.md#beancount-includes), not disk enumeration.

### Glob components

The script's `globs` function makes journals with one transaction each on the same date
and line. It rewrites the include for each run. These are the query's file sets, omitting
the common `parts/` prefix and `.bean` suffix. This table makes no claim about row order.

| Include path | `bean-check` exit | Files in the query |
| --- | --- | --- |
| `parts/*.bean` | 0 | `a`, `b`, `c`, `aa`, `[tag]`, `[open` |
| `parts/*/*.bean` | 0 | `shelf1/a`, `shelf1/b`, `shelf2/a`, `shelf3/a` |
| `parts/**/*.bean` | 0 | Both preceding sets, plus `shelf1/deep/a` |
| `parts/**.bean` | 0 | Same as `parts/*.bean` |
| `parts/shelf[1-2]/[!b].bean` | 0 | `shelf1/a`, `shelf2/a` |
| `parts/[a].bean` | 0 | `a` |
| `parts/?.bean` | 0 | `a`, `b`, `c` |
| `parts/.*.bean` | 0 | `.a` |
| `parts/.*/?.bean` | 0 | `.shelf/a` |
| `parts/[.]a.bean` | 1 | None; `<load>:0: File glob "parts/[.]a.bean" does not match any files` |
| `parts/[[]tag].bean` | 0 | `[tag]` |
| `parts/[open.bean` | 0 | `[open` |

A whole `**/` descends zero or more levels; the single-star directory component
consumes exactly one level. Both leave out `.shelf/a`. Neither matches `.a` without a
literal leading dot in the file component. `[.]` does not count as that leading dot.
The bracket probes distinguish a singleton, a range, a negation, and a literal bracket.
These are file-match probes, not a rule for what the reference does with a directory
as a final match.

### Repeats and cycles

The following checks all exit 1 and still return the listed transactions on query. The
include errors report `<load>:0`, not the source line of the include directive.

| Probe | Check output after `<load>:0:` | Query rows |
| --- | --- | --- |
| [Empty glob](probes/includes/empty-glob/) | `File glob "absent-*.bean" does not match any files` | Main's transaction |
| [Missing literal](probes/includes/missing/) | `File glob "absent.bean" does not match any files` | Main's transaction |
| [Repeated target](probes/includes/repeats/) | `Duplicate filename parsed: "repeats/ticket.bean"` twice | One ticket |
| [Shared target](probes/includes/shared/) | `Duplicate filename parsed: "shared/bolt.bean"` | Shared bolt once, Left branch, Right branch |
| [Cycle below a root](probes/includes/rooted-cycle/) | `Duplicate filename parsed: "rooted-cycle/first.bean"` | First link, Second link |
| [Cycle with no graph root](probes/includes/rootless-cycle/) | `Duplicate filename parsed: "rootless-cycle/main.bean"` | Peer link |
| Self-match, either `include "main.bean"` or `include "*.bean"` with no other file | `Duplicate filename parsed: "main.bean"` | `Main only` once at `main.bean:4` |

The repeats case names `ticket.bean` twice and `./ticket.bean` once. The shared case reaches
one target from two branches under different directories. A path already loaded in these
probes is not read again, even when its first visit was on another branch. Both cycles
produce the same duplicate-filename diagnostic as non-cycle repeats. In the rootless graph,
main and peer include one another. The CLI still starts at the explicitly supplied main;
this does not test automatic entry-point selection. The self-match cases both treat main as
already loaded; the reference does not silently skip a wildcard's own file as the
[supplied set](../includes.md#beancount-includes) does.

### Directive spellings

The [spellings probes](probes/includes/spellings/) point at a real file named
`room receipt.bean`, except for the explicit missing case. When loaded, its transaction
appears at `spellings/room receipt.bean:3`. These are the check results and query rows:

| Spelling | `bean-check` | Target transaction |
| --- | --- | --- |
| `include "room receipt.bean"` | Exit 0 | Present |
| `include` followed by a tab and `"room receipt.bean"` | Exit 0 | Present |
| `include "room receipt.bean" ; comment` | Exit 0 | Present |
| `!include "room receipt.bean"` | Exit 0 | Absent |
| `!include "missing room.bean"` | Exit 0, no missing-target error | Absent |
| `include room receipt.bean` | Exit 1, invalid tokens at `unquoted-main.bean:1` | Absent |
| `include 'room receipt.bean'` | Exit 1, invalid tokens at `single-main.bean:1` | Absent |
| `Include "room receipt.bean"` | Exit 1, invalid token at `uppercase-main.bean:1` | Absent |
| `include` with no argument | Exit 1, `syntax error, unexpected EOL, expecting STRING` at `no-path-main.bean:2` | Absent |
| `include bean:"room receipt.bean"` | Exit 1, `syntax error, unexpected KEY, expecting STRING` at `prefix-main.bean:1` | Absent |
| Two leading spaces and `include "room receipt.bean"` | Exit 1, `syntax error, unexpected INDENT` at `indented-main.bean:1` | Present despite the syntax error |

The `escaped_paths` function adds another set of journals. All six checks exit 0; the
query names the following files, each at line 1:

| Directive | File names from the query |
| --- | --- |
| `include "quote\"; room.bean" ; comment` | `quote"; room.bean` |
| `include "back\\slash.bean"` | `back\slash.bean` |
| `include "plain\q.bean"` | `plainq.bean`, not `plain\q.bean` (both exist) |
| `include "room\treceipt.bean"` | `room` followed by a tab and `receipt.bean` |
| `include "star\*.bean"` | `starfish.bean`, `star*.bean` |
| `include "star[*].bean"` | Only `star*.bean` |

The path string is decoded before matching. In these cases `\q` drops the backslash,
`\t` produces a tab, and `\*` leaves a `*` that is still active as a wildcard. A
semicolon inside the quoted target is part of the name, not the start of the comment.
The backslash filename was tested on macOS, where backslash is not a path separator.

A follow-up on the same reference versions checked the other control escapes. `\n`, `\r`,
`\f` and `\b` select filenames with a newline, carriage return, form feed and backspace,
respectively. `\v`, `\a`, `\e`, `\0` and `\x` select the names with the character after the
backslash literally. The check exits 0 and the query lists `n control`, `r control`,
`f control`, `b control`, `v letter`, `a letter`, `e letter`, `0 letter`, `x letter`:

```sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 - "$tmp" <<'PY'
import sys
from pathlib import Path
root = Path(sys.argv[1])
main = '2034-05-01 open Assets:Cash\n2034-05-01 open Equity:Float\n'
for code, control in zip('nrfbvae0x', '\n\r\f\b\v\a\x1b\0x'):
    main += f'include "{code}/room\\{code}note.bean"\n'
    folder = root / code
    folder.mkdir()
    for char, label in [(code, 'letter'), (control, 'control')]:
        if label == 'control' and char in (code, '\0'):
            continue
        (folder / f'room{char}note.bean').write_text(
            f'2034-05-02 * "{code} {label}"\n  Assets:Cash  1 EUR\n  Equity:Float\n')
(root / 'main.bean').write_text(main)
PY
spec/beancount/run-ref.sh bean-check "$tmp/main.bean"
spec/beancount/run-ref.sh bean-query -f csv "$tmp/main.bean" \
  'SELECT narration FROM entries WHERE type = "transaction"'
```

A quoted path containing a physical newline also works. In a temporary directory, using the
contents of `a_quoted_include_path_can_span_lines_without_shifting_entries`, run:

```sh
spec/beancount/run-ref.sh bean-check "$tmp/main.bean"
spec/beancount/run-ref.sh bean-query -f csv "$tmp/main.bean" \
  'SELECT lineno FROM entries WHERE type = "price"'
```

The check exits 0 and the query lists lines 1 and 4, from the child and main respectively.
A bare carriage return *after* the closing quote is not a line ending: on a line containing
`include "child.bean"`, a bare carriage return, then another `include "child.bean"`, the check
exits 1 and reports the second `include` as unexpected on that same line.

A byte-order mark before `include` spoils the line's first token: the check exits 1 with
`Invalid token` on line 1 and reports no missing target, also when the path names the file
itself. Inside a quoted path, a backslash immediately before a line feed is not an escape. With
one or three backslashes there, the check exits 1 with `Invalid token` on lines 1 and 2, although
a file with the decoded name exists. With two (a literal backslash, then the line feed), or with
a backslash before a carriage return and line feed, the check exits 0. To repeat:

```sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
python3 - "$tmp" <<'PY'
import sys
from pathlib import Path
root = Path(sys.argv[1])
slash, lf, crlf = '\\', '\n', '\r\n'
price = '2034-05-03 price ITEM 1 EUR\n'
cases = [('bom-missing', '\ufeffinclude "missing.bean"', None),
         ('bom-self', '\ufeffinclude "main.bean"', None)]
for case, count, end in [('one', 1, lf), ('two', 2, lf), ('three', 3, lf), ('cr', 1, crlf)]:
    path = 'include "part' + slash * count + end + 'file.bean"'
    name = 'part' + slash * (count // 2) + end + 'file.bean'
    cases.append((case, path, name))
for case, path, name in cases:
    folder = root / case
    folder.mkdir()
    (folder / 'main.bean').write_bytes((path + lf).encode())
    if name:
        (folder / name).write_text(price)
PY
for case in bom-missing bom-self one two three cr; do
  echo "$case"
  spec/beancount/run-ref.sh bean-check "$tmp/$case/main.bean" || true
done
```

An include that fails does not stop the reference from reporting what else it cannot read. With
a child that has an unreadable line 3 and a main that includes it and then a missing file, the
check exits 1 and prints both `File glob "missing.bean" does not match any files` and
`child.bean:3: Invalid token: 'nonsense'`. A child that includes main again and has the same
line gives that error and `Duplicate filename parsed: "main.bean"`. A child that parses is
reported too: a price written with a minus sign on line 4 and `(1 / 0) + 1` on line 7 give
`Negative prices are not allowed` and a `SystemError` on those lines next to the missing file. To
repeat:

```sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/missing" "$tmp/cycle" "$tmp/read"
printf 'include "child.bean"\ninclude "missing.bean"\n' >"$tmp/missing/main.bean"
printf '\n\nnonsense\n' >"$tmp/missing/child.bean"
printf 'include "child.bean"\n' >"$tmp/cycle/main.bean"
printf 'include "main.bean"\n\nnonsense\n' >"$tmp/cycle/child.bean"
cp "$tmp/missing/main.bean" "$tmp/read/main.bean"
printf '%s\n' '2034-05-01 open Assets:Cash' '2034-05-01 open Assets:Float' \
  '2034-05-03 * "Signed price"' '  Assets:Cash  1 ITEM @ -2 EUR' '  Assets:Float' \
  '2034-05-04 * "Divided"' '  Assets:Cash  (1 / 0) + 1 EUR' '  Assets:Float' >"$tmp/read/child.bean"
for case in missing cycle read; do
  spec/beancount/run-ref.sh bean-check "$tmp/$case/main.bean" || true
done
```

The whole `!include` line is skipped whatever follows the keyword, as is any other line that
starts with `!` and another character. `!include missing.bean`, `! This includes a coffee` and
`! This contains a coffee`, each on line 1 before a `price` directive, exit 0. A path does not
carry the skip to the next line: with `!include "a` on line 1 and `b.bean"` on line 2, the check
exits 1 with `Invalid token` on line 2. To repeat:

```sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
price='2032-02-02 price AAA 4 EUR'
printf '!include missing.bean\n%s\n' "$price" >"$tmp/unquoted.bean"
printf '! This includes a coffee\n%s\n' "$price" >"$tmp/includes.bean"
printf '! This contains a coffee\n%s\n' "$price" >"$tmp/contains.bean"
printf '!include "a\nb.bean"\n%s\n' "$price" >"$tmp/two-lines.bean"
for case in unquoted includes contains two-lines; do
  echo "$case"
  spec/beancount/run-ref.sh bean-check "$tmp/$case.bean" && echo "exit 0"
done
```

### Disk access is not a supplied-file rule

In [`out-of-set`](probes/includes/out-of-set/), only `supplied/main.bean` represents a file
supplied by the caller. Its `include "../outside/receipt.bean"` points to a real file next
to the supplied directory. The raw reference reads it. The check exits 0, and the query
returns both `Supplied parcel` at `out-of-set/supplied/main.bean:4` and `Outside parcel` at
`out-of-set/outside/receipt.bean:1`.

The script then copies the same main into a fresh directory without the outside file.
`bean-check` exits 1 with `<load>:0: File glob "../outside/receipt.bean" does not match any files`.
The query returns only `Supplied parcel`.

The [supplied-set rules](../includes.md#differences-to-assert-separately) require an error
on the directive in both cases.
