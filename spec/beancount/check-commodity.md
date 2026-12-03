# `plugin "beancount.plugins.check_commodity"`

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-03.

Status: built (`tests/beancount_check_commodity.rs`). This note settles which uses of a currency the plugin reads, how
many findings it makes, what each says and names, in what order they come, where they stand among the other errors, and
what to do with its configuration string (refused, with the reason).

ledgermill's finding is `missing-commodity` (an error), with `details.commodity` and `details.account` (the account, or
null for a currency only `price` directives use, where the reference's text says `Price Directive Context`).

**Where it is.** The finding's file is `<check_commodity>` and its line 0, **as in the reference**: it belongs to no file of
the journal, and the harness compares the first error's file (basename) and line, so this is the one place that compares
equal without a change to the harness. (A plugin line or the root file's line 0 would be a place that exists, but never
equal to the reference's.) A parse error, which stops the checks here, still comes alone: the reference runs the plugin on
what its parser kept (`check-commodity-parse`), ledgermill reports the parser's errors only, as for `noduplicates`.

## Rule

The plugin reports the currencies that are used but that no `commodity` directive declares. It reports and changes
nothing else: entries, prices, balances and what `bean-query` lists are those of the journal without the line
(`show-check-commodity.sh -d`, every probe below prints `same`; the two probes that carry `implicit_prices` and
`auto_accounts` as well differ by the entries those add, which is theirs).

### The plugin line

`plugin "beancount.plugins.check_commodity"` at the margin switches the check on.

- **It runs once per line**, in place among the other plugin lines (see "Where it stands"). Three lines, one with a
  comment, one with a tab, one at the end of the file, report every currency three times, the same findings in the same
  order each time (`check-commodity-twice.beancount`).
- **In a set of several files only the root's line counts**, as for every plugin (several-files.md): the root with the
  line checks the uses of every file of the set, and a `commodity` directive in any file declares; a line in an
  included file runs nothing, and a line in both the root and an included file runs once
  (`several-files/check-commodity-a`, `-b`, `-c`).
- **A configuration string is refused**, below.

### What is declared

A currency is declared when **any `commodity` directive** names it: the date does not matter (`LATE` is declared on
2026-03-01 and used on 2026-01-02, no finding: `check-commodity-others.beancount`), nor the file of a set, nor the
metadata on the directive (`DEC`).

### Which uses count

A use is a currency written in one of these places, in the entries **as booking left them** (so what booking worked out
counts as written, and a transaction booking rejects is not there):

| place | counts | probe |
|---|---|---|
| the units of a posting | yes, a zero amount too | `check-commodity-uses` (`UNI`, `ZER`) |
| the price of a posting, `@` or `@@` | yes, the currency of the price | `check-commodity-uses` (`PRC`, `PRT`) |
| the cost of a posting, `{}` or `{{}}` | yes, the currency of the cost | `check-commodity-uses` (`CST`, `CSQ`) |
| the amount of a `balance` | yes | `check-commodity-uses` (`BAL`), `-pad` |
| the currencies an `open` allows | yes, each of them | `check-commodity-uses` (`OPA`, `OPB`) |
| a `price` directive | yes, **both** the commodity and the currency of its amount | `check-commodity-uses` (`PRB`, `PRQ`) |
| an amount booking worked out: an elided posting, a cost left to work out | yes, as a posting | `check-commodity-booked` (`ELD`, `INF`) |
| the transaction a `pad` adds | **no**: the pad step runs after the plugins; the `balance` that makes it is the use | `check-commodity-pad` |
| a transaction booking rejects | **no** | `check-commodity-rejected` |
| `option "operating_currency"`, `option "conversion_currency"` | no | `check-commodity-others` (`OPC`, `CNV`) |
| a `custom` value (also a bare amount), metadata of any entry or posting, text of a `note`, `event` or `query` | no | `check-commodity-uses` (`CUS`, `MET`, `PME`), `check-commodity-others` |
| the tolerance of a `balance` | no (it has no currency of its own) | `check-commodity-others` |

### What is reported: one finding per currency

For every currency that is used and not declared there is **one** finding, however many times and in however many places
it is used (`check-commodity.beancount`: `USD` is used four times, `GBP` twice, each is reported once).

It names an **account**, which is what the use is attached to:

- a posting, a `balance` or an `open` is attached to its **account** (an account that is not open, or closed on that day,
  is named all the same: `check-commodity-accounts.beancount`);
- a `price` directive is attached to no account, and says **`Price Directive Context`** instead.

When a currency has several uses the account is the **smallest account name**, compared by code point (`Assets:A-B` <
`Assets:A1` < `Assets:A:B` < `Assets:AB` < `Assets:Ab` < `Assets:Zz` < `Assets:Éa`, `check-commodity-sort.beancount`),
whichever use is first by date or by line (`check-commodity-which.beancount`: `XA` is first used on `Assets:Z`, later on
`Assets:A`, and `Assets:A` is named; `XC` is on an `open` of `Assets:B` and a posting on `Assets:M`, `Assets:B`; `XD` is
on a posting of `Assets:A` and on the constraint of an `open` of `Assets:Y` written before, `Assets:A`). The account of
an elided posting or of a `{}` cost is in the running as booked: `ELD` is written on `Assets:Z` and named on `Assets:A`,
the account whose amount booking filled in. A **price directive never competes with an account**: a currency used in a
price directive and on an account names the account, even one that sorts after `Price Directive Context` (`XE` names
`Assets:M`; in `check-commodity-roots.beancount`, with the assets root renamed `Zeta`, `QQQ` names `Zeta:Cash`). Only a
currency that is used **nowhere but in price directives** says `Price Directive Context`.

### Order of the findings

The findings come as a **list sorted twice**: first the currencies that name an account, by that account (code point
order), then by currency name (code point order: `K` < `K'B` < `K-B` < `K.B` < `K1` < `KB` < `K_B`,
`check-commodity-sort.beancount`); then the currencies that are only in price directives, by name. The second group
always follows the first, whatever the names are: `Zeta:Cash` comes before `Price Directive Context` although it sorts
after it (`check-commodity-roots.beancount`). The order is neither the order of the entries nor that of the file.

### What bean-check prints

```text
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
```

and a blank line after each (there is no entry to print under it). The error carries as its place the file name
**`<check_commodity>`** and line **0**: the file and line of nothing in the journal, the same for every finding and for a
set of several files. Its entry is none. The text is `Missing Commodity directive for '<currency>' in '<account>'`
(or `in 'Price Directive Context'`). It is an error: `bean-check` exits 1, and `bean-query` repeats it on its standard
error. The loader's list of errors holds it as any other (its fields are `source`, `message` and `entry`, the last none).

### Where it stands among the other errors

After parsing, booking and `document`, **at the place of its `plugin` line among the other plugin lines**, before the pad
step (check-order.md step 3, with `noduplicates` and `sellgains`): with the three plugins in each order, the three
groups of findings come in the order of their lines (`check-commodity-plugins-first`, `-middle`, `-last`, and
`check-commodity-order.beancount`, where it stands after the booking error and the `document` warning and before the
two duplicates, the sale 1 short, the unused pad, the failed balance and the rest of steps 4 to 6). A parse error still
comes before it, and the plugin runs on what the parser kept (`check-commodity-parse.beancount`).

The `auto_accounts` and `implicit_prices` lines either side change nothing: the accounts that `auto_accounts` opens
carry no currency, and the price entries `implicit_prices` adds are over currencies a posting already names, which are
attached to an account (`check-commodity-implicit.beancount`, `-implicit-reversed.beancount`: the same four findings
either way).

### Several files

The set of `several-files/check-commodity-a` (root, with the line), `-b` and `-c`: a `commodity` directive in `b`
declares what `a` uses (`DECL`: no finding); the account named is the smallest of all the files (`GBP` is used on
`Assets:Z` in `a` and on `Assets:A` in `b`: `Assets:A`); the finding is on `<check_commodity>:0` whichever file the use
is in; and with the plugin line only in an included file (root `b`) nothing is reported.

### The configuration string

**Decision: ledgermill refuses it** (`unsupported-syntax`, `details.construct = "plugin"`, `details.name` the module as
written), whatever the string says, an empty string included. The reference does accept one, so this is a choice, not a
copy of a failure as for `noduplicates`; the reason is that the string cannot be settled by probes:

- It is read as **Python literal syntax**, not as text of ours. A mapping literal works, text that is no literal
  (`abc`) makes the loader fail to apply the plugin (`<load>:0: Error applying plugin "beancount.plugins.check_commodity":`,
  no finding), and a literal that is not a mapping (`[]`) prints `<commodity_attr>:0: Invalid configuration for
  check_commodity plugin; skipping.` and no finding, the plugin doing nothing. A mapping whose values are not text
  (`['USD']`, `5`) fails to apply like text that is no literal. A key written twice in the literal counts once, the
  last (`check-commodity-config-*.beancount`; only strings in single quotes were tried).
- A key and its value are **regular expressions of Python's `re`, matched from the start of the name and not up to its
  end** (`'Assets:A'` and `'USD'` also match `Assets:AB` and `USDX`, `'$'` anchors, `'ssets:A'` matches nothing, case
  counts, `'.*'` and `|` work). A pair of an account and a currency is not reported when a key matches the account and
  its value the currency; the currency is then named on the next account in the order above, and not at all when every
  account is skipped. A price directive is never skipped, whatever the keys. The dialect of those expressions (classes,
  look-around, escapes, flags) is Python's, which the engine does not have and which no probe can bound.

The probes are in `probes/refused/` (the harness only formats them). Reading the string would need a Python literal reader
and the `re` dialect first.

## Probe

`probes/check-commodity*.beancount` (not `check-commodity-duplicate`, which is the duplicate `commodity` directive of
check-errors.md):

- `check-commodity.beancount`: the first one. `EUR` declared, `USD` used four times and `GBP` twice, one finding each.
- `check-commodity-uses.beancount`: one undeclared currency for every place: units, `@` and `@@`, `{}` and `{{}}`, a
  `price` directive (both currencies), the currencies of an `open`, a `balance`, a zero amount, and for those that do not
  count a `custom` value and metadata on a transaction and on a posting.
- `check-commodity-others.beancount`: options `operating_currency` and `conversion_currency`, metadata on an `open` and on a
  `commodity`, a `commodity` dated after the use and on the day of it, a `note`, `event`, `query` and `custom` with an
  amount in them, a `pad` and the `balance` that makes it (the one use), a `balance` with a tolerance.
- `check-commodity-which.beancount`: one currency in several places (two accounts in either order of date and of line, an
  `open` and a posting, a price directive and a posting): which account is named, and the order of the list.
- `check-commodity-sort.beancount`: account names that differ in `-`, `1`, `:`, capitals, small letters, an accent;
  currency names with `'`, `-`, `.`, a digit, `_`; currencies written in no order on one account.
- `check-commodity-roots.beancount`: the assets root renamed so that an account sorts after `Price Directive Context`; a
  currency in price directives only, and one in price directives and on an account.
- `check-commodity-booked.beancount`: an elided posting and a cost left to work out, on accounts that sort before those that
  wrote the currency.
- `check-commodity-accounts.beancount`: accounts that are closed, not yet open or never opened, and a `balance` on one.
- `check-commodity-pad.beancount`: a pad whose source account sorts before the balance's account.
- `check-commodity-rejected.beancount`: a transaction booking rejects, with a currency of its own and one it shares.
- `check-commodity-twice.beancount`: three `plugin` lines (a comment, a tab, one at the end).
- `check-commodity-parse.beancount`: a line that is no directive between two transactions.
- `check-commodity-order.beancount`: one error for each of steps 2 to 6 of check-order.md, a transaction and a note written
  twice, a sale 1 short, and the plugin lines `check_commodity`, `noduplicates`, `sellgains`; `-plugins-first`, `-middle`,
  `-last`: the same three plugins on a short journal, `check_commodity` first, between and last.
- `check-commodity-implicit.beancount`, `-implicit-reversed.beancount`: with `auto_accounts` and `implicit_prices`, both
  orders.
- `check-commodity-no-config.beancount`: the plugin line with no configuration string, over a journal where `USD` is on
  `Assets:A` and `Assets:B`, `USDX` on `Assets:AB` and `Assets:B`, and `ZZZ` and `YYY` are in a price directive: the findings the
  configuration probes below are compared with. It is built, so the harness compares it like the others.
- `probes/several-files/check-commodity-a.beancount` (the root), `-b`, `-c` (also with the line).

Refused, `probes/refused/` (the harness only formats them): `check-commodity-config-empty-string`, `-empty-dict`,
`-skip`, `-anchored`, `-duplicate-key`, `-skip-all`, `-list`, `-text`, `-value-list`, `-value-number`.

Command (`show-check-commodity.sh` runs everything through `run-ref.sh`: a Python traceback is replaced by a marker, and
the two entries a duplicate prints are cut):

```sh
spec/beancount/show-check-commodity.sh -d spec/beancount/probes/check-commodity.beancount spec/beancount/probes/check-commodity-uses.beancount spec/beancount/probes/check-commodity-others.beancount spec/beancount/probes/check-commodity-which.beancount spec/beancount/probes/check-commodity-sort.beancount spec/beancount/probes/check-commodity-roots.beancount spec/beancount/probes/check-commodity-booked.beancount spec/beancount/probes/check-commodity-accounts.beancount spec/beancount/probes/check-commodity-no-config.beancount spec/beancount/probes/check-commodity-pad.beancount spec/beancount/probes/check-commodity-rejected.beancount spec/beancount/probes/check-commodity-twice.beancount spec/beancount/probes/check-commodity-parse.beancount spec/beancount/probes/check-commodity-order.beancount spec/beancount/probes/check-commodity-plugins-first.beancount spec/beancount/probes/check-commodity-plugins-middle.beancount spec/beancount/probes/check-commodity-plugins-last.beancount
spec/beancount/show-check-commodity.sh spec/beancount/probes/check-commodity-implicit.beancount spec/beancount/probes/check-commodity-implicit-reversed.beancount
spec/beancount/show-check-commodity.sh -r spec/beancount/probes/several-files/check-commodity-a.beancount spec/beancount/probes/several-files/check-commodity-b.beancount spec/beancount/probes/several-files/check-commodity-c.beancount
spec/beancount/show-check-commodity.sh -r spec/beancount/probes/several-files/check-commodity-b.beancount spec/beancount/probes/several-files/check-commodity-c.beancount spec/beancount/probes/several-files/check-commodity-a.beancount
spec/beancount/show-check-commodity.sh -d spec/beancount/probes/refused/check-commodity-config-*.beancount
spec/beancount/run-ref.sh bean-python -c "import sys; from beancount import loader; e, errs, o = loader.load_file(sys.argv[1]); [print(dict(x.source), x.entry, x.message) for x in errs]" spec/beancount/probes/check-commodity.beancount
```

`show-check-commodity.sh` prints the errors of a journal one line each, cut to 150 characters. With `-d` it also compares
what `bean-query` lists (postings, every entry's type, date and line, and the prices table) for the journal and for the
same journal with its `plugin` lines blanked, and prints `same` or the differing rows. `-r` reads the files as one
ledger, the first the root (as `show-several-files.sh`).

## Output

check-commodity (`USD` four times and `GBP` twice, once each, named on the smaller account; `EUR` declared):

```text
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
-- postings, entries and prices with and without the plugin lines: same (18 rows)
```

The error itself, from the last command (its place, its entry, its message):

```text
{'filename': '<check_commodity>', 'lineno': 0} None Missing Commodity directive for 'GBP' in 'Assets:A'
{'filename': '<check_commodity>', 'lineno': 0} None Missing Commodity directive for 'USD' in 'Assets:A'
```

check-commodity-uses (by account, then by name: `Assets:Bal`, `Cost`, `Open` twice, `Other`, `Price` twice, `Total`,
`Units`, then the price directive's two; `EUR` is declared; `CUS`, `MET`, `PME` are not there):

```text
<check_commodity>:0: Missing Commodity directive for 'BAL' in 'Assets:Bal'
<check_commodity>:0: Missing Commodity directive for 'CST' in 'Assets:Cost'
<check_commodity>:0: Missing Commodity directive for 'OPA' in 'Assets:Open'
<check_commodity>:0: Missing Commodity directive for 'OPB' in 'Assets:Open'
<check_commodity>:0: Missing Commodity directive for 'ZER' in 'Assets:Other'
<check_commodity>:0: Missing Commodity directive for 'PRC' in 'Assets:Price'
<check_commodity>:0: Missing Commodity directive for 'PRT' in 'Assets:Price'
<check_commodity>:0: Missing Commodity directive for 'CSQ' in 'Assets:Total'
<check_commodity>:0: Missing Commodity directive for 'UNI' in 'Assets:Units'
<check_commodity>:0: Missing Commodity directive for 'PRB' in 'Price Directive Context'
<check_commodity>:0: Missing Commodity directive for 'PRQ' in 'Price Directive Context'
-- postings, entries and prices with and without the plugin lines: same (37 rows)
```

check-commodity-others (the only finding is the `balance` of the pad: no option, no metadata, no text, no `custom`, no
tolerance, and no `commodity` dated later or the same day):

```text
<check_commodity>:0: Missing Commodity directive for 'PDB' in 'Assets:Pad'
-- postings, entries and prices with and without the plugin lines: same (29 rows)
```

check-commodity-which (`XA` and `XB` are first used on `Assets:Z`/`Assets:A` in either order, `XC` an `open` before a
posting, `XD` a posting after an `open`, `XE` a price directive and a posting; `EUR` is only in the price directive):

```text
<check_commodity>:0: Missing Commodity directive for 'XA' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'XB' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'XD' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'XC' in 'Assets:B'
<check_commodity>:0: Missing Commodity directive for 'XE' in 'Assets:M'
<check_commodity>:0: Missing Commodity directive for 'EUR' in 'Price Directive Context'
-- postings, entries and prices with and without the plugin lines: same (32 rows)
```

check-commodity-sort (`SSS` is on five accounts and names `Assets:A-B`, `UUU` names `Assets:AB` over `Assets:Ab`; `NNN` is
on `Assets:Éa` and `Assets:Zz` and names `Assets:Zz`; within `Assets:Zed` the four are written `TTT CCC MMM AAA`):

```text
<check_commodity>:0: Missing Commodity directive for 'SSS' in 'Assets:A-B'
<check_commodity>:0: Missing Commodity directive for 'UUU' in 'Assets:AB'
<check_commodity>:0: Missing Commodity directive for 'AAA' in 'Assets:Zed'
<check_commodity>:0: Missing Commodity directive for 'CCC' in 'Assets:Zed'
<check_commodity>:0: Missing Commodity directive for 'MMM' in 'Assets:Zed'
<check_commodity>:0: Missing Commodity directive for 'TTT' in 'Assets:Zed'
<check_commodity>:0: Missing Commodity directive for 'K' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'K'B' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'K-B' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'K.B' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'K1' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'KB' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'K_B' in 'Assets:Zz'
<check_commodity>:0: Missing Commodity directive for 'NNN' in 'Assets:Zz'
-- postings, entries and prices with and without the plugin lines: same (50 rows)
```

check-commodity-roots (`Zeta:Cash` sorts after `Price Directive Context`, and comes first; `QQQ` is also in price
directives):

```text
<check_commodity>:0: Missing Commodity directive for 'QQQ' in 'Zeta:Cash'
<check_commodity>:0: Missing Commodity directive for 'AAA' in 'Price Directive Context'
<check_commodity>:0: Missing Commodity directive for 'EUR' in 'Price Directive Context'
<check_commodity>:0: Missing Commodity directive for 'RRR' in 'Price Directive Context'
<check_commodity>:0: Missing Commodity directive for 'ZZZ' in 'Price Directive Context'
-- postings, entries and prices with and without the plugin lines: same (14 rows)
```

check-commodity-booked, check-commodity-accounts (the plugin's four; the rest of its output is the reference's own
errors for the accounts, which are not the plugin's):

```text
<check_commodity>:0: Missing Commodity directive for 'ELD' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'INF' in 'Assets:M'
-- postings, entries and prices with and without the plugin lines: same (13 rows)
<check_commodity>:0: Missing Commodity directive for 'CLO' in 'Assets:Closed'
<check_commodity>:0: Missing Commodity directive for 'LAT' in 'Assets:Late'
<check_commodity>:0: Missing Commodity directive for 'NEV' in 'Assets:Nada'
<check_commodity>:0: Missing Commodity directive for 'BNO' in 'Assets:Nobody'
check-commodity-accounts.beancount:15: Invalid reference to unknown account 'Assets:Nobody'
check-commodity-accounts.beancount:8: Invalid reference to inactive account 'Assets:Late'
...
```

check-commodity-pad (the padding transaction is not seen: `Assets:S`, the pad's source, sorts before `Liabilities:T` and
is not named), check-commodity-rejected (`REJ` is only in the rejected transaction and is not reported; `USD` is in it on
`Assets:B` and in the kept one on `Assets:C` and `Assets:Z`, and names `Assets:C`):

```text
<check_commodity>:0: Missing Commodity directive for 'PDB' in 'Liabilities:T'
-- postings, entries and prices with and without the plugin lines: same (10 rows)
check-commodity-rejected.beancount:14: You may not have more than one auto-posting per currency
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:C'
-- postings, entries and prices with and without the plugin lines: same (10 rows)
```

check-commodity-twice (three lines, three runs) and check-commodity-parse (the parser's errors, then the findings on what
it kept):

```text
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
-- postings, entries and prices with and without the plugin lines: same (10 rows)
check-commodity-parse.beancount:11: Invalid token: 'this'
check-commodity-parse.beancount:11: Invalid token: 'line'
check-commodity-parse.beancount:11: Invalid token: 'is'
check-commodity-parse.beancount:11: Invalid token: 'not'
check-commodity-parse.beancount:11: Invalid token: 'a'
check-commodity-parse.beancount:11: Invalid token: 'directive'
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'
-- postings, entries and prices with and without the plugin lines: same (11 rows)
```

check-commodity-order (booking error, `document` warning, then the plugin lines in order: `check_commodity`, `noduplicates`
twice, `sellgains`; then steps 4 to 6):

```text
check-commodity-order.beancount:57: You may not have more than one auto-posting per currency
check-commodity-order.beancount:53: File does not exist: "/nonexistent/statement.pdf"
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cur'
<check_commodity>:0: Missing Commodity directive for 'PDG' in 'Price Directive Context'
check-commodity-order.beancount:59: Duplicate entry: ...
check-commodity-order.beancount:64: Duplicate entry: ...
check-commodity-order.beancount:70: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
check-commodity-order.beancount:52: Unused Pad entry
check-commodity-order.beancount:51: Balance failed for 'Assets:Bf': expected 9 EUR != accumulated 0 EUR (9 too little)
check-commodity-order.beancount:50: Duplicate open directive for Assets:Other
check-commodity-order.beancount:47: Invalid reference to inactive account 'Assets:Late'
check-commodity-order.beancount:44: Invalid currency USD for account 'Assets:Cur'
check-commodity-order.beancount:43: Duplicate balance assertion with different amounts
check-commodity-order.beancount:38: Duplicate commodity directives for 'ZZZ'
check-commodity-order.beancount:34: Transaction does not balance: (-1 EUR)
-- postings, entries and prices with and without the plugin lines: same (60 rows)
```

check-commodity-plugins-first, `-middle`, `-last` (the same duplicate, the same sale 1 short and the same `USD`, the three
plugin lines in three orders; the sale and the duplicate are one line each, the duplicate's text is cut):

```text
== check-commodity-plugins-first.beancount     (check_commodity, sellgains, noduplicates)
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cash'
check-commodity-plugins-first.beancount:18: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
check-commodity-plugins-first.beancount:27: Duplicate entry: ...
== check-commodity-plugins-middle.beancount    (noduplicates, check_commodity, sellgains)
check-commodity-plugins-middle.beancount:27: Duplicate entry: ...
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cash'
check-commodity-plugins-middle.beancount:18: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
== check-commodity-plugins-last.beancount      (sellgains, noduplicates, check_commodity)
check-commodity-plugins-last.beancount:18: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
check-commodity-plugins-last.beancount:27: Duplicate entry: ...
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cash'
```

check-commodity-implicit, check-commodity-implicit-reversed (both print the same four lines; the entries differ from the
journal without the lines because `auto_accounts` and `implicit_prices` add some, not because of this plugin):

```text
<check_commodity>:0: Missing Commodity directive for 'BTC' in 'Assets:X'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:X'
<check_commodity>:0: Missing Commodity directive for 'DAI' in 'Assets:Y'
<check_commodity>:0: Missing Commodity directive for 'ETH' in 'Assets:Y'
```

Several files, `a` (root) with `b` and `c`, and `b` as the root (`b` has no line; the lines of `c` and `a` are in included files and run nothing):

```text
== check-commodity-a.beancount (root) + check-commodity-b.beancount + check-commodity-c.beancount
<check_commodity>:0: Missing Commodity directive for 'CAD' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'JPY' in 'Assets:A'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Z'
== check-commodity-b.beancount (root) + check-commodity-c.beancount + check-commodity-a.beancount
(no output)
```

`a` alone (`DECL` is not declared without `b`):

```text
<check_commodity>:0: Missing Commodity directive for 'DECL' in 'Assets:Y'
<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:Z'
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Z'
```

The configuration probes (`refused/`, and `check-commodity-no-config` beside the other probes; one journal, `USD` on
`Assets:A` and `Assets:B`, `USDX` on `Assets:AB` and `Assets:B`, `ZZZ` and `YYY` in a price directive; the line of the
probe is on the left):

```text
none, "", "{}"                          USD in Assets:A, USDX in Assets:AB, YYY and ZZZ in Price Directive Context
"{'Assets:A': 'USD'}"  (skip)           USD in Assets:B,  USDX in Assets:B,  YYY, ZZZ as before
"{'Assets:A$': 'USD$'}" (anchored)      USDX in Assets:AB, USD in Assets:B,  YYY, ZZZ as before
"{'Assets:A': 'USD', 'Assets:A': 'USDX'}"   USD in Assets:A, USDX in Assets:B (the last key only)
"{'.*': '.*'}"  (skip-all)              YYY and ZZZ in Price Directive Context only
"[]"            (list)                  <commodity_attr>:0: Invalid configuration for check_commodity plugin; skipping.
"abc"           (text)                  <load>:0: Error applying plugin "beancount.plugins.check_commodity":
"{'Assets:A': ['USD']}"  (value-list)   <load>:0: Error applying plugin "beancount.plugins.check_commodity":
"{'Assets:A': 5}"  (value-number)       <load>:0: Error applying plugin "beancount.plugins.check_commodity":
```

(The last three also print the `[run-ref.sh: Python source lines stripped ...]` marker. In every one of them what
`bean-query` lists is the same as without the line.)

## What an engine does

From the rules above, in this order:

1. Take the `plugin` lines of the root, in the order written; each line is one run at its place among the plugin lines.
   A line with a configuration string is refused by name, an empty one too.
2. `declared` = the names of every `commodity` directive of every file.
3. Over the entries that the plugin sees (every file, the transactions as booked and without those booking rejects, no
   padding transaction), collect pairs `(context, currency)`: for a posting, its account with the currency of its units,
   of its cost and of its price (a zero amount included); for a `balance`, the account and the currency of its amount;
   for an `open`, the account with each currency it lists; for a `price`, the context `Price Directive Context` with the
   commodity and with the currency of its amount.
4. Drop the currencies in `declared`. For each remaining currency take the smallest account of its pairs by code point
   (none: `Price Directive Context`).
5. List the currencies with an account, ordered by that account and then by currency, then the others by currency, and
   report each as an error `Missing Commodity directive for '<currency>' in '<account>'`.

## What ledgermill does

The plugin is built (`check_commodity.rs`; the table of supported plugins is `plugins.rs`). A `plugin` line naming it is read; a
configuration string on it, of any kind, and a module name written with a backslash, stay refused by name (`unsupported-syntax`,
`details.construct = "plugin"`, `details.name` the module as written; refused.md).

- **Runs.** One run per `plugin` line of the **root** file (those of the other files of a set are ignored, several-files.md),
  each run reporting every missing currency again, in the order the lines are written among the other plugins (`check-commodity-plugins-first`,
  `-middle`, `-last`). More than 256 lines, or more than 1,000,000 findings in all, is refused (`unsupported-syntax`,
  `check-commodity-limit`).
- **The entries.** Every file of the set: the transactions booking kept, as booked, and the `open`, `balance`, `commodity` and
  `price` directives as read. A transaction booking rejects is not there, and nothing a `pad` adds is.
- **The finding**: `missing-commodity` (error), one per currency and per `plugin` line, `details.commodity` the currency and
  `details.account` the smallest account that uses it, **always present**: a string, or JSON `null` for a currency only `price`
  directives use (the reference's text says `Price Directive Context`). The message says the same in words. Its place
  among the findings is after the booking errors and the `document` warnings and before the pad step (check-order.md).
- **Where it points**: file `<check_commodity>`, line 0, as the reference does. It is no file of the journal, and it is what the
  harness compares equal with the reference's first error.
- **A parse error** stops the checks, as for `noduplicates`: ledgermill reports the parser's errors only, where the reference runs
  the plugin on what its parser kept too (`check-commodity-parse.beancount`). The harness does not compare that probe's
  findings past the first error.
- **Nothing else changes**: `transactions()`, `postings()`, `prices()`, `value()`, `holdings()` and `format()` are those of the
  journal without the line.

Tests: `crates/ledgermill/tests/beancount_check_commodity.rs` (the probes above, the sets of several files, the refused
strings); the harness compares the probes with `bean-check` as part of the corpus, the sets in `severalSets` of `compare.ts`,
and `fuzz.ts --beancount` and `--multi` write the plugin line (now and then twice) and `commodity` directives for all, none or some
of the currencies a journal uses.

## Not settled

- **Entries a plugin line earlier adds.** `implicit_prices` and `auto_accounts` before the line add entries the plugin
  would see; they cannot change a finding (above), so the order of those lines against this one was not told apart by a
  probe, apart from both orders giving the same findings.
- **Why a price directive is last and never competes**: only the observable is recorded. A currency that is in price
  directives and on accounts names the account in every probe, and the price-only group follows the others in every
  probe, including one where an account name sorts after the context's text.
- **The configuration string** (above): the reading as Python literals and regular expressions is what the probes show, not
  a rule to build from; the escapes, flags, other literal forms (tuples, numbers as keys, nested mappings, concatenated
  strings) and what a pattern that does not compile does were not tried.
- Not tried: a `commodity` directive written inside a `pushtag` block (it carries no tag); a currency of one letter in a
  `price` directive; an `open` constraint that lists a currency twice; a very large number of currencies.
