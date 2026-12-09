# Tags and links on an indented line

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-09.

Status: **built**. This note settles the rule; "What ledgermill does today" says how the reader follows it.
ledgermill does not report tags or links (`header-and-flags.md`), so the one place the rule shows is
`plugin "beancount.plugins.noduplicates"`, which counts them (`noduplicates.md`).

A transaction's tags and links can be written after its date, flag and strings on the header line (`* "shop" #trip
^invoice`), and the reference also reads them from lines of their own under the header. This note is about those lines.

## Rule

**A transaction takes the tags and links of an indented line that holds only tags and links, when the line stands
before its first posting.** The line adds them to the transaction's own:

- **Where**: straight under the header, or after another such line, after a metadata line (`key: "v"`) or after an
  indented comment line, in any mix, as long as no posting came before it. The transaction needs no posting
  (`indented-tags.beancount`, `no postings`).
- **What it holds**: one or more `#tag` and `^link` tokens, tags and links in any order, separated by blanks. Several
  lines may do it, each with as many tokens as it likes. The indent is any run of blanks: two spaces, a tab, ten spaces.
- **Names**: ASCII letters and digits, `-`, `_`, `.` and `/` (`#a/b`, `^l/x`, `#c.d`); a `/` is no division. A name
  with any other character (`#café`, `^日本`) is an `Invalid token` error on the line and the transaction is dropped
  (`indented-tags-bad-names.beancount`); a header does the same. The same set decides whether a `#` at the margin starts
  a tag (a syntax error) or a comment: `#éa` is a comment.
- **A token is cut at every inner `#` or `^`**: `#a#b` is the tags a and b, `#a^l` a tag and a link, `^l1^l2` two
  links, `^l#a` a link and a tag, on a line and on the header alike. A cut that leaves an empty name is an error on the
  line, the transaction dropped: `#a#` and `#a##b` (`syntax error, unexpected HASH`), `##a` (`unexpected TAG`), `^a^`
  and `^#a` (`Invalid token`). The same compound tokens after the first posting are one late-line error each
  (`indented-tags-compound.beancount`, `indented-tags-compound-late.beancount`).
- **A comment** after the tokens (`  #a ; note #nottag`) is dropped with whatever it says, so `#nottag` is not a tag.
  A comment line before the tag line changes nothing.
- **Sets**: the tags (and the links) of the header, of every such line and of the `pushtag` blocks the transaction is in
  are merged into one set each. A tag written twice, on the header and on a line or twice on a line, is one tag
  (`indented-tags.beancount` lines 16 and 72, `indented-tags-pushtag.beancount`). A `bean-query` `tags`
  column lists them sorted.
- **No error**: `bean-check` is silent on every layout above.

**After the first posting it is an error.** A line of tags or links that comes after the first posting, wherever: between
postings, after the last, after a posting's metadata, between a posting and its metadata, after an indented comment
line. `bean-check` prints `Tags or links not allowed after first Posting: <the tags and links of the line>`. The error is
reported on the **header line** of the transaction, once per late line (two late lines, two errors on one line). The
transaction is kept, with its postings and the tags it had before the first posting; the tags and links of the late line
are **dropped** (`indented-tags-after-posting.beancount`). For `noduplicates` such a transaction is the same one as a
copy with no late line (`indented-tags-noduplicates-after-posting.beancount`: the two tag errors come out first, then
the two duplicates).

**The line must hold nothing but tags and links.** A word, a string, an account or an amount on it, before or after the
tags, is a syntax error on that line and the **whole transaction is dropped** (`indented-tags-bad-line.beancount`: `#g1
word` gives `Invalid token`, `#g2 "text"` an unexpected string, `#g4` after an amount an unexpected tag, a tag before an
account an unexpected tag; the transactions around it survive).

**Under any other directive it is a syntax error.** An indented tag or link line under an `open`, `close`, `commodity`,
`note`, `document`, `event`, `price`, `balance`, `pad`, `custom` or `query` is `syntax error, unexpected TAG` (or `LINK`),
reported on the tag line, and the **directive is dropped** (`indented-tags-directives.beancount`: all thirteen). That
includes a `note` and a `document`, which take tags on their header line. Only a transaction reads them. One error per
directive: the directive is dropped at the first, and a second tag line under it, with or without metadata between, says
nothing more (`indented-tags-quiet.beancount`).

