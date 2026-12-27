# Including journal files

Reference: `hledger 1.52.4, mac-aarch64`.

## Run the probes

The original journals are in [probes/includes](probes/includes/), outside the flat corpus.
From the repository root, run:

```sh
spec/hledger/show-includes.sh
```

The script needs `hledger`, `jq`, and `timeout`. It runs `hledger --no-conf --version`, then
`hledger --no-conf -f MAIN print -O json` from the directory of each main journal. Each run
has a three-second hard limit. The script does not pass any included file as an extra `-f`.

On success, the columns are file, header line, date, description, first posting account, and
first amount as commodity, mantissa, and decimal places. The script removes the absolute
prefix of the main journal's directory. On rejection it prints the relevant parts of stderr
and the exit status. All rejections below exit 1 without a JSON result.

## Order, paths, and source locations

hledger reads an include where the directive appears. A relative path is based on the directory
of the journal containing that directive. `print` sorts by date and keeps include traversal
order among transactions with the same date.

In [order](probes/includes/order/), main includes `branch/entry.journal`. That file includes
`./deep/part.journal` from its own directory. Each row points to its original header, not to
an `include` line or a line in a combined file. Selected columns from `print`:

```text
branch/deep/part.journal:3  2026-04-07  Nested earlier date
main.journal:1             2026-04-08  Before include
branch/entry.journal:3     2026-04-08  Before nested include
branch/deep/part.journal:7  2026-04-08  Nested same date
branch/entry.journal:9     2026-04-08  After nested include
main.journal:7             2026-04-08  After include
```

The [parse error](probes/includes/findings/parse/) reports the include chain and points to
`child.journal:7:1`, the invalid date. The [balance assertion failure](probes/includes/findings/assertion/)
points to `child.journal:4:24`, the posting with the assertion. It reports 2 EUR against the
asserted 9 EUR. One euro comes from main and one from the child, so the assertion sees the
combined running balance.

## Directive scope

A child starts with the directive settings in force at the include. The parent resumes with
its own settings after the child returns. In [scope](probes/includes/scope/), each transaction
uses `4/8` and the first posting writes `receipt  1,250` with no commodity. Main declares `Y`,
`decimal-mark`, `D`, an `alias`, and `apply account`. The child changes the year, mark, default
commodity, and alias. It then adds an account prefix that is still active at the end of the child file.

| Header | Date | First account | First amount `[commodity, mantissa, places]` |
| --- | --- | --- | --- |
| `main.journal:7` before include | `2031-04-08` | `parent:Till` | `[EUR, 1250, 0]` |
| `child.journal:1` before child directives | `2031-04-08` | `parent:Till` | `[EUR, 1250, 0]` |
| `main.journal:13` after include | `2031-04-08` | `parent:Till` | `[EUR, 1250, 0]` |
| `child.journal:10` after child directives | `2032-04-08` | `parent:Drawer` | `[USD, 1250, 3]` |
| `child.journal:16` under the nested account | `2032-04-08` | `parent:child:receipt` | `[USD, 1250, 3]` |

## Globs, repeats, and cycles

- **[Glob order](probes/includes/wildcard/).** The script copies `parts/z.journal` before
  `parts/a.journal` into one fresh directory and reverses the creation order in another.
  Both runs give `Before glob`, `A match`, `Z match`, `After glob`, all on one date.
  This distinguishes name order from creation order for these two names. It does not
  establish collation for other names or filesystems.
- **[Empty glob](probes/includes/empty-glob/) and [missing literal](probes/includes/missing/).**
  Both report no matches at `main.journal:5:1`. The missing literal is not a different kind
  of reference error.
- **[Repeats](probes/includes/repeats/).** Two directives name `receipt.journal` and a third names
  `./receipt.journal`. `print` gives `Repeated receipt`, `Between repeats`, `Repeated receipt`,
  `Repeated receipt`. All three copies of the receipt have the source `receipt.journal:1`.
- **[Shared target](probes/includes/shared/).** Main includes left then right, and both
  include `receipt.journal`. `print` gives `Left branch`, `Shared receipt`, `Right branch`,
  `Shared receipt`. A file visited in a completed branch is not treated as a cycle.
- **[Cycle with a root](probes/includes/rooted-cycle/).** Main reaches `first.journal`, then
  `second.journal`. The edge back to `first.journal` is rejected at `second.journal:1:1`.
- **[Cycle without a root](probes/includes/rootless-cycle/).** Each of the two files is
  included by the other. The command still supplies one file explicitly with `-f main.journal`.
  The edge back to main is rejected at `peer.journal:1:1`. This tests cycle detection once a
  file has been chosen, not how an importer should choose an entry point when no root exists.

## Directive spellings

The [spellings probes](probes/includes/spellings/) use a file named `room receipt.journal`.
An accepted spelling returns its transaction at `room receipt.journal:1`.

| Directive | Result |
| --- | --- |
| `include room receipt.journal` | Accepts the unquoted path with a space |
| `!include room receipt.journal` | Accepts and reads the same file |
| `include` then a tab then `room receipt.journal` | Accepts |
| `include room receipt.journal ; note after path` | Accepts with the trailing comment |
| `include journal:room receipt.journal` | Accepts with the explicit journal prefix |
| `include "room receipt.journal"` | No match at `quoted-main.journal:1:1`. The reported pattern includes the double quotes |
| `include 'room receipt.journal'` | No match at `single-quoted-main.journal:1:1`. The reported pattern includes the single quotes |
| `!include absent.journal` | No match at `bang-missing-main.journal:1:2`. The error is about the target, not the spelling |
| `include` with no path | Missing argument at `no-path-main.journal:1:1` |
| `Include room receipt.journal` | Unexpected `I` at `uppercase-main.journal:1:1` |

## Reference file access and the supplied set

For [out-of-set](probes/includes/out-of-set/), treat `supplied/main.journal` as the only
supplied file. Its `include ../outside/receipt.journal` points to a real file on disk. Raw
hledger has no supplied-file boundary. It reads the target and prints `Outside receipt`
with source `../outside/receipt.journal:1`, after `Supplied receipt` at `main.journal:1`.

That success is not a file-set expectation. The intended in-memory loader resolves targets
only among the supplied files. It must not read `outside/receipt.journal` in this case, even
though the file exists on disk. The cycle and glob probes likewise report what a single
explicit `-f` does against files on disk. They do not select a root or a file order for the
in-memory loader.
