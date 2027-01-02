# Includes in a supplied file set

The loader resolves literal and wildcard includes within the supplied set. The harness
compares [include trees](../harness/README.md#include-trees) with the reference tools. The
[hledger probes](hledger/includes.md) and [Beancount probes](beancount/includes.md) describe
what the reference tools do on disk. Neither tool knows which files a caller supplied.

## Which files count

The manifest is the ordered list of paths and contents supplied to `load`. All its hledger
files form one ledger. All its Beancount files form another. A starting file is a file of that
format with no incoming include, even from itself. Find the targets before choosing starts. A
child listed first is still a child. Keep the manifest order of the starts.

- Interpret each directive in its own format. For example, hledger reads the file named by
  `!include`. Beancount does not. A file mentioned only by a Beancount `!include` is not a
  target. If supplied independently, it still counts as a starting file.
- Resolve paths relative to the **including** file, never the first file or the process's
  working directory. Match wildcards against supplied paths of the same format only. Never
  consult the host filesystem or network. Reject absolute paths. A literal naming only a
  file of the other format has no eligible target. Report these errors on the directive.
- The **set root**, for relative names, is the directory that the supplied paths are relative to.
  `..` may reach it and may not go above it, even when the file name left over is a supplied one.
  In `sub/a.journal`, `../b.journal` reads the supplied `b.journal` and `../../b.journal` is
  `include-outside-set`. A `..` target that stays inside but names no supplied file is
  `include-not-found`.
- Use the full path within the set as identity. `ticket.bean` and `./ticket.bean` in one
  directory name the same file. `left/branch.bean` and `right/branch.bean` do not. In the
  Beancount `shared` probe both branches can reach `../bolt.bean` inside the set. Reject a
  path that climbs above the set root, even if a file with the same basename exists inside.
- Count each target once across **all** starts, including overlaps between literal and
  wildcard matches. The first visit supplies its context. A later reference to the same
  file is not an error unless it closes a cycle. Check cycles across the whole graph,
  including components no start reaches. For a rootless component, begin the cycle check
  at its first manifest file. This diagnostic starting point is not a Beancount settings
  root. A cycle makes the set invalid. Do not treat partial rows as a successful ledger.

## Findings

An include directive that fails produces an error on its own file and line.
`details.path` holds the target as written. A manifest conflict instead names the conflicting
Beancount file at line 0, with the first supplied spelling in `details.path`.

| Code | When |
| --- | --- |
| `include-not-found` | A literal target that is not a supplied file of the same format, or a wildcard with no match |
| `include-outside-set` | An absolute target, `~`, or a path that climbs above the set root |
| `include-cycle` | The edge that closes a cycle |
| `include-conflict` | A later Beancount input has the same normalised path as an earlier one but different contents, in a set with Beancount includes |

One difference from hledger is deliberate here: a file that includes itself by its literal name,
in any spelling, is `include-cycle`. hledger [skips that line](hledger/includes.md#repeats-and-cycles)
and reads the rest. A wildcard that matches its own file skips it, as hledger does, and is not
`include-not-found` when that was the only match.

A target whose path ends in `/`, `.` or `..` names a directory and is `include-not-found`.
`..` is worked out from the path alone: hledger refuses `gone/../part.journal` when there is no
`gone` directory, and ledgermill reads `part.journal`. Any target that starts with `~` is
`include-outside-set` (hledger refuses `~name`).

## hledger wildcards

Measured behaviour is in [the reference note](hledger/includes.md#wildcards). Targets are matched
against supplied hledger files; a directory is only a prefix of their paths.

Supported:

- `*` and `?` within one component, and classes of two or more listed characters, ranges (`[x-x]`
  included) and negations. None matches a leading dot.
- A component written with a leading dot matches dot names, in the last component (`.*.journal`).
- `**/` as a whole component (zero or more directories), and a last component `**.EXT`, which means
  `**/*.EXT`.
- `{`, `}` and `\` are ordinary characters.
- Matches are sorted by the code points of their full normalised path, without Unicode
  normalisation. `.` and, before the first wildcard, `..` are worked out from the path, as in a
  literal target; `gone/../*.journal` reads what `*.journal` reads, where hledger finds nothing.
- An unclosed `[` or `<`, three stars in a row, a `<...>` that is not a numeric range and an
  unknown POSIX class name such as `[[:bogus:]]` are a `parse-error` on the directive.
- Every cycle a directive closes is found before the first of its matches is read, as hledger
  does; the other matches are then read.
- The matches are read one after another where the directive stands. Each starts with the
  including file's settings and the commodity marks left so far.

Refused with `unsupported-syntax`, because hledger's behaviour is unusual or not settled:

- a numeric range `<n-m>`;
- a class listing a single character, when it is not negated;
- a class that names `/`, a POSIX class such as `[[:digit:]]`, and a negation mark followed by
  `-` (hledger reads `[!-a]` as a range from `!`);
- `..` after a wildcard (hledger needs a matching directory to climb out of);
- `**` in any other position: alone, at the end, or joined to other characters;
- a second `**` in one pattern (hledger can then match dot files);
- two or more directory components after `**/` (hledger's matches can then depend on the names of
  folders above the set, which the set does not hold);
- a wildcard component that starts with a dot and names a directory (hledger also matches `..`);
- `**` together with a component that starts with a dot;
- `**` when a supplied hledger file under its starting directory has a dot directory in the rest of
  its path (hledger's answer depends on the depth).

Dot files under `**` are settled: they do not match.

The matching of all the directives of a load shares one budget, 4 MiB plus 16 per input byte,
of bytes of paths looked at and steps of the matcher. Past it a directive is
`unsupported-syntax`, construct `include-limit`. A file is looked at only when it lies below the
directory before a pattern's first wildcard.

## hledger file types

A target with no prefix, or with `journal:`, is read as a journal whatever its extension, except
that without the prefix `.csv`, `.tsv`, `.ssv`, `.rules`, `.timeclock` and `.timedot` (any case)
are refused with `unsupported-syntax`. So are the prefixes `csv:`, `tsv:`, `ssv:`, `rules:`,
`timeclock:` and `timedot:`. Any other `name:` is part of the file name. The finding is on the
directive; its construct is `csv` (also for `.tsv`, `.ssv` and `.rules`), `timeclock` or
`timedot`, and the named file is not read by itself.

## hledger scope across files

- A child starts with its parent's year, `D`, `decimal-mark`, commodity marks, aliases and
  `apply account` blocks. On return the parent has its own again, except for commodity marks.
- A child's `commodity` mark stays in force for everything read after it in the same include tree:
  the parent after the include, later siblings, ancestors. It does not reach back, and it does not
  cross into the tree of another start.
- A conversion account declaration (`type: V`) covers its whole include tree, before and after.
  It does not cross between starts. The same holds for a single file with the declaration below
  the transaction.
- Reading a file again applies its commodity marks again. A skipped second visit, in the same tree
  or from a later start, must therefore still apply that subtree's marks and declarations at that
  point, without adding its transactions or prices twice.
- Reading a file again also reads each of its number samples again (`commodity`, `format`, `D`),
  with the marks in force at that moment. A sample left without a decimal mark is `parse-error` on
  its own line in the child, as in [hledger](hledger/includes.md#samples-of-a-file-read-again).
  Each such line is reported once, however often the file is named. A sample without a symbol
  takes the commodity and mark of the `D` in force at that moment, so what such a file leaves
  behind can differ each time. Reading it costs what its samples take to read, but is free when
  nothing that could change the result has changed since a reading that refused nothing. A set
  that changes a commodity mark between one reading of a large such file and the next, or files
  like these that include each other many times over, end in `include-limit`.
- The other numbers of a file read again (postings, `P` lines) are not judged again.
- Balances, assertions and assignments run over the whole tree by posting date, ties in include
  traversal order. `P` lines are kept in traversal order.
- An alias without `=`, a `comment` block and an `apply account` block end with their file.

## Beancount includes

Parse a top-level `include` with one double-quoted string and an optional `;` comment.
`!include` is ignored, not a way to make an include optional: like any line at the margin that
starts with `!`, `&`, `?`, `%` or `:` and another character, it is a
[comment](beancount/format.md#what-ends-an-entry), the first and last line of a file included,
and nothing in it is read ([spelling probes](beancount/includes.md#directive-spellings)). Decode the string before
resolving or matching the path: `\"`, `\\` and `\t` give a quote, a backslash and a tab in the
name; `\q` gives `q`. A semicolon inside the string is part of the name. A string escape does not
turn off glob matching: use a character class such as `[*]` to match a literal `*`. A quoted path
can span lines. Keep the spelling inside the quotes in `details.path`, not the decoded or resolved
path, and report resolution errors on the opening line. Malformed directives are parse errors in
their own file; an indented `include` is not accepted just because the disk reference recovers
and loads its target. A line that starts with a byte-order mark, and a path with an odd number of
backslashes before a line feed, are malformed: they ask for no file and are a parse error. See
the [spelling probes](beancount/includes.md#directive-spellings).

If any supplied Beancount file contains an include directive, compare supplied Beancount
paths after normalisation. Files with the same normalised path and identical contents count
once. Keep the first supplied spelling and position. Later copies cannot add directives or
entries, or become starts. If the contents differ, report `include-conflict` on the later copy
(the first that differs). Return no Beancount transactions, postings or prices. `at_cost()`,
`value()` and `holdings()` return the finding. Flat Beancount sets and hledger sets are unchanged.

Use Beancount's component matching, not the hledger rules above. `/` separates components.
Within a file or directory component, `*` can match any number of characters and `?` matches
one. A bracket class also matches one character. It can list characters, use ranges or
start with `!` to negate the class. A singleton class works; an unclosed `[` is literal.
A whole `**/` matches zero or more directories;
`**` joined to other characters (as in `**.bean`) is not recursive. A component with a
leading dot matches dot names; otherwise wildcards skip them, including in recursive descent.
`[.]` is not an explicit leading dot for this purpose. Match supplied Beancount files only;
folders are not themselves targets. See the [pattern probes](beancount/includes.md#glob-components).

Expand each wildcard in **manifest order** among its eligible matches, not in name order or
grouped by directory or depth. Keep include directives in source order. The matches fill
that directive's slots in the breadth-first file discovery walk. The first visit to a file
sets its position in that walk. Among entries tied on date, directive kind and source line,
booking and validation use this discovery order. The public transaction and posting lists
still use their [existing order](beancount/several-files.md#our-order). Other starts are discovered
as if they were included at the end of the first start. The first start supplies ledger-wide
options and plugins; every file still uses its own account names when parsed.

One load shares a search budget of 4 MiB plus 16 per input byte (names and contents), charged for
path bytes and matching work. Going past it gives `unsupported-syntax`, construct `include-limit`,
on the directive. `format()` stays single-file and returns a Beancount file with an include unchanged.

An include that does not resolve, or closes a cycle, leaves the ledger incomplete. Every
supplied Beancount file is still read, and what cannot be read is reported with the include
findings, as [the reference does](beancount/includes.md#repeats-and-cycles). Nothing is booked or
checked, and no transaction, posting or price is returned. These findings are sorted by the
position of their file in the manifest, then by line; the reference prints a missing target
first. A refused construct in any file, or
the include limit, stops before the files are read.

The shared set rules still apply. In particular, skip a wildcard's own file without a
finding, even when it is the only match. A literal self-include or an edge to another file
that closes a cycle is still `include-cycle`. Do not replace graph cycle checks with a
check for files already seen: a repeat on another branch is not a cycle.

## Expected results

These cases use paths relative to the named probe directory. Each manifest below lists each
file once, even when several directives reach it.

| Input | Expected result |
| --- | --- |
| Flat set, no directives | Keep the current [hledger order](hledger/ordering.md) and [Beancount rules](beancount/several-files.md). The first Beancount file supplies ledger-wide options and plugins. No new sorting by filename. |
| hledger `order`, supplied as `branch/deep/part.journal`, `branch/entry.journal`, `main.journal` | Start at main. Return the six rows in the [measured order](hledger/includes.md#order-paths-and-source-locations), including the earlier date first. The child rows on the shared date fall between the parent's rows. |
| Beancount `controls`, supplied as `activity.bean`, `root-main.bean` | Start at `root-main.bean`. Its FIFO setting books the sale at 10 EUR and its plugin opens the missing account. Supplying the child first must not turn this into the failing child-settings case. |
| Beancount `wildcard`, supplied as `parts/a.bean`, `main.bean`, `parts/z.bean` | Start at `main.bean`. Its wildcard visits `parts/a.bean` then `parts/z.bean`; the tied entries walk in that order. Swap the target positions in the manifest and the tie reverses. |
| hledger `shared` without `main.journal`, supplied as `receipt.journal`, `right.journal`, `left.journal` | The starts are right then left. Each starts with its own directive scope. Expect `Right branch`, `Shared receipt`, `Left branch`, in that order. |
| Beancount `controls`, supplied as `activity.bean`, `root-main.bean`, `child-main.bean`, `settings.bean` | The starts are `root-main.bean` then `child-main.bean`. They share accounts, lots, checks and prices. Only settings declared directly in the first start supply FIFO and the plugin. Book one sale at 10 EUR. Reversing the starts gives the [two child-settings errors](beancount/includes.md#directive-scope) instead. |
| Mixed set, the two `order` trees interleaved | Keep the two ledgers separate. The six hledger transactions of 2026 precede the seven Beancount transactions of 2034. Keep each source path and line. Do not book across formats. For the existing mixed-format output and valuation rules see [merge order](beancount/several-files.md#merge-order). |

An include does not splice the child's text into the parent and renumber it. Use the
[measured hledger scope](hledger/includes.md#directive-scope) at the directive. For Beancount,
distinguish the [entry walk](beancount/includes.md#order-and-original-locations) from the
[public list order](beancount/several-files.md#our-order). On a date and line tie, the
`order` probe visits main, first child, sibling, then grandchild. Do not sort the entries by
manifest index before booking or checking them.

## Differences to assert separately

| Probe | Disk reference | Supplied set |
| --- | --- | --- |
| hledger `repeats` and `shared` | Three copies of the receipt in `repeats`, two in `shared` | One receipt. `repeats` gives the receipt then `Between repeats` for 2 EUR total in `assets:cash`. `shared` gives left, receipt, right for 3 EUR. |
| Beancount `repeats` and `shared` | One copy with duplicate-filename errors | No duplicate error. One ticket for 1 EUR in `Assets:Tickets`. Both branches and one bolt for 6 EUR in `Assets:Bolts`. |
| `missing` and `empty-glob` | hledger names the directive. Beancount reports `<load>:0`. | Error at `main.journal:5` or `main.bean:3`. No silent empty match. |
| `out-of-set`, only the file in `supplied/` provided, its path given from there (`main.journal` or `main.bean`) | Both tools can read the outside receipt on disk. | Reject the escape at `main.journal:5` or `main.bean:7`. Never count the outside receipt. Supplied as `supplied/main.journal` or `supplied/main.bean`, the target stays inside the set root but is not supplied, so the finding is `include-not-found`. |
| `rooted-cycle` | hledger names the closing edge. Beancount reports a duplicate filename. | Cycle error at `second.journal:1` or `second.bean:1`. |
| `rootless-cycle`, main listed before peer | The CLI needs an explicit main even here. | Cycle error at `peer.journal:1` or `peer.bean:1`, including when the set also contains an unrelated valid start. |
| Beancount self-match, with only `main.bean` supplied | Literal and wildcard each report a duplicate filename. | Literal: `include-cycle` on `main.bean:3`. Wildcard: no finding, main is a start, and its transaction is read once. |

A bad date, parse error or failed balance in a child stays on the child's own line, as in the
two `findings` directories.

Test duplicate supplied paths against the in-memory loader, not the disk reference. A disk
file cannot have two different contents at the same path in one load. Run
`cargo test -p ledgermill --test beancount_includes` for the supplied-set cases.

## How to compare

Run `spec/hledger/show-includes.sh` and `spec/beancount/show-includes.sh` from the repository
root. These scripts show reference evidence, not an engine parity verdict. Check the rows
and diagnostics against the linked notes. Never pass the children as extra command inputs.
Run `bun harness/compare.ts --only bean-includes` to check the Beancount rules below
against Wasm. See [the harness instructions](../harness/README.md#beancount-include-trees).

For engine comparisons, keep the original tree and run the reference on its main. Compare
accepted trees by ordered transactions, postings, balances, holdings, prices and diagnostics,
including full relative paths and original lines. Strip only the temporary directory prefix.
Check the reference walk before applying any documented public output ordering. Compare
mixed formats separately before checking the merge.

For several starts, the raw reference still sees every path to a shared target:

- Give hledger only the starts. In `shared`, `hledger --no-conf -f right.journal -f left.journal print -O json`
  lists right, receipt, left, **receipt again**.
- For Beancount, copy the tree and append includes of the other starts to the first start.
  Preserve its directory and original line numbers. In `controls`, append `include "child-main.bean"`
  to `root-main.bean` and run the [check and sale query](beancount/includes.md#run-the-probes)
  on that copy of `root-main.bean`. The check reports a duplicate `activity.bean`. In a fresh
  copy, append `include "root-main.bean"` to `child-main.bean` instead and run on `child-main.bean`.
  Expect the duplicate **and** the errors at `activity.bean:9` and `activity.bean:12`. Blanking
  the include in `settings.bean` in these two examples removes only the duplicate error.

For each intentional difference above, assert both the raw reference outcome and the exact
set result. For example, compare the count-once ledger with a control tree where only the
later duplicate directives are replaced by blank lines. Do not drop duplicate transactions
after computing balances. Check the precise failing directive for invalid sets. Do not
waive all duplicate diagnostics, all `<load>:0` locations or an entire journal. An unexpected
row, amount, order, finding or location fails the comparison. A missing tool, timeout or
unreadable result cannot count as a match.

**Compare wildcard match order separately.** hledger returned `a` before `z` in both
runs. For Beancount the disk order can differ from the manifest order, and a single
manifest need not reproduce the disk order of overlapping wildcards. When comparing the
Beancount entry walk, use a reference control with literal includes of the targets in manifest
order at each wildcard's position, without shifting any entry lines. In the
[tie probe](beancount/includes.md#glob-order), the root's include is at the end, so this
substitution leaves all entry lines intact. Run the control in both directions. Use tied
entries or a check sensitive to their walk order; the public lists are sorted separately.
Do not sort the reference walk to hide a tie difference.