**A syntax error in the entry keeps these errors quiet.** The reference drops an entry at its first syntax error, so a late
tag line in a transaction that also has a syntax error (before or after it) gives no tag error, only the syntax one
(`indented-tags-quiet.beancount`, lines 19 and 24).

**An indented line that follows no header or posting directly** (a blank line, or a comment at the margin, came in
between) is `syntax error, unexpected INDENT` on that line, with tags or not; the transaction before it is kept and takes
nothing from it (`indented-tags-stray.beancount`; the same rule as any indented line there, format.md "What ends an
entry").

**`noduplicates`** compares the merged sets, so a tag written on the header, on a line, or half on each is the same
tag: two copies are one entry when their merged tags and links are equal, whatever the layout, order or repeat, and
different when they are not (`indented-tags-noduplicates.beancount`, `indented-tags-layouts.beancount`).

## Probe

Journals (all in `probes/`, each run unchanged; the harness compares the ones at the top level):

- `indented-tags.beancount`: twenty transactions, each a layout the rule accepts. The tags and links are in the output.
- `indented-tags-after-posting.beancount`: the late lines, nine kinds, and a transaction with two.
- `indented-tags-bad-line.beancount`: five lines with more than tags, then one good transaction.
- `indented-tags-directives.beancount`: a tag line under each kind of directive, then one good transaction.
- `indented-tags-stray.beancount`: tag lines after a blank line, a margin comment, a blank line of spaces.
- `indented-tags-pushtag.beancount`: lines inside one and two `pushtag` blocks.
- `indented-tags-noduplicates.beancount`: nine pairs, tags and links on the header against a line.
- `indented-tags-layouts.beancount`: ten pairs, `#a #b ^l` on the header against ten layouts of a line.
- `indented-tags-noduplicates-after-posting.beancount`: two pairs where the second copy has a late line.
- `indented-tags-compound.beancount`: ten pairs, compound tokens and names with `/`, `.` and `-` on the header
  against a line; the eighth pair differs by one tag.
- `indented-tags-compound-late.beancount`: four late lines, with compound tokens and `/`.
- `indented-tags-bad-names.beancount`: eight tag lines with a non-ASCII or an empty name, then one good transaction.
- `indented-tags-quiet.beancount`: two tag lines under one directive, a tag line after metadata under one, and a late tag
  line in a transaction that has a syntax error as well.

Helper: `spec/beancount/show-tags.sh` prints `bean-check`'s errors, one line each (cut), and the transactions `bean-query`
lists with their tags and links, and marks a crash (`[traceback hidden]`, `[bean-query exits N]`, or `[bean-check exits N, no errors
listed]` when `bean-check` failed without an error line); `show-duplicates.sh` the duplicates.

Command:

```sh
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-after-posting.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-bad-line.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-directives.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-stray.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-pushtag.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/indented-tags-noduplicates.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/indented-tags-layouts.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/indented-tags-noduplicates-after-posting.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-quiet.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/indented-tags-compound.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-compound-late.beancount
spec/beancount/show-tags.sh spec/beancount/probes/indented-tags-bad-names.beancount
```

The query behind `show-tags.sh`: `SELECT lineno, date, narration, tags, links FROM entries WHERE type = 'transaction'`.
`show-duplicates.sh` prints each duplicate as the kind and line of its two sides, and the transactions without their ids
here.

## Output

indented-tags (`bean-check` silent; the narration is the name of the layout, `lineno` the header line):

```text
-- bean-check
(no output)
-- transactions: lineno,date,narration,tags,links
9,2026-01-02,one tag,t1,
15,2026-01-03,several tags,"t2,t3,t4",
21,2026-01-04,tags and links,"t5,t6","l1,l2"
26,2026-01-05,only a link,,l3
31,2026-01-06,link first,t7,l4
37,2026-01-07,two lines,"t8,t9",l5
44,2026-01-08,tags then metadata,t10,
50,2026-01-09,metadata then tags,t11,l6
56,2026-01-10,tags on both sides of metadata,t12,l7
63,2026-01-11,tags between two metadata lines,t13,
71,2026-01-12,repeat of the header,"h1,t14","hl1,l8"
77,2026-01-13,comment after the tags,"h2,t15",
82,2026-01-14,comment line before the tags,t16,
88,2026-01-15,comment on the header,t17,
94,2026-01-16,tab indent,t18,
99,2026-01-17,deep indent,t19,
105,2026-01-18,no postings,t20,
109,2026-01-19,,t21,
115,2026-01-20,pending,t22,
120,2026-01-21,txn word,t23,
```

indented-tags-after-posting (each message goes on to list the late tags; the transaction at 52 has two errors, one per late
line; `early1` and `h1` were before the first posting):

```text
-- bean-check
:8, :13, :18, :23, :29, :35, :41, :47, :52, :52   Tags or links not allowed after first Posting: TagsLinks(...)
-- transactions: lineno,date,narration,tags,links
8,2026-01-02,between the postings,,
13,2026-01-03,after the last posting,,
18,2026-01-04,"only a link, after",,
23,2026-01-05,early and late,early1,
29,2026-01-06,after the metadata of a posting,,
35,2026-01-07,between a posting and its metadata,,
41,2026-01-08,after an indented comment,,
47,2026-01-09,header tag and late,h1,
52,2026-01-10,two late lines,,
```

indented-tags-bad-line (lines 8, 13, 18, 23, 27 are the bad ones; only the last transaction is listed):

```text
:8  Invalid token: 'word'
:13 syntax error, unexpected STRING, expecting end of file or EOL or TAG or LINK
:18 Invalid token: 'word'
:23 syntax error, unexpected TAG, expecting end of file or EOL or ATAT or AT
:27 syntax error, unexpected ACCOUNT, expecting end of file or EOL or TAG or LINK
30,2026-01-07,survives,kept,
```

indented-tags-directives (every odd line from 7 to 31 is the tag line under a directive; each message is `syntax error,
unexpected TAG` — `LINK` on line 9 — `expecting end of file or EOL or KEY`; the last error is the one the dropped `open` lines
cause; the transaction at 32 is the only one left, with its tag):

```text
:7 :9 :11 :13 :15 :17 :19 :21 :23 :25 :27 :29 :31  syntax error, unexpected TAG, expecting end of file or EOL or KEY
:32 Invalid reference to unknown account 'Assets:A'
32,2026-01-07,,t1,
```

indented-tags-stray (the tag lines are 12, 18, 24 and 29; all four transactions are listed, none with a tag):

```text
:12 :18 :24 :29  syntax error, unexpected INDENT
8,2026-01-02,after a blank line,,
14,2026-01-03,after a comment at the margin,,
20,2026-01-04,after a blank line that has spaces,,
27,2026-01-05,no postings,,
```

indented-tags-pushtag (`bean-check` silent):

```text
8,2026-01-02,line and push,"p1,t1",
14,2026-01-03,after the pop,,
19,2026-01-04,the push's tag on the line too,"t2,t3",
27,2026-01-05,"two pushes, link and tag on the line","p2,p3,t4",l1
32,2026-01-05,one push left,p2,
```

indented-tags-noduplicates (the pairs are lines 9/13 plain against `#x`, 19/23, 29/33, 39/44, 50/54, 59/63, 69/75, 83/88,
94/98; the reference blames the second copy of a pair it calls equal):

```text
:23 Duplicate entry: Transaction at line 23 == Transaction at line 19      header #x, line #x
:33 Duplicate entry: Transaction at line 33 == Transaction at line 29      #x #y against #x and a line #y
:54 Duplicate entry: Transaction at line 54 == Transaction at line 50      link ^l on the header, against on a line
:75 Duplicate entry: Transaction at line 75 == Transaction at line 69      the line before or after the metadata
:88 Duplicate entry: Transaction at line 88 == Transaction at line 83      a pushed #x against the same on a line
:98 Duplicate entry: Transaction at line 98 == Transaction at line 94      the order, and a tag twice
```

No error for plain against `#x` (9/13), `#x` against `#y` (39/44) or no link against `^l` (59/63): those differ.

indented-tags-layouts (ten pairs; every second copy is blamed, lines 16, 26, 36, 46, 57, 68, 80, 90, 101, 113): whatever
the split of `#a #b ^l` between the header and the lines (the whole set on one line; one tag, or a tag and a link, on
the line and the rest on the header; two lines of one and two tokens, of two and one, or three of one; a comment after
the tags or after the first tag; metadata between two lines; a comment line before), the copy is the same entry as one
with all of it on the header.

indented-tags-noduplicates-after-posting (the late tags are dropped, so the copy is blamed, after the parser's error):

```text
:13 Tags or links not allowed after first Posting: TagsLink...
:22 Tags or links not allowed after first Posting: TagsLink...
:13 Duplicate entry: Transaction at line 13 == Transaction at line 9
:22 Duplicate entry: Transaction at line 22 == Transaction at line 18
```

indented-tags-compound (nine pairs blamed on the second copy: 14, 24, 34, 44, 54, 64, 74, 94, 105; 84 has one tag
fewer than 80 and is not):

```text
10,2026-01-02,tags,"a,b",
14,2026-01-02,tags,"a,b",
...
80,2026-01-09,fewer,"a,b",
84,2026-01-09,fewer,a,
90,2026-01-10,name characters,"a/b,c.d,e-f",l/x
94,2026-01-10,name characters,"a/b,c.d,e-f",l/x
```

indented-tags-compound-late (one error per late line, on the header: 7, 12, 17, 22; the four transactions are kept):

```text
:7 :12 :17 :22  Tags or links not allowed after first Posting: TagsLinks(...)
```

indented-tags-bad-names (the tag lines are 9, 14, 19, 24, 29, 34, 39, 44; only the last transaction is listed):

```text
:9  Invalid token: 'é'
:14 Invalid token: '^日本'
:19 Invalid token: '日本'
:24 syntax error, unexpected HASH, expecting end of file or EOL or TAG or LINK
:29 syntax error, unexpected HASH, expecting end of file or EOL or TAG or LINK
:34 syntax error, unexpected TAG, expecting ACCOUNT
:39 Invalid token: '^'
:44 Invalid token: '^#a'
48,2026-01-10,survives,kept,
```

## What ledgermill does today

ledgermill returns no tags or links, so only `noduplicates` and the errors show what it reads. Its text pass turns every
indented line that holds only tags and links (one token or many, a comment after them allowed) into a comment, so the
parser never sees a repeat, and a scan of the file's entries reads them instead: before the first posting of a
transaction they join its tags and links (a set, with the header's and the `pushtag` ones); after it they are an error;
under another directive they are a syntax error. The scan leaves out a line that follows no entry (a stray one, which
has its own error) and a line with more than tags and links (the parser rejects it). The line is cut into its tags
and links at each inner `#` or `^`; a name with a character outside the ASCII set above, or an empty one, leaves the
line to the parser, which rejects it. The line is recognised in the text pass before the arithmetic one, so a `/` in a
name is never read as a division. One definition of a name character (`text::is_label_char`) serves the tag lines and
the margin-comment test.

| Probe | The reference | ledgermill |
|---|---|---|
| `indented-tags` | no error, tags and links merged | no error, twenty transactions |
| `indented-tags-layouts` | all ten pairs blamed | all ten |
| `indented-tags-noduplicates` | six blamed (23, 33, 54, 75, 88, 98) | the same six |
| `indented-tags-pushtag` | no error | no error |
| `indented-tags-after-posting` | one error per late line, on the header, the transactions kept | the same ten `parse-error`s (two on line 52); the nine transactions are kept, with their postings |
| `indented-tags-noduplicates-after-posting` | both errors, then both duplicates | the same four findings, in that order |
| `indented-tags-bad-line` | five syntax errors, one transaction listed | the same five lines are `parse-error`s; a parse error that stops the read leaves no transaction at all (spec/README.md), so none is listed |
| `indented-tags-directives` | thirteen syntax errors, directives dropped | the same thirteen lines, `parse-error` |
| `indented-tags-stray` | four `unexpected INDENT` errors | the same four lines, `parse-error` |
| `indented-tags-quiet` | four errors (7, 14, 19, 24) | the same four |
| `indented-tags-compound` | nine blamed (14 ... 105) | the same nine |
| `indented-tags-compound-late` | four errors, on the headers | the same four `parse-error`s, the transactions kept |
| `indented-tags-bad-names` | eight errors, one transaction listed | the same eight lines are `parse-error`s |

Two things are more than the table says:

- The error after the first posting is a `parse-error` that does **not** stop the read: the transaction and the checks
  after it (including `noduplicates`) go on, as in the reference. Every other `parse-error` here ends the read.
- The reference reports one error for the tag lines under a directive (the first; the directive is dropped, so the rest
  of it is read as after a syntax error), and nothing for a tag line, early or late, in an entry it has already dropped for a
  syntax error (`indented-tags-quiet.beancount`). ledgermill does the same: a misplaced line is not reported when a
  syntax error stands in the lines of its entry, and a second tag line under one directive is not reported.

`bun harness/compare.ts --only indented-tags` passes all thirteen.

## Not settled

- A tag line under a `pushmeta`, or a `key: value` line with a tag in its value, were not tried.
