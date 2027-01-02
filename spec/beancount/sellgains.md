# `plugin "beancount.plugins.sellgains"`

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-02.

Status: built. This note says what the plugin checks, which postings it adds up, how far apart the two sums may be, what it
prints and where its error stands among the others; "What ledgermill does" says how it is reproduced.

## Rule

The plugin looks at each transaction that has a posting with **both a cost and a price** (a sale `-5 STOCK {10 EUR} @ 12 EUR`,
or a purchase written with a price) and checks that the money that came in (or went out) for it is what the price says. It
adds the prices of those postings up, adds up the other postings that are not gains, and reports the transaction when the
two sums differ by more than a tolerance. It reports and changes nothing else: entries, prices, balances and `format` are
those of the journal without the line.

### The two sums

For a transaction as booking left it:

- **Expected**, per currency: the sum over the postings that have a cost and a price of **minus units times the price**,
  in the currency of the price. A sale of 5 units at `@ 12 EUR` expects `60 EUR`; a purchase of 5 at `@ 12 EUR` expects
  `-60 EUR`; a sale and a purchase in one transaction are added (`sellgains-currencies.beancount`, line 42: 60 - 55 is
  `5 EUR`, which 5 EUR of cash matches, and line 48, 4 EUR of cash, is reported). The price is the booked per-unit one:
  `@@ 60 EUR` on 5 units is 12 (`sellgains-forms.beancount`, lines 30 and 35); a total price that does not divide, `-3 ... @@ 10 EUR`,
  is `3.333333333333333333333333333` (28 digits) and three times it is `9.999999999999999999999999999`
  (`sellgains-tolerance.beancount`, line 154). Numbers have 28 significant digits, so `-7 ... @@ 10 EUR`
  comes back to exactly `10` (line 164). The cost does not matter, nor how it is written: `{10 EUR}`, `{}`, `{{50 EUR}}`,
  `{10 EUR, 2026-01-02}` give the same result (`sellgains-forms.beancount`, lines 15 to 40). A negative price is the
  booking error of check-errors.md, and the plugin uses the price without its sign: `@ -12 EUR` expects `60 EUR` for
  5 units sold (`sellgains-negative-price.beancount`, line 20, `(60 EUR) vs. (-60 EUR)`). A price of zero expects nothing:
  the expected side is empty, and 1 EUR of cash against it is reported (`sellgains-currencies.beancount`, lines 91 and 96).
- **Proceeds**, per currency: the sum of the **weight** of every posting that has **no cost** and is not an Income posting
  (below). The weight is the units, or units times the booked per-unit price when the posting has a price: `70 USD @@ 60 EUR` is
  `60 EUR`, `70 USD @ 0.9 EUR` is `63.0 EUR`, `7 USD @@ 10 EUR` is `10 EUR` and `3 USD @@ 10 EUR` is `9.999999999999999999999999999 EUR`
  (`sellgains-proceeds.beancount`, lines 80 to 90 and 120 to 125). An amount elided in the source counts as booked: the cash
  worked out from the gain written (line 36), the gain left to work out is not part of it anyway (line 30). A
  posting for 0 is nothing: an empty sum prints as `()`.
- A sale paid in another currency has proceeds in that one and none in the price's: `(60 EUR) vs. (70 USD)`, and a fee in
  dollars next to euro proceeds is an extra sum in dollars (`sellgains-currencies.beancount`, lines 78 and 84). Postings with a
  cost never add to the proceeds: two sales in one transaction have each other's cost postings left out, and the sums of
  their prices and of the cash are compared as a whole (lines 22 to 36, one error for 114 against 115).

**Which postings count as proceeds** is a matter of the account's root. A posting counts when its account is under the root of
**Assets, Liabilities, Equity or Expenses**; the Income root is left out, and so is a root that is none of the four. Not the name
`Income` inside the account: `Assets:Income` and `Expenses:Income` count (`sellgains-proceeds.beancount`, line 56, no
report where both are 30), a fee under `Expenses` counts (lines 24 and 30), `Liabilities` counts (line 62, 70 less 10 is 60) and so
does `Equity` (lines 68 and 74). The Income sign does not matter: a positive Income posting is left out too (line 51, 40 against
60). Several Income postings: none counts (line 45).

**Renamed roots** (`option "name_income"` and the four others, root-names.md). The root is the name the file **ends with**, and
the test is "under one of the four names of the other roots", not "not under the Income name":

- `name_income "Revenus"`: `Revenus:Gains` is left out, `Expenses:Fees` counts (`sellgains-roots-income.beancount`, lines 17 to 27).
- `name_assets`, `name_equity` and `name_expenses` renamed: the new names count, `Income` is left out
  (`sellgains-roots-others.beancount`).
