# Including journal files

Reference: `hledger 1.52.4, mac-aarch64`.

## Run the probes

The original journals are in [probes/includes](probes/includes/), outside the flat corpus.
From the repository root, run:

```sh
spec/hledger/show-includes.sh
```

The script needs `hledger`, `jq`, and `timeout`. It runs `hledger --no-conf --version`, then
`hledger --no-conf -f MAIN print -O json` from the directory of each main journal, and for a few
sections `prices`, `bal`, `payees`, `tags` or `print -x`. Each run has a three-second hard limit.
The script passes an included file as an extra `-f` only where a section is about several `-f`
files. Trees whose names or bytes are awkward to keep in a repository (wildcard names, dot files,
CRLF, a byte-order mark) are written to a temporary directory by the script itself.

Everywhere in the other hledger notes, "file" in a scope rule means one `-f` file. This note says
what changes when that file includes others.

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

A child starts with the directive settings in force at the include. When it returns, the parent
has its own `Y`, `D`, `decimal-mark`, aliases and `apply account` blocks again. Two directives do
not follow that rule: [`commodity`](#commodity-marks) and
[conversion account declarations](#conversion-accounts). In [scope](probes/includes/scope/), each transaction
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

### Commodity marks

Probes: [marks](probes/includes/marks/). Each posting writes `1,000`, which is 1.000 (mantissa
1000, 3 places) with nothing declared and 1000 (0 places) after `commodity 1,000.00 EUR`.

- A mark declared in a child stays in force **after the child returns**: for the rest of the
  parent, for later siblings and for ancestors (`main`, `up`; the inline and `format` forms both
  do it). It replaces the parent's earlier mark for that commodity. `control` is the same tree
  without the declaring include and reads 1.000 throughout.
- A `commodity` line with no sample in a child clears the mark for everything read after it, like any
  other, and does so again each time the child is included (`cleared`).
- It never reaches back: the parent's transactions before the include keep the old reading.
- It is per commodity: `1,000 USD` in the same file is still 1.000.
- It goes down as usual, and a mark in a grandchild reaches the grandparent.
- A child's `commodity` sample is read with the inherited mark. `commodity 1,000 EUR` is rejected
  under a parent that groups with commas, and accepted on its own (`sample`, `sample-control`).
- `D` and `decimal-mark` in a child do not survive its return (`restored`).
- It does not cross into a later `-f` file. Two `-f` files that include the same file each get
  the mark from their own read of it.
- Reading the same file a second time applies its mark again: in `again`, the parent redeclares
  the comma as decimal mark between two includes, and the second include switches it back.

#### Samples of a file read again

hledger reads a file again each time it is named, so each number sample (`commodity`, each
`format` line, `D`) is read with the marks in force **at that reading**. The probes
`twice-*` in [marks](probes/includes/marks/) name one `resample-*` child twice.

| Probe | Child | Between the two includes | Second reading |
| --- | --- | --- | --- |
| `twice-inline` | `commodity 1000.00 EUR` | `commodity 1.000,00 EUR` | rejected, `resample-inline.journal:1:11` |
| `twice-format` | `format 1000.00 EUR` under `commodity EUR` | the same | rejected, `resample-format.journal:2:10` |
| `twice-default` | `D 1000.00 EUR` | the same | rejected, `resample-default.journal:1:3` |
| `twice-decimal-mark` | `D 1000.00 EUR` | `decimal-mark ,` | rejected, `resample-default.journal:1:3` |
| `twice-cleared` | `commodity EUR`, then `commodity 1000.00 EUR` | `commodity 1.000,00 EUR` | accepted |
| `twice-own` | `commodity 1000.00 EUR`, then `commodity 1.000,00 EUR` | nothing | rejected, `resample-two.journal:1:11` |
| `twice-bare` | `commodity 1000` | `D 1.000,00 $`, with `D 1.00 $` before the first | accepted, `$` has a comma |
| `twice-bare-format` | `format 1000,00` under `commodity ""` | `D 1.00 $` | rejected, `resample-bare-format.journal:2:10` |

- A sample without a symbol takes the commodity and mark of the `D` in force at that reading
  ([samples without a symbol](directives-numbers.md#samples-without-a-symbol)): the second
  reading can accept a file its own notation would refuse, leave another mark behind (`twice-bare`)
  or refuse a `format` line for its commodity (`twice-bare-format`). With no `D` then, it needs
  its own mark again.
- The lines of the child apply in their order as it is read: its own `commodity`, `D` and
  `decimal-mark` lines change what the next sample sees (`twice-cleared`, `twice-own`).
- A file in between changes nothing: the same happens when the child is included by a file that
  is itself read twice (`twice-nested`) or by two sibling files (`twice-sibling`).
- A later `-f` file that includes the child reads it with its own marks: `-f start-resample.journal
  -f resample-other.journal` is rejected at `resample-inline.journal:1:11`, while
  `-f start-pointed.journal -f start-resample.journal` is accepted.

### Conversion accounts

Probes: [account-types](probes/includes/account-types/). One swap balances only if `equity:x` is a
conversion account. `account equity:x  ; type: V` makes it one when it stands later in the same
file, in a child of the swap's file, in its parent, or in a sibling included after the swap. So
the declaration covers the whole include tree, transactions before it included, and it switches
off the default names for the whole tree (`default-replaced`). It does not cross between `-f`
files. [conversion](conversion.md) has the rules for the postings themselves.

### Prices, payees, tags

- `P` lines are read from the whole tree. For one commodity and date, the last in include
  traversal order wins: a child's price beats the parent's earlier line and loses to a later one
  (`order`, `order-back`; `prices` lists them in that order).
- A `P` line is read with the settings at that point. It takes the year and `D` commodity
  inherited from the parent; a child's own `Y` and `D` end with the child; a leaked commodity
  mark applies to the parent's later `P` lines (`mark`: 1000 EUR, not 1).
- `payee` and `tag` lines in an included file are declared for the tree. They change no
  transaction, balance or price.

## Balances across files

Probes: [balances](probes/includes/balances/). The whole tree has one running balance per account.
It is ordered by posting date, ties in include traversal order, as if each child's lines stood
where the `include` is. An assignment in a child sees the parent's earlier postings of its date
and not the later ones (10 EUR assigned after 1 EUR posts 9 EUR). A posting's own `date:` moves
it as it does in one file.

## Which error is reported

Probes: [errors](probes/includes/errors/). hledger reports one error.

1. Reading errors come first: a parse error, a missing target or a cycle, whichever the include
   traversal meets first. A child is read in full before the line after its `include`. Any of
   these hides every balancing and assertion error in the tree.
2. Then plain unbalanced transactions, the first in traversal order, not date order.
3. Then failing assertions, by date and then traversal order.

This is the single-file order of [assertion failures](assertion-failures.md) with traversal order
in place of line order. Transactions with assignments were not re-probed across files.

## Lines around an include

Probes: [lines](probes/includes/lines/) and the `bytes` section.

- An include ends the transaction above it. A posting after the include is a parse error on that
  line, and the transaction left above is balanced as it stands.
- An indented comment or a blank line with spaces may follow. Other indented text is a parse
  error on its line, found after the child has been read.
- An include inside a `comment` block is ignored. A block left open in a child ends with the
  child, and so does an open `apply account`.
- `end aliases` and `end apply account` in a child also drop the parent's, for the rest of the
  child only. `end apply account` with no block anywhere is an error.
- An `alias` with no `=` runs on to a later `alias` line of **its own file**. In a child with no
  such line it is an error after the child's last line, whatever the parent holds. In a parent it
  can swallow an `include` line, which is then not read.
- CRLF, a last line without a newline, trailing blanks after the path, a child with a byte-order
  mark and an empty child are all accepted.

## Wildcards

Measured with the `wildcard forms`, `one-character classes`, `hidden names`, `sorting`, `bare
stars`, `more classes, numbers and dots`, `directories after two stars` and `wildcard cycle and
parse error` sections. A target is matched against files only; a directory is never a match.

| Form | Result |
| --- | --- |
| `*`, `?` | Any run of characters, or one, within one path component |
| `[ab]`, `[a-c]`, `[!a]`, `[^a]`, `[]a]`, `[!]a]`, `[-a]` | One character from, or outside, the class |
| `[z-a]` | No match |
| `[`, `[]`, `<`, `***` | Invalid pattern, an error on the directive |
| `{a,b}`, `\[` | No special meaning: they match those characters |
| `<1-10>`, `<1->` | A number in the range, leading zeros allowed; `<10-1>` matches nothing |
| `**/` | Zero or more directories |
| `**.journal` | Like `**/*.journal`, at any depth |
| `s**.journal` | Also recurses, below directories starting with `s` |
| `**`, `*`, `d/**` | A bare trailing `**` is not recursive: direct files only, like `*` |
| `**/` alone | No match |

- **Classes.** `[x-x]` is a range and matches `x`. `[[:digit:]]`, `[[:alpha:]]` and the like are
  POSIX classes, and an unknown name (`[[:bogus:]]`) is an invalid pattern. A negation mark
  followed by `-` does not negate: `[!-a]` is the range from `!` to `a`. A class that names `/`
  is accepted; no match was seen.
- **Angle brackets.** Anything between `<` and `>` that is not a numeric range (`<a-b>`, `<1>`,
  `<>`) is an invalid pattern.
- **`..` after a wildcard** is taken in the directories the wildcard matched: `d/*/../b.journal`
  reads `d/b.journal` when `d` has a directory, and `p/*/../a` finds nothing when `p` has none.
- **Directories after `**/`.** Only real subdirectories are searched, but their directory pattern
  is matched against the end of their absolute path. With two or more components after `**/`, the
  names of the starting directory and its parents therefore count: in a folder `after`,
  `**/after/x/b.journal` and `**/*/x/b.journal` read `x/b.journal`, and `**/?/x/b.journal` does
  not. With one component this cannot happen.
- **Three stars** are an invalid pattern inside brackets too.
- **A second `**`.** When a directory component that is not `**` stands between two of them,
  dot files below are matched (`**/*/**.journal`, `**/e/**.journal`), which one `**` never does.
- **A cycle** that a pattern closes is reported before any of its matches is read, even a match
  that sorts ahead of it and cannot be parsed.
- **One-character class.** A pattern whose only special part is a class listing one character
  (`[x].journal`, `[xx].journal`, `[[]k].journal`) does not match the file the class describes.
  `[k].journal` reads a file of that literal name if there is one and otherwise finds nothing,
  even with `k.journal` present. With another wildcard in the pattern the class works.
- **Dot names.** `*`, `?` and classes never match a leading dot. A component written with a
  leading dot does (`.?.journal`, `d/.*.journal`, `.hd/*.journal`). `*/` skips dot directories.
- **Dot names under `**`.** Dot files are not matched by `**.journal` or `**/*.journal`. Dot
  directories depend on depth: one directly where `**` starts is skipped (`.hd` under
  `**/`, `d/.in` under `d/**/`), one further down is entered (`d/.in` under `**/`,
  `d/e/.in2` under `d/**/`). `d/**/y.journal` finds nothing while `**/y.journal` finds
  `d/.in/y.journal`. `**/.*.journal` skipped a dot file in the starting directory. No rule for
  this is proposed here.
- **A directory component `.*`** also matches `.` and `..`: `d/.*/*.journal` reads
  `a.journal` from the parent of `d`.
- **Order.** Matches are sorted by the code points of the whole path: `a-b/x`, `a.d/x`,
  `a.journal`, `a/x`, `aa/x`, then `é`, `～` (U+FF5E), and an emoji (U+1F600). Creation order
  does not matter ([wildcard](probes/includes/wildcard/)).
- **The including file** is skipped. A pattern that matches only that file succeeds and reads
  nothing.
- A match that is already open higher up (a parent, the main file) is a cycle. Two files that
  each include `*.journal` form one. A match that was read and finished is read again.

## Extensions and prefixes

The `names, extensions, prefixes` section. No extension, `.txt`, `.hledger` and unknown
extensions are read as journals, through a wildcard too. `.csv`, `.tsv`, `.ssv` (any case) and
`.rules` are rejected at line 1 of the child: hledger cannot include them. `.timeclock` and
`.timedot` are read in their own formats. `journal:` reads any of these as a journal;
`timedot:` and `csv:` force their format on a `.journal` file. An unknown prefix such as `foo:`
is part of the file name. A directory named literally matches nothing.

Not probed: Unicode normalisation and letter case (the file system used treats case as equal).

## Repeats and cycles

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
- **[A file that includes itself](probes/includes/self/).** hledger skips the directive, by any
  spelling of its own path, and reads the rest once: no error and no doubled transaction.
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

The [supplied-set rules](../includes.md#differences-to-assert-separately) require an error
on the directive instead.
