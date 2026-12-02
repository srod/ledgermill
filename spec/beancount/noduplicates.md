# `plugin "beancount.plugins.noduplicates"`

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-02.

Status: built. This note settles what the plugin calls the same entry, which entry it blames, what it prints, and
where the error stands among the others; "What ledgermill does" says how it is reproduced.

## Rule

### The plugin line

`plugin "beancount.plugins.noduplicates"` at the margin switches the check on.

- **It runs once per line.** Two lines report every duplicate twice, three lines three times
  (`noduplicates-twice.beancount`: one pair, three `plugin` lines — one with a comment, one with a tab, one at the end
  of the file — give three errors on the same line). A line after the transactions works like one before them.
- **A configuration string stops it.** `plugin "beancount.plugins.noduplicates" "…"` makes the reference fail to apply
  the plugin, on `<load>:0` (`Error applying plugin "beancount.plugins.noduplicates"`), and no duplicate is reported
  (`probes/refused/noduplicates-config.beancount`). This is the shape `auto_accounts` and `implicit_prices` have
  (auto-accounts.md): the module takes no configuration, and ledgermill refuses it by name (refused.md).
- **In a set of several files only the root's line counts** (several-files.md). `noduplicates-a.beancount` carries the
  line and `noduplicates-b.beancount` the same transaction on an earlier line: with `a` first the check runs over both
  files, with `b` first it does not run at all and the same three duplicates give nothing. The same rule holds for
  every plugin: several-files.md, "Options and plugins".

### What counts as the same entry

**Every entry of the ledger, of any kind, except `price`.** Two identical `open`, `close`, `pad`, `balance`, `note`,
`event`, `commodity`, `custom`, `document` or `query` directives are duplicates, and so are two identical transactions
(`noduplicates-directives.beancount`). Two identical `price` directives are **not** (`noduplicates-directives.beancount`,
lines 46 and 47: the reference prints no error for them, although its prices table lists both). A `price` entry the
`implicit_prices` plugin adds is a `price` entry too, so it is not compared either — `implicit_prices` drops its own
duplicates first (implicit-prices.md), so no probe can show that absence.

**An entry is compared by its own fields, its metadata left out.** On a transaction:

| field | the same when | shown by |
|---|---|---|
| date | equal | `noduplicates.beancount` (two days, no error) |
| flag | equal (`*` and `!` differ) | `noduplicates-header.beancount` |
| payee, narration | equal, each on its own | `noduplicates-header.beancount` |
| tags | the same set | `noduplicates-header.beancount` |
| links | the same set | `noduplicates-header.beancount` |
| postings | the same multiset, see below | `noduplicates-postings.beancount` |
| metadata | **ignored**, on the transaction and on a posting | `noduplicates-metadata.beancount` |

- **An empty payee is not no payee**: `* "" "coffee"` and `* "coffee"` are different transactions, two `* "" "tea"` are
  one, and `* "" ""` differs from `* ""` (`noduplicates-payee.beancount`). What is written counts, not what the
  parser makes of it (it reads an empty string as none).
- **Payee and narration** are two fields. `* "shop" "coffee"` has payee `shop`, narration `coffee`; `* "shop | coffee"`
  has no payee and the narration `shop | coffee`, so the two are different transactions
  (`noduplicates-header.beancount`, lines 17 and 21).
- **Tags and links are sets**: `#one #two` equals `#two #one`, and `#one #one` equals `#one`; one tag against another is
  not the same transaction, and so is one link against another (`noduplicates-header.beancount`, and the same for the
  tags of a `note` at the end of `noduplicates-directives.beancount`). A tag a `pushtag` gives the entry counts like a
  written one, so the transaction under the push differs from the same one outside it (`noduplicates-header.beancount`,
  its last two transactions). **Only a transaction, a note and a document carry tags and links**: inside a `pushtag`
  block a copy of an `open`, `close`, `balance`, `pad`, `event`, `commodity`, `custom` or `query` is still the same
  entry as the one outside it, while the note, the document and the transaction are not (`noduplicates-pushtag.beancount`).
