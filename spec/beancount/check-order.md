# The order bean-check reports errors in

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-10-22.

Status: **built**. `check()` returns the Beancount findings in this order, not in line order. Each error that `bean-check` prints
twice is one finding. The `Transaction does not balance` error is last, and a `document` warning comes before every error.

`bean-check` prints its errors in the order they are found, not in line order, and the harness (and
`check()`) is judged on the first one: its file and line, besides the verdict. The reference loads a
file in steps, each step runs over everything before the next starts, and each step has its own order.

## Rule

**Entry order.** Where a step "walks the entries", it walks them sorted by date and, within a date,
by this group and then by line:

1. `open`;
2. `balance`;
3. everything else (transaction, `pad`, `note`, `price`, `event`, `commodity`, `custom`, ...), in line
   order; a padding transaction comes straight after its `pad`, with the pad's line;
4. `close` and `document`.

So a balance is checked before the transactions of its day, an `open` takes effect before the day's
transactions, and a `close` after them. `pad` and `balance` are in different groups: a pad on the day of
the balance comes after it (pad.md). The same order sorts the transactions list (source-lines-and-ordering.md).

**Steps**, in the order the errors come out:

1. **Parsing**, file order: unreadable tokens, syntax errors, invalid dates, invalid account names,
   bad `open` booking method, duplicate metadata keys, `poptag`/`popmeta` of nothing, and
   **`Negative prices are not allowed`** (with a cost or without, on the posting; found as the file is read, so
   in file order with the others and before every booking error: `negative-price-order`,
   `negative-price-order-readable`), and
   **`Cost and price currencies must match`** (on the posting, in the same way; after `Negative prices are not allowed`
   when one posting has both; check-errors.md, `cost-price-currency-order`, `cost-price-currency-syntax`). Then, last,
   the tag and metadata pushes still open at the end of the file (reported on line 0).
   **One exception to file order:** a duplicate metadata key stands on its transaction's header, and comes out after
   what is said of the postings of that transaction, though the header is the earlier line ("A duplicate key and a
   posting's error", below). **ledgermill sorts these by line**, so it gives the duplicate key first.
2. **Booking**, walking the transactions: every error of balancing.md,
   lots-and-booking.md and inferred-cost-and-price.md except `Transaction does not balance`, which
   comes later. A transaction that fails here is dropped for everything after (balance and pad
   sums, and bean-query).
3. **Documents**, walking the entries: `File does not exist`.
   **Between 3 and 4, a step of its own when the root file has `plugin "beancount.plugins.noduplicates"`** (a plugin line
   of another file of a set does not count; a configuration string on it makes the plugin fail to apply, so the step
   does not run; each such line runs the step once more): `Duplicate entry`, walking the entries of the booked list
   (noduplicates.md: nothing a pad adds is in it yet).
   **The same place holds the step of `plugin "beancount.plugins.check_commodity"`**: `Missing Commodity directive`, on `<check_commodity>`:0, one per currency in the order
   check-commodity.md gives; it reads the booked list, so a transaction that failed to book is not in it (`check-commodity-order`, `check-commodity-plugins-first`, `-middle`, `-last`).
   **The same place holds the step of `plugin "beancount.plugins.unique_prices"`**: `Disagreeing price entries`, one per group of price entries (a day, a commodity and a quote currency) whose rates differ in value, in the order of the groups' first entries, on the
   file and line of the last entry that has the first entry's rate (unique-prices.md; `unique-prices-order`, `unique-prices-plugins-first`, `-middle`, `-last`). It reads the price entries as they stand at its own line, so the entries an
   `implicit_prices` line adds are seen only when that line is written before it (`unique-prices-implicit`, `-implicit-reversed`).
   **The same place holds the step of [`plugin "beancount.plugins.leafonly"`](leafonly.md)**: one error per
   directly used account with a descendant, in account component order. It reads the booked entries and points
   to the parent's first `open` as of that plugin line (`leafonly-order`, `leafonly-auto-accounts`).
   **The same place holds the step of `plugin "beancount.plugins.sellgains"`**: `Invalid price vs. proceeds/gains`, walking the booked
   transactions (sellgains.md). **Plugin errors follow the order of the `plugin` lines**: each line is a run at the point where it is
   written, so with `noduplicates` first its errors come before those of `sellgains`, and with `sellgains` first the other way
   round (`sellgains-plugins`, `sellgains-plugins-reversed`); a line written twice runs twice, in place (`sellgains-twice`).
   [`close_tree`](close-tree.md) changes the closes that subsequent plugins and validation see. Invalid generated
   closes are reported in step 6, not at the plugin line.
4. **Pad**, walking the entries: first, in walking order, "Attempt to pad an entry with cost" (on
   the balance line); then, after the walk, every `Unused Pad entry`, in pad order (date, then line).
   The padding transactions are added here.
5. **Balance assertions**, walking the entries (so padding is counted): for each `balance`, in this
   order, "Invalid reference to unknown account" or "Invalid reference to inactive account" (before
   the `open` date only), "Invalid currency 'C' for Balance directive", then "Balance failed".
6. **Validation**, one pass after the other, each walking the entries:
   1. `open`/`close`: `Duplicate open directive`, `Unopened account ... is being closed`, `Duplicate close
      directive` (so an `open` is looked at before a `close` of the same day);
   2. accounts used: unknown and inactive references, of every transaction, `pad` (the directive, then
      its transaction), `note`, `document` and `balance` (an unknown account only);
   3. currencies an account allows: `Invalid currency C for account`;
   4. `Duplicate balance assertion with different amounts`;
   5. `Duplicate commodity directives`;
   6. `Transaction does not balance`.

Within one entry, errors of the same kind (two unknown accounts of a transaction) come in no fixed
order but share their line. The first error of a journal is therefore: the first parsing error, else
the first booking error, and so on down the list; the line is the one each error is reported on
(check-errors.md, balance-directive.md, pad.md).

The step 1 errors are in file order only among themselves: what the parser does after a syntax error
is not predictable (check-errors.md), so for a journal with a parse error the first error is the
only one to rely on.

## A duplicate key and a posting's error

There is no probe file for this: ledgermill's first error is not the reference's, so the comparison harness would fail
on a journal of the corpus. The journal, run on 2026-12-25 with the same versions, its first line numbered 1:

```beancount
2026-01-01 open Assets:A
2026-01-01 open Assets:B

2026-01-02 * "duplicate key above a negative price"
  aa: 1
  aa: 2
  Assets:A  1 AAA @ -2 EUR
  Assets:B

2026-01-03 * "duplicate key above two currencies"
  aa: 1
  aa: 2
  Assets:A  1 AAA {2 EUR} @ 9 USD
  Assets:B  -2 EUR
```

`spec/beancount/run-ref.sh bean-check` on it prints, in this order (copies of the directives left out):

```text
7: Negative prices are not allowed: -2 EUR (see ...)
4: Duplicate metadata field on entry: KeyValue(key='aa', value=Decimal('2'))
13: Cost and price currencies must match: EUR != USD
10: Duplicate metadata field on entry: KeyValue(key='aa', value=Decimal('2'))
```

ledgermill gives the same findings on the same lines in the order 4, 7, 10, 13.

## Probe

`probes/check-order-phases.beancount`, `probes/check-order-dates.beancount`, and the existing
`probes/balance-directive-fails.beancount`, `probes/check-open-duplicate.beancount`,
`probes/pad-unused.beancount`, `probes/pad-account-errors.beancount`, and for the prices written with a minus sign
and the `plugin` lines `probes/negative-price-order.beancount`, `probes/negative-price-order-readable.beancount`,
`probes/sellgains-plugins.beancount`, `probes/sellgains-plugins-reversed.beancount`, `probes/sellgains-twice.beancount`

Command:

```sh
spec/beancount/show.sh spec/beancount/probes/check-order-phases.beancount
spec/beancount/show.sh spec/beancount/probes/check-order-dates.beancount
spec/beancount/show.sh spec/beancount/probes/balance-directive-fails.beancount
spec/beancount/show.sh spec/beancount/probes/check-open-duplicate.beancount
spec/beancount/show.sh spec/beancount/probes/pad-unused.beancount
spec/beancount/show.sh spec/beancount/probes/pad-account-errors.beancount
spec/beancount/show-sellgains.sh spec/beancount/probes/negative-price-order.beancount spec/beancount/probes/negative-price-order-readable.beancount spec/beancount/probes/sellgains-twice.beancount
spec/beancount/show-duplicates.sh spec/beancount/probes/sellgains-plugins.beancount spec/beancount/probes/sellgains-plugins-reversed.beancount
```

Only the `bean-check:` lines are kept below (the errors it printed, in its order, without the copy of
the directive after each).

## Output

`check-order-phases` has one error per step and its blocks are written in the reverse order of the
steps, so the lines of the output go down: 39 (parsing), 0 (parsing, end of file), 38 (booking), 34
(documents), 33 (unused pad), 32 (balance), 31 (duplicate open), 28 (inactive account), 25 (currency),
24 (duplicate assertion), 19 (duplicate commodity), 15 (does not balance).

check-order-phases:

```text
bean-check: check-order-phases.beancount:39: Invalid account name: Foo:Bad
bean-check: check-order-phases.beancount:0: Unbalanced pushed tag: 'left-open'
bean-check: check-order-phases.beancount:38: You may not have more than one auto-posting per currency
bean-check: check-order-phases.beancount:34: File does not exist: "/nonexistent/statement.pdf"
bean-check: check-order-phases.beancount:33: Unused Pad entry
bean-check: check-order-phases.beancount:32: Balance failed for 'Assets:Bf': expected 9 EUR != accumulated 0 EUR (9 too little)
bean-check: check-order-phases.beancount:31: Duplicate open directive for Assets:Other
bean-check: check-order-phases.beancount:28: Invalid reference to inactive account 'Assets:Late'
bean-check: check-order-phases.beancount:25: Invalid currency USD for account 'Assets:Eur'
bean-check: check-order-phases.beancount:24: Duplicate balance assertion with different amounts
bean-check: check-order-phases.beancount:19: Duplicate commodity directives for 'ZZZ'
bean-check: check-order-phases.beancount:15: Transaction does not balance: (-1 EUR)
```

`check-order-dates`: within a step the entries come by date (the later `UnLater` is last although
written first), and on the day 2026-02-05 in the order of the groups: the balance (line 18), then the
rest by line (pad 13 twice, transaction 14, note 17), then the document (11). In step 6.1 the duplicate
`open` (line 20) is before the unopened `close` (line 12) of the same day. The first two lines are step
5 (balance on an unknown account), the others step 6.2 (the balance again, an unknown account only).

check-order-dates:

```text
bean-check: check-order-dates.beancount:18: Invalid reference to unknown account 'Assets:UnBal'
bean-check: check-order-dates.beancount:21: Invalid reference to unknown account 'Assets:UnPad'
bean-check: check-order-dates.beancount:20: Duplicate open directive for Assets:Dup
bean-check: check-order-dates.beancount:12: Unopened account Assets:UnClose is being closed
bean-check: check-order-dates.beancount:7: Invalid reference to unknown account 'Assets:UnEarlier'
bean-check: check-order-dates.beancount:18: Invalid reference to unknown account 'Assets:UnBal'
bean-check: check-order-dates.beancount:13: Invalid reference to unknown account 'Assets:UnPad'
bean-check: check-order-dates.beancount:13: Invalid reference to unknown account 'Assets:UnPad'
bean-check: check-order-dates.beancount:14: Invalid reference to unknown account 'Assets:UnTxn'
bean-check: check-order-dates.beancount:17: Invalid reference to unknown account 'Assets:UnNote'
bean-check: check-order-dates.beancount:11: Invalid reference to unknown account 'Assets:UnDoc'
bean-check: check-order-dates.beancount:21: Invalid reference to unknown account 'Assets:UnPad'
bean-check: check-order-dates.beancount:4: Invalid reference to unknown account 'Assets:UnLater'
```

`balance-directive-fails`, `check-open-duplicate`, `pad-unused`, `pad-account-errors` (the first line
is a step 5 error, line 17, although lines 10 to 12 hold earlier ones):

balance-directive-fails:

```text
bean-check: balance-directive-fails.beancount:29: Balance failed for 'Assets:G': expected 5 USD != accumulated 0 USD (5 too little)
bean-check: balance-directive-fails.beancount:28: Balance failed for 'Assets:F': expected -500.00 EUR != accumulated 500 EUR (1000.00 too much)
bean-check: balance-directive-fails.beancount:27: Balance failed for 'Assets:E': expected 500 EUR != accumulated 500 EUR (0 too little)
bean-check: balance-directive-fails.beancount:26: Balance failed for 'Assets:D': expected 500 EUR != accumulated 500.51 EUR (0.51 too much)
bean-check: balance-directive-fails.beancount:25: Balance failed for 'Assets:C': expected 500 EUR != accumulated 500.0001 EUR (0.0001 too much)
bean-check: balance-directive-fails.beancount:24: Balance failed for 'Assets:B': expected 500.00 EUR != accumulated 499.989 EUR (0.011 too little)
bean-check: balance-directive-fails.beancount:23: Balance failed for 'Assets:A': expected 500.00 EUR != accumulated 500.011 EUR (0.011 too much)
bean-check: balance-directive-fails.beancount:30: Balance failed for 'Assets:H': expected 500.000 EUR != accumulated 500.0011 EUR (0.0011 too much)
bean-check: balance-directive-fails.beancount:31: Balance failed for 'Assets:I': expected 500.0 EUR != accumulated 500.11 EUR (0.11 too much)
```

check-open-duplicate:

```text
bean-check: check-open-duplicate.beancount:6: Duplicate open directive for Assets:C
bean-check: check-open-duplicate.beancount:7: Duplicate open directive for Assets:C
bean-check: check-open-duplicate.beancount:2: Duplicate open directive for Assets:A
bean-check: check-open-duplicate.beancount:10: Duplicate open directive for Assets:D
bean-check: check-open-duplicate.beancount:3: Duplicate open directive for Assets:B
```

pad-unused:

```text
bean-check: pad-unused.beancount:9: Unused Pad entry
bean-check: pad-unused.beancount:13: Unused Pad entry
bean-check: pad-unused.beancount:18: Unused Pad entry
bean-check: pad-unused.beancount:20: Unused Pad entry
bean-check: pad-unused.beancount:23: Unused Pad entry
bean-check: pad-unused.beancount:28: Unused Pad entry
```

pad-account-errors:

```text
bean-check: pad-account-errors.beancount:17: Invalid currency 'USD' for Balance directive: 
bean-check: pad-account-errors.beancount:19: Invalid reference to unknown account 'Assets:Never'
bean-check: pad-account-errors.beancount:10: Invalid reference to unknown account 'Equity:Missing'
bean-check: pad-account-errors.beancount:10: Invalid reference to unknown account 'Equity:Missing'
bean-check: pad-account-errors.beancount:12: Invalid reference to inactive account 'Equity:Closed'
bean-check: pad-account-errors.beancount:12: Invalid reference to inactive account 'Equity:Closed'
bean-check: pad-account-errors.beancount:18: Invalid reference to unknown account 'Assets:Never'
bean-check: pad-account-errors.beancount:18: Invalid reference to unknown account 'Assets:Never'
bean-check: pad-account-errors.beancount:19: Invalid reference to unknown account 'Assets:Never'
bean-check: pad-account-errors.beancount:14: Invalid currency EUR for account 'Equity:Usd'
bean-check: pad-account-errors.beancount:16: Invalid currency USD for account 'Assets:D'
```

`negative-price-order` and `negative-price-order-readable`: the prices written with a minus sign (with a cost or without) come out
with the parsing errors, in file order, before the two booking errors; the transaction that does not balance is last. The first file has an
unreadable token on line 24, the second has not:

negative-price-order:

```text
bean-check: negative-price-order.beancount:16: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order.beancount:20: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order.beancount:24: Invalid token: '¤'
bean-check: negative-price-order.beancount:33: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order.beancount:13: You may not have more than one auto-posting per currency
bean-check: negative-price-order.beancount:30: You may not have more than one auto-posting per currency
bean-check: negative-price-order.beancount:15: Transaction does not balance: (96 EUR)
```

negative-price-order-readable:

```text
bean-check: negative-price-order-readable.beancount:14: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order-readable.beancount:18: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order-readable.beancount:31: Negative prices are not allowed: -12 EUR (see ...)
bean-check: negative-price-order-readable.beancount:11: You may not have more than one auto-posting per currency
bean-check: negative-price-order-readable.beancount:28: You may not have more than one auto-posting per currency
bean-check: negative-price-order-readable.beancount:13: Transaction does not balance: (96 EUR)
```

The `plugin` lines (`show-duplicates.sh` for the first two, the duplicate's message cut to the kind and line of each side). `sellgains-plugins`
has `sellgains` first, the same sale 1 short written twice; its two reports come before the duplicate's. `sellgains-plugins-reversed` has
`noduplicates` first, and the duplicate comes first. `sellgains-twice` has three `sellgains` lines: the two reports, three times, each run after the other:

sellgains-plugins:

```text
bean-check: sellgains-plugins.beancount:13: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-plugins.beancount:18: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-plugins.beancount:18: Duplicate entry: Transaction at line 18 == Transaction at line 13
```

sellgains-plugins-reversed:

```text
bean-check: sellgains-plugins-reversed.beancount:17: Duplicate entry: Transaction at line 17 == Transaction at line 12
bean-check: sellgains-plugins-reversed.beancount:12: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-plugins-reversed.beancount:17: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
```

sellgains-twice:

```text
bean-check: sellgains-twice.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-twice.beancount:21: Invalid price vs. proceeds/gains: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
bean-check: sellgains-twice.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-twice.beancount:21: Invalid price vs. proceeds/gains: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
bean-check: sellgains-twice.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
bean-check: sellgains-twice.beancount:21: Invalid price vs. proceeds/gains: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
```