- An `Income:Gains` written above `option "name_income" "Revenus"` is a valid account where it stands, and the file ends with
  another name for the income root: the posting is under no root that counts and is left out like any Income posting
  (`sellgains-roots-after.beancount`, line 17, cash right at 60, and line 22, 1 short, the only report).
- An account under a root that was renamed away (`Assets:Cash` once `name_assets` says `Actifs`) is a parse error of the
  reference (`Invalid account name`), the transaction stays in its list, and the posting counts for nothing:
  `(60 EUR) vs. ()` for a cash of 60 (`sellgains-roots-unknown.beancount`, line 17, after the parse error at 19).
- **Two roots with one name** (root-names.md): a posting under it counts as soon as one of the roots
  of that name is one of the four. `name_income "Expenses"`, `"Assets"`, or `name_expenses "Income"`, `name_equity "Income"`:
  the shared name counts, the income root does not win. And the exchange of the names of the Income and Expenses roots
  gives what the names say (Income's name belongs to Expenses now, and counts), nothing is reported on its journal
  (`sellgains-roots-income-takes-expenses`, `-income-takes-assets`, `-expenses-takes-income`, `-equity-takes-income`,
  `-swap`).

### Which transactions are looked at

- **A posting that has a cost and a price.** The sign of the units does not matter: a sale, a purchase written with a price
  (`sellgains.beancount`, line 42: the cash is 5 short of `-60 EUR`; line 46 is right and has a gain posting that
  is a loss), `{}` and `{{}}` on a purchase (`sellgains-forms.beancount`, lines 45 and 49). With no price, or with a
  price and no cost, a posting is not a sale: line 32 (cost, no price) and line 37 (price, no cost) of `sellgains.beancount`
  have a cash that would not match and give no report. A price equal to the cost is a sale like another, with a cash that
  matches (line 51, no gain posting).
- **Only the postings of the transaction are summed**, however many sales it has: one error at most per transaction, with all
  the currencies in it (below). A sale split over two postings adds up (line 65).
- **A transaction with a posting that has a cost and NO price is not checked at all.** The posting can be a purchase
  (`1 OTHER {7 EUR}`), a sale of lots (`-1 OTHER {10 EUR}`), written before or after the sale that has a price: whatever the
  cash is, there is no report (`sellgains-proceeds.beancount`, lines 96, 102 and 108: the cash is wrong whether the posting at
  cost is counted, with its cost 7, or left out). The control at line 114, the same cash with the extra
  posting at no cost, is reported. A booking that spreads a sale over several lots keeps the price on each posting, so it is
  still a sale (`sellgains-lots.beancount`, line 28, one report for a sale that takes two lots; `sellgains-lots-none.beancount`,
  line 20, `NONE` booking with a cost no lot has).
- **The transactions booking kept.** A transaction booking rejects (`No position matches`, `Not enough lots`, two elided
  amounts) is not in the list the plugin walks: the same wrong cash gives no report (`sellgains-rejected.beancount`, the
  transactions of lines 15, 20 and 25 give only booking errors, the one of line 30 is reported). One that **does not balance** is kept and reported, and gets its
  `Transaction does not balance` error later, last (line 35 twice). A transaction with a parse error on a posting
  (an unknown root) is kept (above). A padding transaction does not exist yet when the plugin runs (the pad step comes
  after, check-order.md), and none has a cost.
- **Every flag**: `!` and the `txn` keyword are checked like `*` (`sellgains.beancount`, lines 55 and 60).
- **A negative price next to a cost** is a booking error of the reference on each such posting (the line of the posting, 16 and 21 of
  `sellgains-negative-price.beancount`), but the transaction is **kept**: `bean-query` lists its postings (nine rows for the three
  transactions, with and without the plugin line) and the plugin looks at it. There is no `Transaction does not balance` with it, as there is
  for a negative price with no cost (check-errors.md): the weight of the posting is its cost. The booking error comes first, the plugin's
  report after it (the order below).
- **A posting left to work out with a cost and a price missing the number** (`@ EUR` next to a cost) is a booking error of
  the reference (inferred-price-with-cost.beancount, refused) that **crashes the plugin**: `<load>:0: Error applying plugin`, and
  the reports of the other sales are lost (`refused/sellgains-inferred-price.beancount`). This is the plugin's only failure
  but for the configuration string.

### How far apart the sums may be: the tolerance

The transaction is reported when, for some currency, **expected minus proceeds is more than the tolerance in size** (the
figure itself is allowed: a difference of exactly the limit passes). The limit, per currency, is **twice the tolerance the
transaction balances with** (balancing.md: half of the last place of the coarsest amount written in the currency, integers not
counting, zero when no amount has a decimal place), that is **one unit of the last place of the coarsest amount**: `10^-p` for
the fewest decimal places `p` among the postings of that currency.

| the amounts of the currency | the limit | shown by (`sellgains-tolerance.beancount`) |
|---|---|---|
| whole numbers only | 0: any difference, `0.001`, is reported (and `1E-27`, below) | line 22 |
| one decimal | 0.1 | line 27 passes at 0.10, line 32 reports 0.11 |
| two decimals | 0.01 | lines 37 and 47 pass at 0.01 (either sign), lines 42 and 52 report 0.0101 |
| three decimals | 0.001 | line 57 passes, line 62 reports 0.0011 |

- **The coarsest amount wins**: cash with four decimals, a gain with two: the limit is 0.01 (lines 67 to 77: 0.01 passes either way
  round, 0.0101 is reported).
- **Which postings give the decimals**: the units of any posting in the currency, the Income postings included: a whole cash against a gain written with two decimals has the limit 0.01 (lines 82 and 87).
  Not an amount that was **left to work out**: the gain of `sellgains-proceeds.beancount`, line 125 (`3 USD @@ 10 EUR` with the gain elided) is
  worked out with 27 places, and if those gave the limit it would be `10^-27`, which the difference of `10^-27` meets; the line is reported, so
  the limit there is 0, and line 120 (`7 USD @@ 10 EUR`, the same shape, exactly 10) passes. Not the decimals of the **price** (line 92: price `12.01`, whole amounts, reported), of the **cost** (line 97), of the
  **units of the lot** (line 102, `-1.00 STOCK`), of **another currency** (line 107: dollars `0.00` next to euros),
  nor the number of postings: four postings of proceeds with two decimals each have the limit 0.01 as one has (lines 114
  and 122: 0.01 passes, 0.011 is reported).
- **Each currency has its own limit**, and the report is one for the transaction: euros with two decimals off by 0.01 and dollars
  whole and exact pass (line 130), dollars with one decimal off by 0.1 pass (line 138), dollars off by 0.11 are reported although the
  euros pass, and the difference printed shows every currency that differs at all, `(0.110 USD, -0.01 EUR)` (line 146).
- **A total price with a rest**: `-3 STOCK {10 EUR} @@ 10 EUR` against 10 EUR of cash, whole numbers, is reported (the expected side is
  `9.999999999999999999999999999`, the limit 0), the same with `10.00 EUR` of cash passes (lines 154 and 159).
- The options that move the tolerance of balancing move the plugin's limit with it, and keep the factor of two: the
  multiplier (`tolerance_multiplier`; its old name `inferred_tolerance_multiplier` still works and is an error on its
  own line, `Renamed to 'tolerance_multiplier'`: `refused/sellgains-tolerance-multiplier-old-name.beancount`), `inferred_tolerance_default` for a currency
  (`EUR:0.05`: limit 0.10 where the amounts are whole, and it raises the limit of a currency with decimals too; `EUR:0.001` does not lower it),
  and `infer_tolerance_from_cost` (units with decimals at a cost give the transaction a tolerance). The `*:` default is for a currency with no decimal place only. ledgermill refuses every
  one of these options (refused.md), so the limit above is the only one to build
  (`refused/sellgains-tolerance-multiplier`, `-tolerance-options`, `-tolerance-default-star`, `-tolerance-cost`).

### The error

- **Text**: `Invalid price vs. proceeds/gains: (E) vs. (P); difference: (D)`, where `E` is the expected side, `P` the proceeds and `D`
  `E - P`, each a list of amounts by currency (`60 EUR`, `(55 USD, 60 EUR)`, `()` when empty). Zero amounts do not
  show, and the places are those of the sums: `63.0 EUR`, `7.50 EUR`, `-0.000000000000000000000000001 EUR`. The currencies come
  out in the reference's own order, `USD`, `EUR`, `JPY`, `CAD`, `GBP` first, the others as the postings were written
  (`sellgains-currencies-order.beancount`). ledgermill need not copy the wording (check-errors.md says the same of the other messages); what matters is that a
  finding carries the expected sums, the proceeds and the difference by currency.
- **Where it points**: the **header line** of the transaction, in the file the transaction is in (`sellgains.beancount:22` for
  the header on line 22, not a posting's line); in an included file, that file's own line (`several-files/`, below).
- **Severity**: an error. `bean-check` prints it, exits 1 and still lists every transaction (the plugin does not drop anything:
  `show-sellgains.sh -d` finds the postings `bean-query` lists the same with the plugin lines and without them, for every probe).
- **How many**: one per transaction at most, whatever the number of sales or currencies that differ
  (`sellgains-currencies.beancount`, lines 36, 62 and 70: one error each for two sales off by one, a currency off, and two currencies off).
  One more per `plugin` line (below).

### The plugin line

- **Once per line.** Each line is a run: two lines report every sale twice, three lines three times, in run order, each run
  in walk order (`sellgains-twice.beancount`: the lines 16 and 21 three times, with one line carrying a comment, one a tab and
  one at the end of the file).
- **A configuration string stops it**: `plugin "beancount.plugins.sellgains" "…"` makes the reference fail to apply the plugin
  (`<load>:0: Error applying plugin "beancount.plugins.sellgains"`), and no sale is reported
  (`refused/sellgains-config.beancount`). The shape of `auto_accounts`, `implicit_prices` and `noduplicates` (auto-accounts.md,
  noduplicates.md): ledgermill refuses it by name.
- **In a set of several files only the root's line counts** (several-files.md). `sellgains-a.beancount` carries the line,
  and `sellgains-b.beancount` and `sellgains-c.beancount` do or do not; the check then runs over the entries of every file, each
  error on the file and line of its own transaction. With the root `a` (and `b`, `c` after it in either order) there are three errors; with root
  `b` there is none whatever follows (`probes/several-files/`). The walk is by date, then line, and the file does not come in: `c`'s sale of
  2026-01-03 on line 6 comes before `a`'s on line 14 (the files given `a c b` or `a b c`).

### Where it stands among the other errors

After parsing, booking and `document`, **before the pad, balance and validation steps** of check-order.md, like the other plugins
that report. `sellgains-order.beancount` has one error per step of check-order.md and two sales, written last, one on the
earliest date:

```text
parsing     (63) Invalid account name
booking     (55) You may not have more than one auto-posting per currency
documents   (51) File does not exist
sellgains   (57) the sale dated 01-02   then   (27) the sale dated 01-04
pad         (50) Unused Pad entry
balance     (49) Balance failed
validation  (48) Duplicate open directive (62) unknown account (45) inactive account (42) currency
            (41) duplicate assertion (36) duplicate commodity (32) Transaction does not balance
```

Inside one run the errors come **in the walk order of the entries** (check-order.md: date, then the kind of entry, then line): the sale
dated 01-02 on line 57 is before the one dated 01-04 on line 27.

**With other plugins, the order of the lines decides.** `noduplicates` and `sellgains` each run where their line is: with `sellgains`
first, its two reports of two copies of a wrong sale come before the duplicate's (`sellgains-plugins.beancount`: lines 13 and 18,
then the duplicate at 18), with `noduplicates` first the duplicate comes first (`sellgains-plugins-reversed.beancount`). `auto_accounts`
and `implicit_prices` add no error and change nothing the plugin looks at (both files have them, in the order of the lines).

### Nothing is dropped

The plugin returns the entries it was given. `bean-query` lists the same postings with and without the line for every probe
(`show-sellgains.sh -d`), the prices table is the same, and `bean-format` leaves the plugin line as written, like any other
line (the only difference is the line itself). The transactions booking rejects are missing from `bean-query` with or without
the line.

## Probe

- `probes/sellgains.beancount`: which transactions are looked at: a match, a cash 1 short and 1 over, a cost without a price, a price
  without a cost, a purchase with a cost and a price (off, and right), a sale at its cost, `!`, `txn`, a sale over two postings.
- `probes/sellgains-proceeds.beancount`: which postings count: fees, liabilities, equity, `Assets:Income`, `Expenses:Income`, Income
  postings (two, one of the other sign), an elided cash and gain, the weight of a posting with a price (`@@`, `@`, the digits of
  `@@`), a posting with a cost and no price (before and after the sale), the same without the cost.
- `probes/sellgains-tolerance.beancount`: the limit with none to three decimals, either sign, both sides of it; the coarsest amount;
  where the decimals can come from; the number of postings; two currencies; `@@` that does not divide.
- `probes/sellgains-currencies.beancount`: two sales in one transaction, a sale and a purchase, euros and dollars (right, one
  off, both off), proceeds in dollars, a fee in dollars, a price of zero, a sale with only a gain.
- `probes/sellgains-forms.beancount`: `{}`, `{{}}`, `@@`, a cost with a date, purchases with `{}` and `{{}}`, a price of zero,
  a price equal to the cost, units with places.
- `probes/sellgains-currencies-order.beancount`: seven currencies, the order the message lists them in.
- `probes/sellgains-lots.beancount`, `sellgains-lots-none.beancount`: a sale over several lots; `NONE` booking.
- `probes/sellgains-negative-price.beancount`: a price written with a minus sign.
- `probes/sellgains-rejected.beancount`: sales booking rejects (three ways), one it keeps, one that does not balance.
- `probes/sellgains-order.beancount`: one error per step of check-order.md and two sales.
- `probes/sellgains-plugins.beancount`, `sellgains-plugins-reversed.beancount`: with `noduplicates`, `auto_accounts` and
  `implicit_prices`, both orders.
- `probes/sellgains-twice.beancount`: three `plugin` lines.
- `probes/sellgains-roots-income.beancount`, `-roots-others.beancount`, `-roots-after.beancount`, `-roots-unknown.beancount`:
  renamed roots.
- `probes/sellgains-roots-income-takes-expenses.beancount`, `-roots-income-takes-assets.beancount`,
  `-roots-expenses-takes-income.beancount`, `-roots-equity-takes-income.beancount`, `-roots-swap.beancount`:
  two roots sharing a name or swapping names.
- `probes/several-files/sellgains-a.beancount` (the root, with the line), `sellgains-b.beancount` (no line, a sale 1 over and one
  right), `sellgains-c.beancount` (the line, on a day shared with `a`).

Refused (`probes/refused/`, not run by the harness): `sellgains-config.beancount` (a configuration string),
`sellgains-inferred-price.beancount` (a cost with a price left out: the plugin fails),
`sellgains-tolerance-multiplier`, `-tolerance-multiplier-old-name`, `-tolerance-options`, `-tolerance-default-star`, `-tolerance-cost`
(the tolerance options).

Command (a Python traceback replaced by a marker; `-d` also compares the postings with and without the plugin lines):

```sh
spec/beancount/show-sellgains.sh -d spec/beancount/probes/sellgains*.beancount
spec/beancount/show-sellgains.sh spec/beancount/probes/refused/sellgains*.beancount
spec/beancount/show-sellgains.sh -r spec/beancount/probes/several-files/sellgains-a.beancount spec/beancount/probes/several-files/sellgains-b.beancount
spec/beancount/show-sellgains.sh -r spec/beancount/probes/several-files/sellgains-b.beancount spec/beancount/probes/several-files/sellgains-a.beancount
spec/beancount/show-sellgains.sh -r spec/beancount/probes/several-files/sellgains-a.beancount spec/beancount/probes/several-files/sellgains-c.beancount spec/beancount/probes/several-files/sellgains-b.beancount
```

`show-sellgains.sh` prints one line per error `bean-check` prints (cut to 150 characters, the copy of the transaction under
each dropped), and with `-d` whether the postings `bean-query` lists changed when the `plugin` lines were blanked. Its `-r`
reads the files as one ledger, the first the root, like `show-several-files.sh`. Below, `Invalid price vs. proceeds/gains` is
written `PVP`.

## Output

sellgains (lines 22 and 27, the cash off either way; 42, the purchase; 55, 60 and 65, `!`, `txn` and a sale over two
postings; the others give nothing):

```text
sellgains.beancount:22: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains.beancount:27: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
sellgains.beancount:42: PVP: (-60 EUR) vs. (-55 EUR); difference: (-5 EUR)
sellgains.beancount:55: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains.beancount:60: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains.beancount:65: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
-- postings with and without the plugin lines: same
```

sellgains-proceeds (36 the cash worked out as 59; 41 no gain posting, 50; 51 the Income posting of the other sign, 40; 74 equity
1 short; 85 `70 USD @ 0.9 EUR`, 63.0; 114 the control for the three skipped sales; 125 `3 USD @@ 10 EUR`; lines 24, 30, 45, 56, 62,
68, 80, 90, 96, 102, 108 and 120 give nothing):

```text
sellgains-proceeds.beancount:36: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-proceeds.beancount:41: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-proceeds.beancount:51: PVP: (60 EUR) vs. (40 EUR); difference: (20 EUR)
sellgains-proceeds.beancount:74: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-proceeds.beancount:85: PVP: (60 EUR) vs. (63.0 EUR); difference: (-3.0 EUR)
sellgains-proceeds.beancount:114: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-proceeds.beancount:125: PVP: (10 EUR) vs. (9.999999999999999999999999999 EUR); difference: (0.000000000000000000000000001 EUR)
```

sellgains-tolerance (the ok lines, 27, 37, 47, 57, 67, 77, 82, 114, 130, 138, 159 and 164, give nothing):

```text
sellgains-tolerance.beancount:22: PVP: (12.001 EUR) vs. (12 EUR); difference: (0.001 EUR)
sellgains-tolerance.beancount:32: PVP: (12.11 EUR) vs. (12.0 EUR); difference: (0.11 EUR)
sellgains-tolerance.beancount:42: PVP: (12.0101 EUR) vs. (12.00 EUR); difference: (0.0101 EUR)
sellgains-tolerance.beancount:52: PVP: (11.9899 EUR) vs. (12.00 EUR); difference: (-0.0101 EUR)
sellgains-tolerance.beancount:62: PVP: (12.0011 EUR) vs. (12.000 EUR); difference: (0.0011 EUR)
sellgains-tolerance.beancount:72: PVP: (60 EUR) vs. (60.0101 EUR); difference: (-0.0101 EUR)
sellgains-tolerance.beancount:87: PVP: (12.02 EUR) vs. (12 EUR); difference: (0.02 EUR)
sellgains-tolerance.beancount:92: PVP: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)
sellgains-tolerance.beancount:97: PVP: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)
sellgains-tolerance.beancount:102: PVP: (12.0100 EUR) vs. (12 EUR); difference: (0.0100 EUR)
sellgains-tolerance.beancount:107: PVP: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)
sellgains-tolerance.beancount:122: PVP: (60 EUR) vs. (60.011 EUR); difference: (-0.011 EUR)
sellgains-tolerance.beancount:146: PVP: (55.110 USD, 60 EUR) vs. (55.0 USD, 60.01 EUR); difference: (0.110 USD, -0.01 EUR)
sellgains-tolerance.beancount:154: PVP: (9.999999999999999999999999999 EUR) vs. (10 EUR); difference: (-0.000000000000000000000000001 EUR)
```

sellgains-currencies:

```text
sellgains-currencies.beancount:36: PVP: (115 EUR) vs. (114 EUR); difference: (1 EUR)
sellgains-currencies.beancount:48: PVP: (5 EUR) vs. (4 EUR); difference: (1 EUR)
sellgains-currencies.beancount:62: PVP: (55 USD, 60 EUR) vs. (55 USD, 59 EUR); difference: (1 EUR)
sellgains-currencies.beancount:70: PVP: (55 USD, 60 EUR) vs. (54 USD, 59 EUR); difference: (1 USD, 1 EUR)
sellgains-currencies.beancount:78: PVP: (60 EUR) vs. (70 USD); difference: (-70 USD, 60 EUR)
sellgains-currencies.beancount:84: PVP: (60 EUR) vs. (2 USD, 60 EUR); difference: (-2 USD)
sellgains-currencies.beancount:96: PVP: () vs. (1 EUR); difference: (-1 EUR)
sellgains-currencies.beancount:101: PVP: (60 EUR) vs. (); difference: (60 EUR)
```

sellgains-forms (the `{}` and `{{}}` sales 20 and 25, `@@` 35, a cost with a date 40, the purchases 45 and 49, units with places 74):

```text
sellgains-forms.beancount:20: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-forms.beancount:25: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-forms.beancount:35: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-forms.beancount:40: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-forms.beancount:45: PVP: (-60 EUR) vs. (-50 EUR); difference: (-10 EUR)
sellgains-forms.beancount:49: PVP: (-60 EUR) vs. (-61 EUR); difference: (1 EUR)
sellgains-forms.beancount:74: PVP: (7.50 EUR) vs. (7 EUR); difference: (0.50 EUR)
```

sellgains-lots (a sale of two lots, 12 units at 12 is 144), sellgains-lots-none, sellgains-negative-price (the error of
booking is on the posting line, 16 and 21; the report on the header, 20):

```text
sellgains-lots.beancount:28: PVP: (144 EUR) vs. (143 EUR); difference: (1 EUR)
sellgains-lots-none.beancount:20: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-negative-price.beancount:16: Negative prices are not allowed: -12 EUR (see …)
sellgains-negative-price.beancount:21: Negative prices are not allowed: -12 EUR (see …)
sellgains-negative-price.beancount:20: PVP: (60 EUR) vs. (-60 EUR); difference: (120 EUR)
```

sellgains-rejected (three booking errors, then the reports at 30 and 35, then last the balance error of 35):

```text
sellgains-rejected.beancount:15: No position matches "Posting(account='Assets:Stock', units=-5 STOCK, cost=CostSpec(…
sellgains-rejected.beancount:20: Not enough lots to reduce "-50 STOCK {10 EUR}": 10 STOCK {10 EUR, 2026-01-02}
sellgains-rejected.beancount:28: You may not have more than one auto-posting per currency
sellgains-rejected.beancount:30: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-rejected.beancount:35: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-rejected.beancount:35: Transaction does not balance: (1 EUR)
```

sellgains-order:

```text
sellgains-order.beancount:63: Invalid account name: Foo:Bad
sellgains-order.beancount:55: You may not have more than one auto-posting per currency
sellgains-order.beancount:51: File does not exist: "/nonexistent/statement.pdf"
sellgains-order.beancount:57: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
sellgains-order.beancount:27: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-order.beancount:50: Unused Pad entry
sellgains-order.beancount:49: Balance failed for 'Assets:Bf': expected 9 EUR != accumulated 0 EUR (9 too little)
sellgains-order.beancount:48: Duplicate open directive for Assets:Other
sellgains-order.beancount:62: Invalid reference to unknown account 'Foo:Bad'
sellgains-order.beancount:45: Invalid reference to inactive account 'Assets:Late'
sellgains-order.beancount:42: Invalid currency USD for account 'Assets:Cur'
sellgains-order.beancount:41: Duplicate balance assertion with different amounts
sellgains-order.beancount:36: Duplicate commodity directives for 'ZZZ'
sellgains-order.beancount:32: Transaction does not balance: (-1 EUR)
```

sellgains-plugins, sellgains-plugins-reversed (the duplicate's message is the long repr of noduplicates.md, cut):

```text
sellgains-plugins.beancount:13: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-plugins.beancount:18: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-plugins.beancount:18: Duplicate entry: Transaction(meta={'filename': …
sellgains-plugins-reversed.beancount:17: Duplicate entry: Transaction(meta={'filename': …
sellgains-plugins-reversed.beancount:12: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-plugins-reversed.beancount:17: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
```

sellgains-twice (three lines, two sales):

```text
sellgains-twice.beancount:16: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-twice.beancount:21: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
sellgains-twice.beancount:16: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-twice.beancount:21: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
sellgains-twice.beancount:16: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-twice.beancount:21: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
```

Renamed roots (income: the cash 1 short at 22; others: 24 and 35; after: 22, the sale at 17 is not reported; unknown: the parse error at
19 first, then the sale at 17 whose cash is under the old name, the sale at 22, and the unknown account of check-order.md's validation step):

```text
sellgains-roots-income.beancount:22: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-roots-others.beancount:24: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-roots-others.beancount:35: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-roots-after.beancount:22: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-roots-unknown.beancount:19: Invalid account name: Assets:Cash
sellgains-roots-unknown.beancount:17: PVP: (60 EUR) vs. (); difference: (60 EUR)
sellgains-roots-unknown.beancount:22: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-roots-unknown.beancount:17: Invalid reference to unknown account 'Assets:Cash'
sellgains-roots-equity-takes-income.beancount:16: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-roots-expenses-takes-income.beancount:16: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-roots-income-takes-assets.beancount:15: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-roots-income-takes-expenses.beancount:16: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-roots-income-takes-expenses.beancount:21: PVP: (60 EUR) vs. (50 EUR); difference: (10 EUR)
sellgains-roots-swap.beancount: (no output)
```

The sets (`show-sellgains.sh -r`; `a` the root, `b` after it, then `b` the root, then `a c b`, `c` being a file with the line itself):

```text
== a + b
sellgains-a.beancount:14: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-b.beancount:3: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
== b + a (b is the root and has no line)
(no output)
== a + c + b
sellgains-c.beancount:6: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-a.beancount:14: PVP: (60 EUR) vs. (59 EUR); difference: (1 EUR)
sellgains-b.beancount:3: PVP: (60 EUR) vs. (61 EUR); difference: (-1 EUR)
```

With `c` as the root and `a` and `b` after it the same three errors come out; with `b` as the root and the others after it none.

Refused:

```text
refused/sellgains-config:                <load>:0: Error applying plugin "beancount.plugins.sellgains":
refused/sellgains-inferred-price:        …:22: Cannot infer price for postings with units held at cost
                                         <load>:0: Error applying plugin "beancount.plugins.sellgains":
refused/sellgains-tolerance-multiplier:  …:23 (60 EUR) vs. (60.01 EUR)   (and …:18 Transaction does not balance: (0.005 EUR))
refused/sellgains-tolerance-multiplier-old-name: …:6 Renamed to 'tolerance_multiplier'., then as above
refused/sellgains-tolerance-options:     …:27 (12.11 EUR) vs. (12 EUR)
refused/sellgains-tolerance-default-star: …:23 (12.11 EUR) vs. (12 EUR) and …:28 (12.011 EUR) vs. (12.00 EUR)
refused/sellgains-tolerance-cost:        …:23 (12.01 EUR) vs. (12 EUR)
```

## What ledgermill does

The plugin is built (`sellgains.rs`; the table of supported plugins is `plugins.rs`). A `plugin` line naming it is read; a configuration
string on it, and a module name written with a backslash, stay refused by name (`unsupported-syntax`, `details.construct = "plugin"`,
`details.name` the module as written; refused.md).

- **Runs.** One run per `plugin` line of the **root** file (those of the other files of a set are ignored, several-files.md), and each
  run reports every sale again. The findings of all the plugins come out by walking the `plugin` lines of the root, so with
  `noduplicates` and `sellgains` in one file they interleave in the order the lines are written (`sellgains-plugins` and `-reversed`).
  More than 256 lines, or more than 1,000,000 findings in all, is refused (`unsupported-syntax`, `sellgains-limit`).
- **The entries.** The transactions booking kept, as booked (cost and price per unit, elided amounts filled in, a sale over several lots
  as one posting per lot), in the walk order of check-order.md; a transaction booking rejects is not there, one that does not balance
  is. Nothing a `pad` adds is looked at.
- **Per transaction.** Skipped when a posting has a cost and no price, or none has a cost and a price. Expected, per currency, is the
  sum of `-units * |price|` over the postings with a cost and a price. Proceeds is the sum of the weights of the postings with no cost whose
  account root is the name of Assets, Liabilities, Equity or Expenses **at the end of the file**. A currency in either sum whose
  difference is more than `10^-p` (p the fewest decimal places among the **written** units of the transaction in that currency, integers not
  counting; none: 0) makes a finding. The numbers are 28 digits, with a total price divided before it is multiplied back, which gives
  the `9.999…` of `3 @@ 10`.
- **The limit leaves out an amount that was worked out.** A posting whose amount booking filled in gives no decimals to the limit, whatever
  places the sum left in it; otherwise `sellgains-proceeds.beancount`, line 125, would be forgiven by the places of its elided gain (the
  rule above). The same amount does count in the proceeds.
- **The finding**: `proceeds-mismatch` (error) on the header line of the transaction, in its own file, one per transaction and
  per plugin line, with `details.expected`, `details.proceeds` and `details.difference`, each a list of `{commodity, quantity}` (the
  currencies of that side, a zero left out; the difference has every currency that differs at all, the limit or not). It stands after the
  booking errors and the `document` warnings and before the pad step (check-order.md).
- **A negative price next to a cost** (`@ -12 EUR`, `@@ -60 EUR`) is a `booking-error` with `details.reason` `negative-price` on each
  such posting, and the transaction is **kept** in `transactions()` and `postings()`, as the reference keeps it, the price
  without its sign (check-errors.md). The plugin uses it so (`sellgains-negative-price.beancount`: the booking errors at 16 and 21, then the report at 20). The error stands with the
  parse errors, in file order, before every booking error, also in a file that does not read (`negative-price-order.beancount`; check-order.md).
  With no cost the same price still leaves the transaction out (check-errors.md).
- **Refused as before**: every tolerance option (`tolerance_multiplier`, `inferred_tolerance_multiplier`,
  `inferred_tolerance_default`, `infer_tolerance_from_cost`) and a cost with a price left to work out. An
  unknown root is not refused: the transaction a parse error left is the parser's business (see below).
- **Nothing else changes**: `transactions()`, `postings()`, `prices()`, `value()`, `holdings()` and `format()` are those of the
  journal without the line.

Tests: `crates/ledgermill/tests/beancount_sellgains.rs` (every probe above, and the sets of several files); the harness compares the
probes with `bean-check` as part of the corpus, the sets in `severalSets` of `compare.ts` (both orders of `sellgains-a`/`-b`, and `c`
first or in the middle), and `fuzz.ts --beancount` and `--multi` write the plugin line (now and then twice) and, in six journals of ten,
lots sold or bought with a price, the cash or the gain written so that the proceeds match, miss within the limit or miss beyond it.

## Not settled

- **The unknown root**: the reference keeps a transaction whose posting has an account under a renamed-away root and reports
  the sale on it (`sellgains-roots-unknown.beancount`); ledgermill stops at the first bad account of an entry and returns no
  transaction there (root-names.md), so its first error is the parse error, which is the reference's first error too, and the report at line 17 will not be there.
- **A cost and a price in two currencies** (`-5 STOCK {10 EUR} @ 12 USD`, a booking error of the reference): not probed
  for this plugin.
- **A posting that has a cost and a price under the Income root**, and a posting in the price's currency whose cost is in another:
  not tried.
- **Why a posting with a cost and no price stops the whole check**: all that is known is the result (three probes, before and after
  the sale, a purchase and a sale of lots). Whether it is any posting with a cost and no price, or one with other properties that all
  these share, is not told apart.
- **The order of the currencies in the message** (`USD`, `EUR`, `JPY`, `CAD`, `GBP`, then as written) was seen on one transaction
  (`sellgains-currencies-order.beancount`); it is of no use to ledgermill, whose findings list the currencies as it likes.
- **Which of the options beats which** for `inferred_tolerance_default` next to decimals: `EUR:0.05` raised the limit of a currency with
  two decimals and `*:0.05` did not; a smaller `EUR:` value did not lower it. Only the cases of the refused probes are kept.
- Not tried: `plugin_processing_mode`; a transaction with no posting; a sale whose proceeds posting is a `pad` source.