- **Metadata is ignored** wherever it stands: a transaction with `kind: "x"` equals the same one with no metadata and
  the one with `kind: "y"`; a posting with `note: "on the posting"` equals one without it and one with `note: "other"`
  (`noduplicates-metadata.beancount`). The reference itself puts `filename`, `lineno` and `__tolerances__` in there, and
  `__automatic__` on a posting whose amount it worked out, so this is what lets two copies in different places be equal
  at all.
- **A comment is not part of the entry** (the parser drops it): a copy with comment lines on the header and on a posting
  equals a plain one (`noduplicates-metadata.beancount`, line 30).

**The postings, as a multiset.** Two transactions are the same when one list of postings can be matched with the other
one to one, in any order: the order they are written in does not matter, and a posting does not pair with two
(`noduplicates-postings.beancount`: the three postings in another order are the same transaction; one posting against
four postings with the same accounts and amounts twice over is not). Each posting is its account, its units, its cost,
its price and its posting flag:

- **units**: the number **as written, decimal places included**, and the currency. `5 EUR` and `5.00 EUR` are different
  amounts, so the transactions are different (`noduplicates-postings.beancount`, lines 37 and 41).
- **an elided amount is compared as booked**: `Assets:B` with nothing written equals `Assets:B -5 EUR` when that is what
  booking gave it, and the places it got count — `Assets:B -5 EUR` beside `5.00 EUR` for the other posting is not the
  same as `-5.00 EUR` (`noduplicates-postings.beancount`, the pairs at lines 45/49, 53/57 and 61/65).
- **cost**: its number as written (places included), its currency, its date and its label. `{10 EUR}` and `{10.00 EUR}`
  differ, `{11 EUR, 2026-01-03}` and `{11 EUR, 2026-01-02}` differ, `{10 EUR, "lot"}` and `{10 EUR}` differ,
  and so do `{10 EUR}` and `{10 USD}` (`noduplicates-costs.beancount`, the last pair at lines 73 and 77).
- **cost left to work out**: compared as booked, so `{}` next to `-10 EUR` equals `{10 EUR}` (`noduplicates-costs.beancount`,
  lines 41 and 45).
- **price**: its number as written and its currency. `@ 10 EUR` and `@ 10.00 EUR` differ, and so do `@ 10 EUR` and
  `@ 10 USD` (lines 81 and 85); `2 STOCK @@ 20 EUR` and
  `2 STOCK @ 10 EUR` are the same, because booking makes the first a per-unit price of `10`
  (`noduplicates-costs.beancount`, lines 57 and 61).
- **a cost and a price are different fields**: `1 STOCK {10 EUR}` and `1 STOCK @ 10 EUR` are different transactions
  (`noduplicates-costs.beancount`, lines 65 and 69).
- **the posting flag** counts (`*Assets:A` against `Assets:A`, `noduplicates-postings.beancount`, lines 69 and 73), and
  so does the account (`noduplicates-postings.beancount`, lines 77 and 81).

Because booking fills the amounts before the plugin runs, a transaction booking rejects is never compared
(`noduplicates-rejected.beancount`: two copies of a transaction with two elided postings give only the booking error).

A directive is compared the same way, on its own fields: two opens of one account under different currencies are not
the same entry (the reference prints its own `Duplicate open directive` and no duplicate entry; tried by hand).

### Which copy is blamed, and what is printed

**The copy that comes second in the walk** of check-order.md: the entries sorted by date, then by group (`open`, then
`balance`, then the rest by line, then `close` and `document`), then by line, the file not in the key. So:

- on one file it is the copy written later (`noduplicates.beancount`: line 12 for the pair at 8 and 12);
- in a set of several files it can be in either (several-files.md's walk): in `noduplicates-a.beancount` line 6 and
  `noduplicates-b.beancount` line 3 hold the same transaction, and the error is on **a**, line 6, because line 3 comes
  first in the walk; with the same date and the same line in two files it is the file loaded later (tried by hand).

**The message** names both entries, the later one first, each as the reference's own repr of the entry — its kind, its
fields, and the file and line of the entry and of each posting. It is one line, several hundred characters long:

```text
…/noduplicates.beancount:12: Duplicate entry: Transaction(meta={'filename': … 'lineno': 12, '__tolerances__': {}}, date=datetime.date(2026, 1, 2), flag='*', payee=None, narration='coffee', …, postings=[Posting(… 'lineno': 13), Posting(… 'lineno': 14, '__automatic__': True})]) == Transaction(… 'lineno': 8, …)
```

The ellipses in it are mine, for the paths and the fields left out. The shape is `Duplicate entry: <repr of the later
entry> == <repr of the earlier one>`. It is not reproducible byte for byte either: the tags and links print as a Python
set, whose order changes from run to run (`{'one', 'two'}` in one run, `{'two', 'one'}` in the next). ledgermill need
not copy that wording (check-errors.md says the same of the other messages); what matters is which entry each side is.

**One error per copy after the first, each naming the copy just before it.** Three copies of one transaction give two
errors: the second names the first, the third names the **second**, not the first
(`noduplicates.beancount`: `28 == 24` and `32 == 28`, on the three copies of lines 24, 28 and 32). A run of its own,
because its `plugin` line is read again, reports the same pair again (`noduplicates-twice.beancount`).

**A copy is found again after other entries.** Two copies with a different transaction between them (and three notes
between the pair of `noduplicates-order.beancount`, lines 21 and 50) are still reported: the plugin remembers every entry
it has seen in its run, it does not compare neighbours only.

**It is an error, printed once.** `bean-check` prints the line once and exits 1, like any other error. The reference
returns it from its loader as a `CompareError`, whose `source` (file and line) and `entry` are the later copy — the
fields, from the `errors` list of `loader.load_file`, are `('source', 'message', 'entry')`.

### Where it stands among the other errors

It comes **after parsing, booking and `document`, and before the pad, balance and validation steps** of check-order.md.
`noduplicates-order.beancount` has one error per step and two duplicates, and `bean-check` prints them in this order:

```text
booking       (48) You may not have more than one auto-posting per currency
documents     (44) File does not exist
noduplicates  (50) Duplicate entry: Transaction …   (55) Duplicate entry: Note …
pad           (43) Unused Pad entry
balance       (42) Balance failed
validation    (41) Duplicate open directive (38) inactive account (35) currency (34) duplicate assertion
              (29) duplicate commodity (25) Transaction does not balance
```

Within the plugin the errors come in the walk order of the entries, not in the order of the checks: the `Open` of 01-01
first, then on 01-02 the `Balance`, then the `Pad`, the `Note` and the `Event` by line, then the `Close`, then 01-03's
`Commodity`, `Custom`, `Query`, `Transaction` and last the `Document` (`noduplicates-directives.beancount`).

A parse error still comes before it (`noduplicates-order-parse.beancount`: `Invalid account name` at line 16 before the
duplicate from line 12), and the parser's recovery after such a line makes the list of entries unreliable
(check-errors.md).

### Nothing is dropped

The plugin **reports and changes nothing**. Both copies stay in `transactions()` and `postings()`, they count twice in
balances and in `holdings()`, and `prices()` is untouched: `noduplicates.beancount` writes the same 5 EUR transaction
seven times over (twice, twice, three times) and ends with a `balance` of 35 EUR, which only holds if every copy counts.
`bean-query` lists every copy, and prints the error on its standard error.

### Which entries the plugin does not see

- **A transaction booking rejects.** It is out of the entries the plugin runs on (`noduplicates-rejected.beancount`).
- **A padding transaction.** `pad` makes it in the pad step, which runs after the plugin (the order above), so it is
  never compared with anything — not even with a copy of it written by hand.
  `noduplicates-pad.beancount` has a pad that pads, the padding transaction on line 10, and an ordinary pair of
  transactions whose error is the only one.
- **A `price` entry**, as above.

### With the other plugins

`auto_accounts` and `implicit_prices` beside it, in either order, each do their work and the duplicate is reported:
`noduplicates-plugins.beancount` and `noduplicates-plugins-reversed.beancount` both report the duplicated transaction
once, open `Assets:X` and `Assets:Y` (no `open` is written), and list one price entry of `BTC` at `100 EUR` — the
plugin's entries are no duplicates to this one, and the duplicate transaction makes one price, not two.

## Probe

- `probes/noduplicates.beancount`: two copies, three copies, two days, a note twice, and a `balance` that shows the
  copies are kept.
- `probes/noduplicates-header.beancount`: the flag, a payee and a narration against a narration with a bar in it, the
  tags and the links out of order, a tag written twice, another tag, another link, a flag with the same tags and links,
  and a transaction under a `pushtag` against the same one outside it.
- `probes/noduplicates-metadata.beancount`: metadata on the transaction (none, one key, another value), comments on the
  header and on a posting, metadata on a posting.
- `probes/noduplicates-postings.beancount`: the postings out of order, three postings, a posting repeated, amounts with
  other places, an elided amount against a written one (and its places), a posting flag, another account.
- `probes/noduplicates-costs.beancount`: a cost, its date, its places, its label, its currency, `{}` against
  `{10 EUR}`, a price's places and currency, `@@` against `@`, a cost against a price.
- `probes/noduplicates-directives.beancount`: every kind of entry written twice (`open`, `close`, `pad`, `balance`,
  `note`, `event`, `commodity`, `custom`, `document`, `query`, a transaction), `price` twice, two notes that differ by a
  tag.
- `probes/noduplicates-order.beancount`: one error for each of steps 2 to 6 of check-order.md (parsing, step 1, has none
  here), a transaction and a note written twice (the two errors of the duplicate step).
- `probes/noduplicates-order-parse.beancount`: a parse error with a duplicate.
- `probes/noduplicates-rejected.beancount`: a transaction booking rejects, written twice, beside one it keeps.
- `probes/noduplicates-twice.beancount`: three `plugin` lines (a comment, a tab, one at the end).
- `probes/noduplicates-pad.beancount`: a pad that pads, and a pair of copies.
- `probes/noduplicates-plugins.beancount`, `probes/noduplicates-plugins-reversed.beancount`: with `auto_accounts` and
  `implicit_prices`, both orders.
- `probes/noduplicates-pushtag.beancount`: every kind of entry written once outside and once inside a `pushtag` block.
- `probes/noduplicates-payee.beancount`: an empty payee against none, two empty payees, `"" ""` against `""`.
- `probes/noduplicates-directive-fields.beancount`: pairs of directives that differ in one field (the booking method
  or currencies of an `open`, the places of a `balance` amount or tolerance, a `custom` value of another kind, another
  account, text, currency, path or name): only two `open` lines that list the same currencies in another order are one entry.
- `probes/several-files/noduplicates-a.beancount` (the root, with the line), `noduplicates-b.beancount`: one transaction
  in both files, one pair inside each.
- `probes/several-files/noduplicates-same-line-1.beancount`, `-2`: the same transaction on line 7 of two files, each with
  the plugin line; the file loaded later is blamed whichever comes first.

Refused (`probes/refused/`, not run by the harness): `noduplicates-config.beancount` (the plugin with a configuration
string).

Command (a Python traceback replaced by a marker, and a duplicate's message printed as the kind and line of each side):

```sh
spec/beancount/show-duplicates.sh spec/beancount/probes/noduplicates*.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/refused/noduplicates-config.beancount
spec/beancount/show-duplicates.sh -r spec/beancount/probes/several-files/noduplicates-a.beancount spec/beancount/probes/several-files/noduplicates-b.beancount
spec/beancount/show-duplicates.sh -r spec/beancount/probes/several-files/noduplicates-b.beancount spec/beancount/probes/several-files/noduplicates-a.beancount
spec/beancount/show-duplicates.sh -r spec/beancount/probes/several-files/noduplicates-same-line-1.beancount spec/beancount/probes/several-files/noduplicates-same-line-2.beancount
spec/beancount/show-duplicates.sh -r spec/beancount/probes/several-files/noduplicates-same-line-2.beancount spec/beancount/probes/several-files/noduplicates-same-line-1.beancount
spec/beancount/run-ref.sh bean-check spec/beancount/probes/noduplicates.beancount 2>&1 | grep -m1 'Duplicate entry' | cut -c1-200
```

`show-duplicates.sh` prints what `bean-check` says (a duplicate in short: `Transaction at line 12 == Transaction at
line 8`, the rest cut to 110 characters) and the transaction rows `bean-query` lists, which is how the kept copies are
seen. Its `-r` reads the files as one ledger, the first being the root, like `show-several-files.sh`. The last command
shows the message itself.

## Output

noduplicates (the three copies of 01-04: the third names the second; the note twice; the `balance` of 35 EUR holds):

```text
noduplicates.beancount:12: Duplicate entry: Transaction at line 12 == Transaction at line 8
noduplicates.beancount:37: Duplicate entry: Note at line 37 == Note at line 36
noduplicates.beancount:20: Duplicate entry: Transaction at line 20 == Transaction at line 16
noduplicates.beancount:28: Duplicate entry: Transaction at line 28 == Transaction at line 24
noduplicates.beancount:32: Duplicate entry: Transaction at line 32 == Transaction at line 28
-- transactions: id,type,filename,lineno,date,flag,payee,narration
980c2b,transaction,noduplicates.beancount,8,2026-01-02,*,,coffee
c0eeef,transaction,noduplicates.beancount,12,2026-01-02,*,,coffee
f63123,transaction,noduplicates.beancount,16,2026-01-03,*,,twice on another day
a54279,transaction,noduplicates.beancount,20,2026-01-03,*,,twice on another day
81c22b,transaction,noduplicates.beancount,24,2026-01-04,*,,three times
881ba8,transaction,noduplicates.beancount,28,2026-01-04,*,,three times
683c56,transaction,noduplicates.beancount,32,2026-01-04,*,,three times
```

The message in full, as the last command of the Command section prints it (`cut` to 200 characters), and its junction:

```text
…/noduplicates.beancount:12: Duplicate entry: Transaction(meta={'filename': '…/noduplicates.beancount', 'lineno': 12, '__tolerances__': {}}, date=datetime.date(2026, 1, 2), …
plicates.beancount', 'lineno': 14, '__automatic__': True})]) == Transaction(meta={'filename': '…
```

noduplicates-header (the tags out of order at 45, a tag written twice at 53, the links out of order at 85; the flag, the
payee, the narration and another tag or link give nothing):

```text
noduplicates-header.beancount:45: Duplicate entry: Transaction at line 45 == Transaction at line 41
noduplicates-header.beancount:53: Duplicate entry: Transaction at line 53 == Transaction at line 49
noduplicates-header.beancount:85: Duplicate entry: Transaction at line 85 == Transaction at line 81
```

noduplicates-metadata (metadata on the entry at 11, 21 and 30, a comment at 30, metadata on a posting at 38 and 48;
the ten transactions of the five pairs are all listed):

```text
noduplicates-metadata.beancount:11: Duplicate entry: Transaction at line 11 == Transaction at line 7
noduplicates-metadata.beancount:21: Duplicate entry: Transaction at line 21 == Transaction at line 16
noduplicates-metadata.beancount:30: Duplicate entry: Transaction at line 30 == Transaction at line 26
noduplicates-metadata.beancount:38: Duplicate entry: Transaction at line 38 == Transaction at line 34
noduplicates-metadata.beancount:48: Duplicate entry: Transaction at line 48 == Transaction at line 43
-- transactions: id,type,filename,lineno,date,flag,payee,narration
5a70d6,transaction,noduplicates-metadata.beancount,7,2026-01-02,*,,coffee
c799b3,transaction,noduplicates-metadata.beancount,11,2026-01-02,*,,coffee
fb28ce,transaction,noduplicates-metadata.beancount,16,2026-01-03,*,,coffee
853a5c,transaction,noduplicates-metadata.beancount,21,2026-01-03,*,,coffee
793659,transaction,noduplicates-metadata.beancount,26,2026-01-04,*,,coffee
cef4b2,transaction,noduplicates-metadata.beancount,30,2026-01-04,*,,coffee
5c3188,transaction,noduplicates-metadata.beancount,34,2026-01-05,*,,coffee
936b63,transaction,noduplicates-metadata.beancount,38,2026-01-05,*,,coffee
75c5a1,transaction,noduplicates-metadata.beancount,43,2026-01-06,*,,coffee
697b20,transaction,noduplicates-metadata.beancount,48,2026-01-06,*,,coffee
```

noduplicates-postings (the order at 13 and 22, an elided amount at 49 and 57; the repeated posting, the other places,
the posting flag and the other account give nothing):

```text
noduplicates-postings.beancount:13: Duplicate entry: Transaction at line 13 == Transaction at line 9
noduplicates-postings.beancount:22: Duplicate entry: Transaction at line 22 == Transaction at line 17
noduplicates-postings.beancount:49: Duplicate entry: Transaction at line 49 == Transaction at line 45
noduplicates-postings.beancount:57: Duplicate entry: Transaction at line 57 == Transaction at line 53
```

noduplicates-costs (the cost at 13, `{}` at 45, `@@` against `@` at 61; the cost's date, places, label and currency, the
price's places and currency and a cost against a price give nothing):

```text
noduplicates-costs.beancount:13: Duplicate entry: Transaction at line 13 == Transaction at line 9
noduplicates-costs.beancount:45: Duplicate entry: Transaction at line 45 == Transaction at line 41
noduplicates-costs.beancount:61: Duplicate entry: Transaction at line 61 == Transaction at line 57
```

noduplicates-directives (every kind once, the `price` pair at lines 46 and 47 giving nothing; the errors of the pad, the
open and the close follow the plugin's):

```text
noduplicates-directives.beancount:32: File does not exist: "/nonexistent/statement.pdf"
noduplicates-directives.beancount:33: File does not exist: "/nonexistent/statement.pdf"
noduplicates-directives.beancount:6: Duplicate entry: Open at line 6 == Open at line 5
noduplicates-directives.beancount:24: Duplicate entry: Balance at line 24 == Balance at line 23
noduplicates-directives.beancount:15: Duplicate entry: Pad at line 15 == Pad at line 14
noduplicates-directives.beancount:18: Duplicate entry: Note at line 18 == Note at line 17
noduplicates-directives.beancount:21: Duplicate entry: Event at line 21 == Event at line 20
noduplicates-directives.beancount:12: Duplicate entry: Close at line 12 == Close at line 11
noduplicates-directives.beancount:27: Duplicate entry: Commodity at line 27 == Commodity at line 26
noduplicates-directives.beancount:30: Duplicate entry: Custom at line 30 == Custom at line 29
noduplicates-directives.beancount:36: Duplicate entry: Query at line 36 == Query at line 35
noduplicates-directives.beancount:42: Duplicate entry: Transaction at line 42 == Transaction at line 38
noduplicates-directives.beancount:33: Duplicate entry: Document at line 33 == Document at line 32
noduplicates-directives.beancount:14: Unused Pad entry
noduplicates-directives.beancount:6: Duplicate open directive for Assets:A
noduplicates-directives.beancount:12: Duplicate close directive for Assets:B
noduplicates-directives.beancount:27: Duplicate commodity directives for 'ZZZ'
```

noduplicates-order (`Transaction at line 50 == Transaction at line 21`: three notes stand between the copies):

```text
noduplicates-order.beancount:48: You may not have more than one auto-posting per currency
noduplicates-order.beancount:44: File does not exist: "/nonexistent/statement.pdf"
noduplicates-order.beancount:50: Duplicate entry: Transaction at line 50 == Transaction at line 21
noduplicates-order.beancount:55: Duplicate entry: Note at line 55 == Note at line 54
noduplicates-order.beancount:43: Unused Pad entry
noduplicates-order.beancount:42: Balance failed for 'Assets:Bf': expected 9 EUR != accumulated 0 EUR (9 too li
noduplicates-order.beancount:41: Duplicate open directive for Assets:Other
noduplicates-order.beancount:38: Invalid reference to inactive account 'Assets:Late'
noduplicates-order.beancount:35: Invalid currency USD for account 'Assets:Cur'
noduplicates-order.beancount:34: Duplicate balance assertion with different amounts
noduplicates-order.beancount:29: Duplicate commodity directives for 'ZZZ'
noduplicates-order.beancount:25: Transaction does not balance: (-1 EUR)
```

noduplicates-order-parse, noduplicates-rejected (the pair booking rejects gives only the booking error, once per copy;
the pair booking keeps gives the duplicate at 22):

```text
noduplicates-order-parse.beancount:16: Invalid account name: Foo:Bad
noduplicates-order-parse.beancount:12: Duplicate entry: Transaction at line 12 == Transaction at line 8
noduplicates-rejected.beancount:11: You may not have more than one auto-posting per currency
noduplicates-rejected.beancount:16: You may not have more than one auto-posting per currency
noduplicates-rejected.beancount:22: Duplicate entry: Transaction at line 22 == Transaction at line 18
```

noduplicates-twice (three `plugin` lines, one duplicate):

```text
noduplicates-twice.beancount:13: Duplicate entry: Transaction at line 13 == Transaction at line 9
noduplicates-twice.beancount:13: Duplicate entry: Transaction at line 13 == Transaction at line 9
noduplicates-twice.beancount:13: Duplicate entry: Transaction at line 13 == Transaction at line 9
```

noduplicates-pad (the padding transaction on line 10 is not compared; the pair of 01-03 is reported):

```text
noduplicates-pad.beancount:16: Duplicate entry: Transaction at line 16 == Transaction at line 12
-- transactions: id,type,filename,lineno,date,flag,payee,narration
4722a8,transaction,noduplicates-pad.beancount,10,2026-01-02,P,,(Padding inserted for Balance of 100 EUR for difference 100 EUR)
a641ed,transaction,noduplicates-pad.beancount,12,2026-01-03,*,,coffee
21babe,transaction,noduplicates-pad.beancount,16,2026-01-03,*,,coffee
```

noduplicates-plugins, noduplicates-plugins-reversed (one error each; each file also lists one `BTC` price of `100 EUR`
and the two opens `Assets:X` and `Assets:Y`):

```text
noduplicates-plugins.beancount:10: Duplicate entry: Transaction at line 10 == Transaction at line 6
noduplicates-plugins-reversed.beancount:10: Duplicate entry: Transaction at line 10 == Transaction at line 6
```

The set, `a` first (the error of the pair that spans the two files is on **a**, because b's copy is on the earlier line;
then the pair of each file), and `b` first, which carries no plugin line and reports nothing:

```text
== noduplicates-a.beancount (root) + noduplicates-b.beancount
noduplicates-a.beancount:6: Duplicate entry: Transaction at line 6 == Transaction at line 3
noduplicates-a.beancount:14: Duplicate entry: Transaction at line 14 == Transaction at line 10
noduplicates-b.beancount:11: Duplicate entry: Transaction at line 11 == Transaction at line 7
== noduplicates-b.beancount (root) + noduplicates-a.beancount
(no output)
```

noduplicates-directive-fields (`show-duplicates.sh`; the only duplicate is the `open` of `Assets:C` on line 10, the
currencies in another order; the rest is the `Duplicate open directive` of the same journal and the files that do not
exist):

```text
noduplicates-directive-fields.beancount:10: Duplicate entry: Open at line 10 == Open at line 9
```

noduplicates-pushtag (the eight kinds that carry no tag; the note, the document and the transaction under the push give
nothing) and noduplicates-payee (only the pair of `"" "tea"` at 16 and 20):

```text
noduplicates-pushtag.beancount:26: Duplicate entry: Open at line 26 == Open at line 6
noduplicates-pushtag.beancount:28: Duplicate entry: Balance at line 28 == Balance at line 12
noduplicates-pushtag.beancount:27: Duplicate entry: Pad at line 27 == Pad at line 11
noduplicates-pushtag.beancount:29: Duplicate entry: Commodity at line 29 == Commodity at line 13
noduplicates-pushtag.beancount:30: Duplicate entry: Event at line 30 == Event at line 14
noduplicates-pushtag.beancount:31: Duplicate entry: Custom at line 31 == Custom at line 15
noduplicates-pushtag.beancount:32: Duplicate entry: Query at line 32 == Query at line 16
noduplicates-pushtag.beancount:33: Duplicate entry: Close at line 33 == Close at line 17
noduplicates-payee.beancount:20: Duplicate entry: Transaction at line 20 == Transaction at line 16
```

The same transaction on line 7 of two files, each with the plugin line (the last two `show-duplicates.sh -r` commands above, one
after the other; the error is on the file loaded later, and there is one):

```text
noduplicates-same-line-2.beancount:7: Duplicate entry: Transaction at line 7 == Transaction at line 7
noduplicates-same-line-1.beancount:7: Duplicate entry: Transaction at line 7 == Transaction at line 7
```

The refused one:

```text
<load>:0: Error applying plugin "beancount.plugins.noduplicates":
```

## What ledgermill does

The plugin is built (`noduplicates.rs`; the table of supported plugins is `plugins.rs`). A `plugin` line naming it is
read; a configuration string on it, and a module name written with a backslash, stay refused by name
(`unsupported-syntax`, `details.construct = "plugin"`, `details.name` the module as written; refused.md).

- **Runs.** One run per `plugin` line of the **root** file (those of the other files of a set are ignored, as every plugin
  line is: several-files.md), and each run reports the same copies again. More than 256 lines, or more than 1,000,000
  errors in all, is refused (`unsupported-syntax`, `noduplicates-limit`).
- **The entries.** Every directive that is not a `price`, as read, and every transaction booking kept, as booked. A
  transaction booking rejects is not there, and nothing a `pad` adds is (the plugin runs before the pad step). The
  entries a plugin adds (the `open` of `auto_accounts`, the `price` of `implicit_prices`) are not compared.
- **The key of an entry**: its kind and its own fields as one string; metadata and comments are not read into it.
  Tags and links, of a transaction, a note and a document only, are sorted sets (so `#a #a` is `#a`: the parser's complaint about a repeated tag or link on a header
  line is lifted by blanking the repeat, which the reference accepts); the postings of a transaction are sorted after
  booking, so a multiset; an empty payee is told from none by counting the strings of the header (the parser reads both as none); a number is its text with the places it was written or booked with (`5` and `5.00` differ,
  an elided amount is the figure booking gave, `{}` is the cost it was given, `@@` is the per-unit price). The kinds
  of number that count this way are the same on the other directives: the amount of a `balance` and its tolerance, the
  numbers of a `custom` (`noduplicates-directive-fields.beancount`, which also shows that the currencies of an `open`
  are a set and that a string `"1"` and a number `1` differ). The date is part of the key.
- **The walk** is the one of check-order.md (date, then `open`, `balance`, the rest by line, `close` and `document`;
  a line shared by two files in file order), a copy is compared with the last entry of its key seen before it, and
  **the copy after the first is the finding**, on its own file and line.
- **The finding**: `duplicate-entry` (error), `details.type` the kind as the reference prints it (`Transaction`, `Note`,
  `Open`, ...), `details.previous` the line of the copy it is compared with and `details.previous_file` its file, message
  "This entry is the same as an earlier one." Its place among the findings is after the booking errors and the
  `document` warnings, before the pad step (check-order.md).
- **Nothing else changes**: `transactions()`, `postings()`, `prices()`, `value()`, `holdings()` and `format()` are those
  of the journal without the line, the copies included.

Tests: `crates/ledgermill/tests/beancount_noduplicates.rs` (every probe above, and the sets of several files); the harness
compares the probes with `bean-check` as part of the corpus, the sets in `severalSets` of `compare.ts` (both orders of
`noduplicates-a`/`-b` and of the same-line pair), and `fuzz.ts --beancount` and `--multi` write the plugin line and
copies of transactions, prices, opens and balances at random (one to three per journal, in a set now and then from the
file before).

## Not settled

- **Why `price` is left out**: the reference reports every other kind of entry and never a `price` one, though its
  prices table lists the two directives. Whether the plugin skips them or compares them another way cannot be told from
  outside; only the observable is recorded.
- **How the entries are compared inside**: the evidence is that metadata and the order of postings and tags do not
  matter while decimal places do. Whether the reference builds a key (and of what) or compares the objects field by
  field makes no difference to what is reported, as far as these probes go.
- **The message** is a repr of objects, so ledgermill can only imitate its shape, not its text; the finding carries the
  same information instead.
- Not tried: a transaction with no posting; `0` against `-0`; `pushmeta` beside `pushtag`; tags or links on an indented
  line of several (`  #a #b`, which ledgermill reads as a comment, so they are not in its key); a tag repeated on a
  `note` or `document` line (ledgermill blanks the repeat on every header but the ones that take no tag).
