# Changelog

All notable changes to ledgermill are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## Unreleased

### Added

- Beancount: account roots can start with a Unicode capital, share or swap names, and use escapes
  such as `"Act\ifs"` for `Actifs`. See [renamed roots](spec/beancount/root-names.md).

- Beancount: `plugin "beancount.plugins.leafonly"` reports a `non-leaf-account` error for each directly
  used account that has a descendant, including across included files. Transactions and postings are retained.
  See [the leafonly spec](spec/beancount/leafonly.md).
- Beancount: `plugin "beancount.plugins.close_tree"` closes opened descendants of a closed account, including
  across included files. Explicit descendant closes take precedence. Validation uses the generated closes without
  dropping transactions or postings. See [the close_tree spec](spec/beancount/close-tree.md).
- Beancount: `plugin "beancount.plugins.check_closing"` adds next-day zero balance assertions for marked
  postings, including postings in included files. See [the check_closing spec](spec/beancount/check-closing.md).

### Fixed

- Beancount: with booking fork 0.11.0, lots whose units and cost date are both omitted stay undated,
  including on later reductions. An explicit date selector cannot match them. If a sale needs to order
  undated lots by date, only that transaction is rejected with `booking-error` (`ambiguous-lot-match`);
  inventory is unchanged. See [sales of undated lots](spec/beancount/lots-and-booking.md#sales-of-undated-lots).
- Beancount: STRICT and STRICT_WITH_SIZE accept a full sale or buyback when the rounded sum of the
  matching lots equals the requested quantity. See [full sales at the precision limit](spec/beancount/lots-and-booking.md#full-sales-at-the-precision-limit).
- hledger: a later `commodity EUR` with no sample amount clears the decimal mark an earlier `commodity` directive
  gave, as in hledger. After `commodity 1.000,00 EUR` and `commodity EUR`, `12.5 EUR` was read as 125 with no
  finding; it is 12.5. **Amounts of a journal with such a line can change.**
- hledger: with several `format` lines under one `commodity`, each sample is read with the mark from before the
  directive, as in hledger, and no longer with the one the line above it gives.
- hledger: a number can start with a comma after a commodity symbol (`EUR ,5`), in amounts and in the sample of
  `commodity`, `format` and `D`. It was a `parse-error`.
- hledger: a line of only blanks no longer ends the block of `account`, `payee`, `tag`, `commodity SYMBOL` or
  `python`, also as a last line without a newline; an empty line still ends all but `python`'s. A `format` line counts
  wherever it stands in its `commodity` block: after a line of blanks it was a `parse-error`, and the amounts were read
  without it. **Amounts of a journal with such a line in a `commodity` block can change.** See [blank lines](spec/hledger/blank-lines.md).
- hledger: every blank character (a no-break space, a form feed, U+3000 and the other space separators) indents a
  line, makes it blank and separates the words of `tag`, `apply account`, `end apply tag` and period expressions.
  **Some journals that were accepted are now refused** as hledger refuses them (`tag t<NBSP>x`, two such blanks in a
  row in `apply account`), and a line of such blanks now ends a transaction.
- hledger: the `type:` tag of an `account` directive is read only from the comment on its line and the `;` lines
  directly under it. **A tag after that comment ended no longer declares a conversion account, so transactions can
  change or stop balancing.**
- hledger: the last line of a file with no newline after it is refused where hledger refuses it. **A journal that was
  accepted is now a `parse-error`** when it ends inside a `comment` block (`end comment` included), with
  `apply account` or `end tag`, with `Y`, `year`, `apply year`, `end aliases` or `end apply account` followed by a
  blank, or with `end apply tag` not written with single spaces (which now takes no text after it either). See
  [source lines](spec/hledger/source-lines.md#a-last-line-with-no-newline).
- hledger: a carriage return that ends a file, with no newline, is part of the commodity symbol it touches, as in
  hledger. **The commodity of such an amount changes**, and a `format` line ending that way can be refused.
- hledger: a file included a second time has its number samples (`commodity`, `format`, `D`) read again with the
  marks then in force. **A journal that was accepted is now a `parse-error`** when a sample is left without a decimal
  mark, on its line in the included file. See
  [samples of a file read again](spec/hledger/includes.md#samples-of-a-file-read-again).
- hledger: a sample written with no commodity symbol (`D 1,000.00`, `commodity 1000`, `format 1,000.00`) while a
  `D` is in force is read as an amount of `D`'s commodity with `D`'s decimal mark, as in hledger; its own notation
  does not count. After `D 1.000,00 $` and `D 1,000.00`, `1,000 $` was 1000 and is 1.000. Some such lines that were
  a `parse-error` are accepted, and a `format` line of this kind under `commodity ""` is now one.
  **Amounts of a journal with such a line can change**, and so can the listed decimal places of `P` rates with no
  commodity after such a `D`. See
  [samples without a symbol](spec/hledger/directives-numbers.md#samples-without-a-symbol).
- hledger: the symbol of a `commodity` line keeps every blank that follows it directly but a space or a tab (a
  carriage return that ends the file, a no-break space). Such a line declared the symbol without it. **Amounts of a journal with such
  a line can change.**
- hledger: any blank may follow `alias`. `alias= b` or an unclosed `alias/a` written with a no-break space or another
  blank after the word is a `parse-error` on its line; some were accepted.
- hledger: `#` and `*` comments after `Y`, `year`, `apply year`, `end aliases` and `end apply account`, which hledger
  accepts, were a `parse-error`.
- hledger: a blank after the account of `apply account` is a `parse-error`, as in hledger. It was accepted.
- hledger: a blank inside the name of `account` or `apply account` (a tab, a no-break space) is a space, as in
  hledger and in postings. **Account names can change**, and such an `account` line now declares the account that
  postings name.

## 0.4.0 – 2026-12-29

`include` for hledger and Beancount, and four more Beancount plugins. This release matches hledger 1.52.4 and
Beancount 3.2.3 (beanquery 0.2.0).

### Breaking changes

Upgrading from 0.3.0. No public Rust item, wasm function or type in `@ledgermill/wasm/types` was removed, renamed
or given a new signature, and no finding code was removed or renamed. What a caller sees differently:

- **A failed include has its own codes:** `include-not-found`, `include-outside-set`, `include-cycle` and
  `include-conflict`. In 0.3.0 an `include` was `unsupported-syntax` (`include`) and hledger's `!include` a
  `parse-error`; Beancount's `!include` was not and is not an include. A failed Beancount include also
  comes out of `atCost`, `value` and `holdings` as the thrown finding, so match these codes wherever
  `unsupported-syntax` meant a refused ledger. `include-conflict` is on line 0.
- **A failed include in a set with both formats** (`check()` lists it in either case):
  - Beancount: `transactions()`, `postings()` and `prices()` hold only the hledger ledger's items, and `atCost`,
    `value` and `holdings` throw the Beancount finding;
  - hledger: all of them answer, hledger's part from what was read. Those answers are incomplete, so read
    `check()` first. A set of hledger files alone does the same.
- **Other new findings:** `proceeds-mismatch`, `duplicate-entry`, `disagreeing-prices` and `missing-commodity`, from
  the plugins that 0.3.0 refused; the `booking-error` reason `cost-and-price-currencies-differ`; and the
  `unsupported-syntax` constructs `include-limit`, `check-commodity-limit`, `noduplicates-limit`, `sellgains-limit`
  and `unique-prices-limit`. `missing-commodity` has the file `<check_commodity>` and line 0.
- **Gone:** the `booking-error` reason `cannot-infer-anything` and the `unsupported-syntax` construct
  `inferred-cost`. A bare `option` or `plugin` is a `parse-error`, no longer `unsupported-syntax`, so `atCost`,
  `value` and `holdings` no longer throw for it. Some journals that already failed now get another code, reason
  or line.
- **Journals accepted by 0.3.0 that now get an error:**
  - a cost and a price in two currencies (`{2 EUR} @ 9 USD`);
  - a negative price next to a cost (`{2 EUR} @ -9 EUR`);
  - units left out at a cost that round to zero (`zero-amount-at-cost`): `AAA {3000 EUR}` that works out to
    0.03 AAA, rounded to the one place of a `0.5 AAA` beside it;
  - a tag or link on an indented line after the first posting, or under a directive other than a transaction;
  - a lone `!`, `&`, `?`, `%` or `:` at the margin;
  - a STRICT sale of nearly all the units held, which is ambiguous;
  - some unbalanced transactions: a difference at the 28th digit, or one that the places of a posting with its
    price worked out used to allow;
  - a `.rules` file given to `load` (`unsupported-syntax`, `csv`).
- **Different figures for accepted journals:** which lots a booking takes (so cost and gain), the digits and order
  of booked rows, and hledger numbers without a commodity under `D`. A posting whose left-out units come to nothing
  is no longer listed. See Changed and Fixed below.
- `roots()` of a Beancount set with includes comes from the first file no other includes; 0.3.0 took the first
  file.
- `format()` now aligns a Beancount file that names one of the four new plugins; 0.3.0 left it unchanged. It now
  returns a `.rules` file unchanged.

### Deliberate differences from the reference tools

For includes; [spec/includes.md](spec/includes.md) has the rules.

- Each file counts once, however many includes reach it.
- An include resolves only among the files given to `load`, never on disk, and cannot climb above the set.
- A cycle that no starting file reaches is still an error for the set.
- `..` is worked out from the path alone: `gone/../part.journal` is read, where hledger refuses it if there is no
  `gone` directory.
- A Beancount include error is on the directive's line; the reference names no line of a file.
- An hledger file that includes itself by name is `include-cycle`; hledger skips the line.
- Beancount wildcard matches follow the order of the supplied files.
- Two Beancount inputs with one normalised path and different contents are `include-conflict`.
- Some unusual hledger wildcard forms are refused.
- `format()` leaves a Beancount file with an include unchanged.

### Added

- hledger: `include` and `!include`, of a literal path or a wildcard, are read from the files given to `load`. All
  the hledger files of a set are one ledger, each file counted once, and the files no other includes are where reading
  starts. Wildcard matches are read in the order of their paths. New findings `include-not-found`,
  `include-outside-set` and `include-cycle`. A few unusual wildcard forms are refused (numeric ranges, one-character
  and POSIX classes, some uses of `**` and of dot names, `..` after a wildcard). See `spec/includes.md`.
- Beancount: `load` resolves literal and wildcard includes within the supplied Beancount files, never on disk.
  Wildcards match in manifest order. The first file that no other file includes supplies ledger-wide settings.
  Booking, checks and price and holdings ties follow discovery order; public transaction and posting order is unchanged.
  Identical inputs with the same normalised path count once, using the first supplied path and position.
  Conflicting contents produce `include-conflict` and refuse the Beancount ledger. Flat sets are unchanged.
  The single-file formatter leaves Beancount files with includes unchanged.
- `HoldingsQuery::from_json` reads the query of `holdings()` from JSON, and gives the `invalid-argument` finding
  (`argument: query`) the wasm binding gave for text that is not a query.
- Beancount: `plugin "beancount.plugins.sellgains"` is built. A transaction with a posting that has a cost and a price is
  checked: minus units times the absolute price over those postings, against the weights of the postings with no cost under the
  Assets, Liabilities, Equity or Expenses root (as named at the end of the file). A currency that differs by more
  than one unit of the last place of the coarsest amount written in it (an amount booking worked out does not count)
  makes one `proceeds-mismatch` finding on the header of the transaction, with `details.expected`, `details.proceeds`
  and `details.difference` as lists of `{commodity, quantity}`. A transaction with a cost and no price is not checked.
  Each `plugin` line of the root file runs it once more, nothing is dropped, and a configuration string, the
  tolerance options, two roots with one name and more than 256 lines (`sellgains-limit`) stay refused. See
  `spec/beancount/sellgains.md`.
- Beancount: `plugin "beancount.plugins.unique_prices"` is built. The `price` entries a line sees (the directives of every
  file and the entries of the `implicit_prices` lines written before it) are grouped by day, commodity and quote
  currency; a group whose rates are not all equal in value (`100.0` and `100.00` are equal) makes one `disagreeing-prices`
  finding, on the last entry of the group that has the first entry's rate, with `details.commodity`, `details.currency`,
  `details.date` and `details.entries`, in the order of the groups' first entries, after the booking and `document`
  findings and before the pad step. Each `plugin` line of the root file runs it once more, nothing is dropped from
  `prices()`, `value()` or `holdings()`, a configuration string stays refused by name, and more than 256 lines, or
  findings that hold more than 1,000,000 price entries across all lines, is refused as `unique-prices-limit`. See `spec/beancount/unique-prices.md`.
- Beancount: `plugin "beancount.plugins.check_commodity"` is built. A currency used in the units, price or cost of a
  posting, a `balance`, the currencies an `open` allows or either side of a `price`, and declared by no `commodity`
  directive in any file, is reported once as `missing-commodity` (`details.commodity`, `details.account`: the
  smallest account name that uses it, by code point, null when only `price` directives do), on `<check_commodity>`, line 0,
  as in the reference, after the booking and `document` findings and before the pad step. Each `plugin` line of the
  root file runs it once more, nothing is dropped, a configuration string stays refused by name, and more than 256
  lines or 1,000,000 errors is refused as `check-commodity-limit`. See `spec/beancount/check-commodity.md`.
- Beancount: `plugin "beancount.plugins.noduplicates"` is built. Every entry equal to one before it in the walk of
  the checks (any kind but `price`; metadata, comments and the order of postings, tags and links left out; numbers
  compared as written, places included; costs and prices as booked) is reported as `duplicate-entry` on the later
  copy, with `details.type`, `details.previous` and `details.previous_file`, after the booking and `document`
  findings and before the pad step. Each `plugin` line runs it once more, only the root file's lines count in a set,
  and nothing is dropped. A configuration string stays refused by name, and more than 256 lines or 1,000,000 errors is
  refused as `noduplicates-limit`. See `spec/beancount/noduplicates.md`.
- Harness: `fuzz.ts` and `compare.ts` cover the four plugins, in the root or an included file, and include trees of
  both formats, alone and in one set.

### Changed

- Beancount: a posting whose cost and price write two different currencies (`{2 EUR} @ 9 USD`) is now an error, as in
  `bean-check`: a `booking-error` with reason `cost-and-price-currencies-differ` on the posting. **Journals accepted
  before now get an error.** The transaction stays listed unless another booking error leaves it out. The error is
  reported with the parse errors, before every booking error. See `spec/beancount/check-errors.md`.
- Beancount: the findings of the plugins come out in the order of the `plugin` lines of the root file, so with
  `noduplicates` and `sellgains` they interleave as the lines are written.
- Beancount: a negative price next to a cost (`@ -12 EUR`, `@@ -60 EUR`) is a `booking-error` with reason
  `negative-price` on the posting, and the transaction is kept, as the reference keeps it (without a cost it is still left out).
  With or without a cost it is reported with the parse errors, in file order and before every booking error, also in a
  file that does not read. It is listed without its sign (`9`), as `bean-query` lists it, and so is the price
  `implicit_prices` makes from it. **Journals with such a price next to a cost, accepted before, now get an error.**
- Beancount: a tag or link written twice on a transaction header (`#a #a`) is read once, as the reference does, instead
  of a `parse-error`.
- The supported plugins are one table (`plugins.rs`), which the prescan, the refusal text and `format()` read.
- Harness: `spec/beancount/run-ref.sh` drops more traceback frames, and `show-implicit.sh` and `show-opens.sh`
  run the reference through it.

### Fixed

- Beancount: a `\r` alone at the very end of a file is ignored. It was a `parse-error`, and the ledger came back
  empty.
- Beancount: a comment at the margin that starts with `!`, `&`, `?`, `%` or `:` is skipped on the first line of a
  file and on a last line without a newline, as `bean-check` skips it. It was a `parse-error`, and the ledger came
  back empty. A `:` comment with an odd `"` on the first line was worse: the ledger came back empty with no finding
  at all, so later errors went unreported. A margin comment on a last line that ends in `\r` alone is skipped too,
  and a `\r` inside a `;`, `*` or `#` comment no longer ends it. See `spec/beancount/format.md`.
- hledger: `load` rejects `.rules` files as unsupported CSV input instead of parsing them as journals.
  An explicit `include journal:...` can still read one as a journal.
- hledger: a conversion account declared (`account ...  ; type: V`) below a transaction covers it, as in hledger.
  The transaction was called unbalanced.
- hledger: a number written without a commodity is read by the decimal mark of `D`'s sample, not by the
  `commodity` directive of `D`'s commodity. After `D 1,000.00 EUR` and `commodity 1.000,00 EUR`, `1,000` is
  1000 EUR, as in hledger; it was read as 1. This also affects files without includes. See
  `spec/hledger/directives-numbers.md`.
- `@ledgermill/wasm`: the wasm no longer holds file paths of the machine that built it, such as its user name and
  folder layout. The package is built with Rust 1.101.0; `rust-version` stays 1.88.
- Beancount booking with several commodities or currencies in an account:
  - a FIFO, LIFO or HIFO sale over several lots no longer turns the account's other commodities into the one sold;
  - a short sale of a commodity not held is no longer refused after such a sale in the same transaction;
  - a transaction with several currencies gets the same answer on every load; before, it could be refused in
    some loads and accepted in others.

  See `spec/beancount/lots-and-booking.md`.
- Beancount booking of short positions, and of selling out, is closer to `bean-check`:
  - buying back a short position held in several lots under FIFO, LIFO or HIFO works. It was refused;
  - selling more after selling everything in the same transaction adds a short lot, also with `{}`. Buying after
    buying everything back adds a lot. Both were refused;
  - the postings of one currency are booked in the order written. A sale at `{}` before a sale naming a lot could
    take another lot than its method does. The transaction was called unbalanced, not short of a matching lot;
  - one currency of a transaction does not reduce what another has just added. It could, and refused a valid sale;
  - an account with long and short lots books each posting against the opposite sign. A valid transaction could be
    called unbalanced, and `0 AAA {}` beside a short lot was refused;
  - a lot bought and sold out in one transaction is gone. A later sale could be called ambiguous because of it.

  See `spec/beancount/lots-and-booking.md`.
- Beancount booking takes the same lots as `bean-check` when several could be taken:
  - lots a method ranks equal (one date under FIFO and LIFO, one cost under HIFO, one size under
    STRICT_WITH_SIZE) are taken in the order they were added, not cheapest first. This changes the cost and
    gain of some sales;
  - a STRICT sale of everything lists its rows in the order the lots were added, not oldest then cheapest first;
  - `{}`, `{DATE}` and `{"label"}` match only lots whose cost is in the currency the posting balances in, so a
    commodity bought in two currencies is no longer refused as ambiguous, and a purchase in one currency beside a
    sale of lots bought in the other is accepted.

  See `spec/beancount/lots-and-booking.md`.
- Beancount booking no longer sells more than a sale asks for. Every matching lot was taken when the units
  held were only close to the units sold (`-2.0` of 2.03, without a finding under FIFO, and under STRICT where
  `bean-check` says the sale is ambiguous), and whatever was asked in a transaction that didn't balance.
- A Beancount transaction that doesn't balance keeps the figures worked out in its currencies that do. It could
  be left out with an error about something else. So could one with a residual of about 1e28, which is now
  `unbalanced-transaction`.
- Beancount costs and prices left out are worked out while booking, one currency group at a time:
  - a cost or price to work out beside a sale at `{}`, another open cost or a price is booked. Valid journals got
    errors, some with no transaction at all;
  - a worked-out figure which needs many digits is booked. It was refused as `inferred-cost`, which is gone.
    Figures past 96 bits and `0 BBB @@ 10 EUR` were refused as `number-too-precise`, which could hide the
    journal's own booking errors;
  - the first error of a transaction is the one `bean-check` reports first, on the same line. One exception: no units
    at a cost (`0 BBB {2 EUR}`) are not reported beside a booking error in another currency;
  - selling a commodity held in two cost currencies at `{}`, with nothing to say which, is
    `cannot-infer-currency`. It was `ambiguous-lot-match`. The reason `cannot-infer-anything` is gone;
  - `BBB @@ 10 EUR` with units left out is `cannot-infer-units`;
  - postings are listed with their currency groups in `bean-query`'s order.
- Beancount rows have `bean-query`'s digits. A lot taken whole shows those it was held in (`-2.00`, not the `-2`
  of the sale). Equal lots written differently (`2.00`, `2`) each keep their own. A lot added to at a cost
  written with other digits (`{7.00 EUR}`, then `{7.0000 EUR}`) shows those of the last posting applied to it;
  it showed the first.
- Beancount units left out are rounded to the fewest places written for their commodity, as `bean-check`
  rounds them. When nothing is left there is no posting; there was one of zero.
- A Beancount price which names no currency takes the one the account's lots cost. It was
  `cannot-infer-currency` where the account also held cash.
- Beancount adds up what is left over in the order of the postings, the elided one at its own place. An
  invalid transaction whose difference shows at the 28th digit was accepted.
- Beancount books a posting with a cost or price and no commodity (`7 {}`, `{10 EUR}`, `@ 5 EUR`) in the one its
  account holds. It was `cannot-infer-currency`.
- Where nothing gives that commodity, Beancount reports the error `bean-check` does, on its posting. A second
  elided posting is reported before it, and it is reported before any booking error. `{}` alone is
  `cannot-infer-currency`, not `too-many-missing-numbers`.
- A Beancount transaction that adds lots while it buys or sells thousands of them books more slowly: one that
  buys 8,000 different lots takes about 155 ms, where it took 30. Below a few hundred lots there is no
  difference to notice.
- Beancount NONE booking adds units to an equal lot and drops one that comes to zero. A lot sold in full counted
  as held, and a valid transaction after it was refused.
- Beancount takes the tolerance of a currency from the postings as booked, those which don't write it
  included. A valid transaction could be called `unbalanced-transaction`, and an invalid one accepted.
- Beancount `check()` agrees with `bean-check` in more files that already fail:
  - a lone `!`, `&`, `?`, `%` or `:` at the margin is a `parse-error` on its line, counted like a stray indented
    line; a margin character followed by `\r` is a comment;
  - a directive cut short (`note Assets:Bank` with no string, a bare `option` or `plugin`, …) is reported on the
    next line when a newline follows, on its own line at the end of a file with none. A bare `option` or `plugin`
    is a `parse-error`, no longer `unsupported-syntax`;
  - a syntax error quiets a stray indented line soon after it, as it quiets another stray line;
  - a glued one-letter currency and an expression on a stray line are reported once.

  An invalid token on a later line of a stray run is still not reported; the first error of the file is the same.
  See `spec/beancount/format.md` and `spec/beancount/check-errors.md`.
- Beancount reads the tags and links on an indented line of their own as `bean-check` does, whatever the number of tokens
  on the line. Before the first posting of a transaction they join its tags and links, with the header's and those
  of a `pushtag`, so `noduplicates` no longer misses a copy that differs only there. After the first posting they
  are a `parse-error` on the transaction's header, one per line (none if a syntax error elsewhere in the entry keeps
  them quiet), and the transaction is kept without them; under
  any other directive they are a `parse-error` on the line. A token such as `#a#b` or `^l#a` counts as the tags and
  links it holds, a `/` in a name is no division, and a name with a non-ASCII character is an error on the line, all as
  in the reference. See `spec/beancount/indented-tags.md`.

### Release gate

From the release-gate workflow on commit `d6afc92` (run 52531613918, 2026-12-29), CI on the same
commit (run 52531610618, every job passes), and the owner's own runs on the same build. The commit after it only fills
in this entry.

- Random hledger journals (5,000): 0 mismatches (2,249 that hledger accepts; the rest rejected by
  both, 32 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches (1,546 that bean-check accepts)
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000): 0 mismatches
- Random Beancount booking journals (5,000): 0 unexplained mismatches (2,555 that bean-check accepts; 12 have a known
  difference and are counted apart: no units at a cost, beside the error of another currency group)
- Random sets of several ledgers (5,000): 0 mismatches (526 sets the reference accepts; 68 skipped, all
  `conversion-postings`)
- Random hledger include trees (5,000): 0 mismatches (2,926 that hledger accepts; 210 with a file that includes
  itself, where the deliberate difference is checked)
- Random Beancount include trees (5,000): 0 mismatches
- Random sets with both an hledger and a Beancount include tree (1,000): 0 mismatches (830 compared in full, the rest
  up to the first error)
- Corpus comparison: 15,751 pass, 0 fail, 52 skip; Beancount include trees: 41 pass, 0 fail
- Desktop bench against 0.3.0 from npm (CI runner, 10,000 transactions): every operation within
  0.78–1.15× of 0.3.0 (the 1.15 is start, 13.0 to 15.0 ms; the 0.78 a call around 0.1 ms);
  load+transactions 46.4 ms (hledger, 1.10×), 109.6 ms (Beancount, 1.05×)
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 634.0 MB hledger, 609.6 MB Beancount)
- Similarity check score: max 0.138 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  10 warn; copydetect max 0.270 (information only). The max is `model.rs`, lines 270–305, as in 0.3.0
- Wasm size: 558,276 bytes with brotli (budget 1,500,000)
- Real journals: pass (21 pass, 0 fail; two of the owner's hledger journals, each alone and as one set)
- Device targets: not met (Beancount load+transactions on the owner's phone, Chrome 159, target 500 ms: worst of 9
  runs is 626.2 ms, mean 549 ms; 0.3.0 from npm on the same phone in between: worst of 6 is 595.8 ms, mean 515 ms, so
  0.4.0 is a little slower). Every other target met: hledger load+transactions worst 303.3 ms
- Targets built: wasm32, `aarch64-apple-ios` and `aarch64-linux-android`

## 0.3.0 – 2026-12-02

### Added

- wasm: the package ships TypeScript types for the values the calls return, at `@ledgermill/wasm/types`.
- Beancount: `option "name_assets"`, `name_liabilities`, `name_equity`, `name_income` and `name_expenses` rename the
  account roots, and are read instead of refused. An account is checked against the names in force on its line,
  each file against its own; a value that is not a root name is a `parse-error` on its line, and
  `invalid-account-name` says which roots are in force. A name given to two roots at once, a root name that starts
  with a capital outside ASCII, and a backslash in the value are still refused (`unsupported-syntax`, `option`).
  See `spec/beancount/root-names.md`.
- `Ledger::roots()` and the `AccountRoots` type (wasm: `roots()` returns the JSON `{ assets, liabilities, equity,
  income, expenses }`, or `null` for hledger) give the names of a Beancount ledger's five account roots, those of
  the root file, so a caller can tell which root is which. Adding them to the public API is a minor version bump at
  0.x; the version is set at release time.

### Changed

- hledger: a regex alias whose compiled pattern needs more than 64 KiB, a 257th regex alias in force, or an
  account name that aliases make longer than 64 KiB is refused as `unsupported-syntax` (`alias-too-large`).
  Chained aliases could grow one account name to gigabytes. See `spec/README.md`.
- hledger: aliases that look at more text in one load than a budget (256 KiB plus 16 bytes per input byte of the
  files; a regex counts by the size of its pattern) are refused the same way. A name already worked out in a file is
  remembered, so a journal pays for its distinct account names, not its postings. A 3.7 KB journal of 255 regex
  aliases took 0.6 s of CPU per posting, and 20,000 plain aliases took 27 ms per posting; both are now refused in a
  few milliseconds. A 1 MB journal with 150 aliases and 500 accounts loads in 0.09 s. See `spec/README.md`.
- hledger: an `apply account` nesting that makes a prefix longer than 64 KiB, or account names that add up to more
  than the same budget as the aliases (256 KiB plus 16 bytes per input byte of the files), is refused as
  `unsupported-syntax` (`account-too-large`), with or without aliases. A journal of 100,000 nested
  `apply account a` lines and 50,000 postings (2 MB) took 13 s and 2.8 GB; it is now refused in 0.06 s and
  160 MB. See `spec/README.md`.
- hledger: a number written with more than 4097 digits is refused as `number-too-large`, and `value()` and
  `holdings()` return `number-too-large` when a chain of prices gives a rate of more than 65,536 bits. See
  `spec/hledger/syntax.md` and `spec/README.md`.
- Beancount: more than 256 `implicit_prices` plugin lines, or more than 1,000,000 price entries from them, is
  refused as `unsupported-syntax` (`implicit-prices-limit`). Thousands of such lines used to exhaust memory or
  the stack. The refusal comes with the findings found before it, as for a refused file. See `spec/README.md`.
- `format()` returns the file unchanged when the aligned file would be larger than four times the original or
  16 MiB, whichever is larger. See `spec/hledger/format.md` and `spec/beancount/format.md`.
- wasm: `ledgermill-wasm` asks for `wasm-bindgen` `0.2.130` instead of exactly `=0.2.130`, so a Rust crate
  that depends on it can take a later patch release.

### Fixed

- Beancount `format()`: the size check counted the padding of an account of multi-byte letters in characters, so
  a file could be formatted to a little more than four times its size or 16 MiB.
- Beancount: an entry with thousands of duplicate metadata keys, or with thousands of postings whose amounts
  divide by zero, took time that grew with the square of their number: 24 s for 40,000 duplicate keys
  (1 MB). It takes 0.1 s now.
- hledger: a regex alias whose replacement names a group the pattern lacks (`alias /(a)/ = \2`) is a
  `parse-error` when it matches an account, as hledger rejects it. The account was left unaliased. See
  `spec/hledger/aliases-and-parents.md`.
- hledger: under `apply account`, aliases apply once to the prefixed name. They were applied twice, so
  `alias a = a:b` turned `x` into `a:b:b:x`. See `spec/hledger/aliases-and-parents.md`.
- hledger: a `format` line in a `commodity` directive needs a blank after `format`. `format1.00 USD` was
  accepted; it is a `parse-error`, as in hledger. See `spec/hledger/directives-numbers.md`.
- hledger: when a posting comment holds both a `[DATE]` and a `date:` tag, the one written first gives the
  posting date. A `date:` tag after a comma could win over an earlier `[DATE]`, so `check()` could see a
  posting on the wrong day. See `spec/hledger/assertion-order.md`.
- hledger `format()`: a posting with no commodity under a `D` directive is aligned when a `commodity`
  directive and `D` declare opposite decimal marks. It was left as written.
- hledger: `holdings()` gives `"0"` for units that cancel to zero while a cost remains, not `"0.00"`. See
  `spec/hledger/holdings.md`.
- wasm: `holdings()` with a query that is not valid JSON, or that lacks a field, throws an `invalid-argument`
  finding (`details.argument: query`) like any other refusal. It threw the JSON decoder's text. See
  `spec/README.md`.
- Beancount: an unbalanced transaction with a cost is listed and reported as `unbalanced-transaction`
  whatever the size of its residual, as bean-check reports it. A residual of 9999 with four places, or of
  about 1e24, was a `booking-error` that left the transaction out. A residual of about 1e28 made of
  whole-number weights next to an amount with decimals is still a `booking-error`. See
  `spec/beancount/balancing.md`.
- Beancount: a cost, a price or a sum of weights beyond the range of the booking code's decimals made the
  core panic (`Multiplication overflowed`), a crash in a browser or an app. The transaction is now refused
  as `number-too-precise`. See `spec/beancount/refused.md`.
- Beancount: a number expression with a long chain of `+` or `*` (30,000 terms) overflowed the stack, a
  crash. It is evaluated without recursion now. See `spec/beancount/number-expressions.md`.
- Beancount: a line with a long run of blanks, such as a long expression or many trailing spaces, took time
  that grew with the square of its length: 6 s for a 40,000-term expression, 9 s for 200,000 trailing
  spaces. It now takes milliseconds.
- Beancount: an expression stops at a quoted string and before a currency that starts with `/`, so
  `(1 + 2) "text" + 3 EUR` is a `parse-error`.
- Beancount: a `"` in a comment at the margin no longer opens a string. It could hide a glued one-letter
  currency error or skip the `division-by-zero` check on the lines after it.
- Beancount: the text of a narration that runs over several lines no longer triggers a refusal, turns on a
  plugin or replaces an option, and is kept as written.
- Beancount: currencies such as `X1.Y`, `X-1.Y` and `/1.A` after a number with a trailing point (`10. X1.Y`)
  are kept as written.
- Beancount: with `implicit_prices`, a zero price from a total price (`0.1 BTC @@ 0 EUR`) and a zero unit
  price (`1 BTC @ 0 EUR`) of the same day are one price entry, as bean-query lists them. They were two. See
  `spec/beancount/implicit-prices.md`.

### Release gate

From the release-gate workflow on commit `a0282b5` (run 46879039595, 2026-12-02), CI on the same
commit (run 46879027605, every job passes, `ios` included), and the owner's own runs, on `8557ab6`:
`a0282b5` only pins the booking fork as published (0.10.6), the code it pinned before.

- Random hledger journals (5,000): 0 mismatches (2,192 that hledger accepts; the rest rejected by
  both, 38 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches (3,763 that bean-check accepts)
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000): 0 mismatches
- Random sets of several ledgers (5,000): 0 mismatches (1,695 sets the reference accepts; 74
  skipped, all `conversion-postings`)
- Corpus comparison: 13,930 pass, 0 fail, 52 skip
- Desktop bench against 0.2.1 from npm (CI runner, 10,000 transactions): every operation within
  0.84–1.12× of 0.2.1 (the 1.12 is Beancount holdings, 8.52 to 9.53 ms; the 0.84 a call under 0.1 ms);
  load+transactions 43.3 ms (hledger), 107.8 ms (Beancount); start 14.6 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 637.0 MB hledger, 611.5 MB Beancount)
- Similarity check score: max 0.138 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  7 warn; copydetect max 0.257 (information only). The max is `model.rs`, lines 270–305: the end of
  `Severity` and the new `AccountRoots` struct of five named strings with its `Default`
- Real journals: pass (21 pass, 0 fail; two of the owner's hledger journals, each alone and as one set)
- Device targets: not met (Beancount load+transactions on the owner's phone, a Pixel 7 Pro with
  Chrome 158, on the build of `8557ab6`: worst of 3 is 577.8 ms (runs 577.8, 477.6, 557.7); 0.2.1 from
  npm on the same phone right after: 608.6, 608.1, 586.5 ms). Every other target met: hledger
  load+transactions worst 308.6 ms, start 28.2 ms, value 68.7 ms (hledger, worst), holdings 41.7 ms
  (worst), memory 42.9 MB hledger and 43.5 MB Beancount

## 0.2.1 – 2026-11-17

### Fixed

- Beancount: an indented line after a blank line, a line of blanks, a comment at the margin, an `option` or the
  like, or at the start of the file is a `parse-error`, as `bean-check` reports it (`unexpected INDENT`).
  ledgermill's parser folds the blank away and reads the line as metadata or a posting of the entry above, so
  `check()` accepted it. A run of such lines is one error, on its first line, and the next run is an
  error of its own after two blank or comment lines or a directive. This also closes the gap of an indented
  `plugin`, `option`, `include` or `pushtag` line. See `spec/beancount/format.md`.

### Release gate

From the release-gate workflow on commit `1d92961` (run 44120795267, 2026-11-17), CI on the same
commit (run 44120793208), and the owner's own runs. In that CI run `rust`, `wasm`, `android` and
`hygiene` pass; `ios` got no GitHub macOS runner in two attempts and never started, so its build
(`cargo build --release --target aarch64-apple-ios -p ledgermill`) was run on the owner's Mac on
`1d92961` instead, and passed.

- Random hledger journals (5,000): 0 mismatches (2,263 that hledger accepts; the rest rejected by
  both, 44 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches (3,754 that bean-check accepts)
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000): 0 mismatches
- Random sets of several ledgers (5,000): 0 mismatches (1,720 sets the reference accepts; 62
  skipped, all `conversion-postings`)
- Corpus comparison: 13,725 pass, 0 fail, 52 skip
- Desktop bench against 0.2.0 from npm (CI runner, 10,000 transactions): every operation within
  0.86–1.07× of 0.2.0 (both ends are calls under 0.1 ms; above that, 0.92–1.02×, the 1.02 is hledger
  load+transactions, 61.7 to 62.8 ms); load+transactions 62.8 ms (hledger), 125.5 ms (Beancount);
  start 16.5 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 637.2 MB hledger, 611.5 MB Beancount)
- Similarity check score: max 0.088 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.251 (information only)
- Real journals: pass (21 pass, 0 fail; two of the owner's hledger journals, each alone and as one set)
- Device targets: not met (Beancount load+transactions on the owner's phone, Android 10 and Chrome
  157, on the build of `1d92961`: worst of 3 is 568.0 ms (runs 448.4, 562.0, 568.0), and 585.9 ms on a
  second run (436.1, 476.0, 585.9); 0.2.0 from npm on the same phone, between the two: 460.0, 472.8,
  450.8 ms). The desktop bench on the owner's Mac puts this call at 1.03× of 0.2.0 (79.8 to 81.9 ms, 10 runs), so most
  of the gap is the phone's spread; 0.2.0 itself measured 542.2 ms there at its release. Every other
  target met: hledger load+transactions worst 265.4 ms, start 33.6 ms, value 55.3 ms (Beancount,
  worst), holdings 40.4 ms (worst), memory 42.9 MB hledger and 43.5 MB Beancount

## 0.2.0 – 2026-11-15

### Added

- Beancount: arithmetic in a number (`(1 + 2) * 3`, `10 / 4`, `-(2 - 5)`) in a posting's units, a price, a
  cost, a `balance` and its tolerance, a `price` directive and metadata. The values, places and exponents
  are the reference's (28 digits, half to even); an inexact quotient has a tolerance of its own. A division
  by zero is a `division-by-zero` finding that leaves out its entry. A malformed expression (`(1 + )`) is a
  `parse-error` and, like any parse error, leaves the file with no transactions. A sign in front of a sign and a `~`
  tolerance that is a sum, both without parentheses, are still refused (`number-expression`). `format()`
  aligns expressions as `bean-format` does. See `spec/beancount/number-expressions.md`.
- Beancount: `plugin "beancount.plugins.auto_accounts"` is built: every account used and never opened gets an `open`
  on the day of its first use, so a journal with no `open` lines is valid. Every other plugin is still refused
  (`unsupported-syntax`), and the finding now names it in `details.name`. An indented `plugin` line is
  accepted, though the reference rejects it (a gap of every indented directive). See
  `spec/beancount/auto-accounts.md`.
- Beancount: `plugin "beancount.plugins.implicit_prices"` is built: a price annotation (`@`, `@@`) and the
  cost of a posting that opens a lot add `price` entries, on the transaction's date and line, so `prices()`,
  `value()` and `holdings()` follow them. A price annotation wins over a cost, a cost that reduces a lot
  makes no price (with `NONE` booking every costed posting opens a lot, so each makes one), equal entries of
  one run are dropped, and every `plugin` line of the root file runs it once more. A configuration string is still refused.
  See `spec/beancount/implicit-prices.md`.
- `fuzz.ts --beancount` writes arithmetic in numbers now and then.
- `fuzz.ts --beancount` and `--multi` switch `implicit_prices` and `auto_accounts` on now and then (with `auto_accounts`, some or all `open` lines
  dropped) and the summary counts the journals that had each.
- Beancount: a posting flag `*` straight before the account (`*Assets:Bank`) is read.

### Changed

- The Beancount files of one `load` are one ledger, read in the order given, as the reference reads a file
  that `include`s the others: accounts, `open` and `close`, pads, balance assertions, lots and prices apply
  across the files. An account opened twice is a `duplicate-open` finding on the `open` that comes second when the
  entries of all the files are walked by date and then line; a
  balance assertion in one file adds up the postings of all. The first file is the root: its `booking_method`
  and `plugin` lines serve all the files, and those of the others do nothing. A refused construct in
  any Beancount file makes the whole Beancount ledger refused. The hledger files are still one ledger of their own and
  the two merge as before; `format()` still takes one file. Before, each Beancount file was a ledger of its
  own. See `spec/beancount/several-files.md`. The harness reads the reference through a root that includes the
  files.
- `format()` reads the original file once. A Beancount file used to be loaded three times and parsed
  once more, an hledger file parsed and then loaded again; a format is now two loads, the original
  and the result. On 10,000 transactions, against 0.1.3 from npm on one desktop (median of 7 runs,
  alternated): Beancount 287 ms to 179 ms, hledger 154 ms to 104 ms. The formatted text is the same.
- hledger: a load copies less. The drafts of a transaction are built once, and a posting's amounts
  are moved, not copied, into what `at_cost()`, `value()` and `holdings()` keep; the lists of a
  load get their size up front. A native load of 10,000 transactions takes about 9% less time
  (45.6 ms to 41.6 ms); in the wasm the gain is within what the bench can tell apart (46.9 ms to
  45.6 ms for `load` and `transactions()`).
- hledger: a number whose mantissa fits in 64 bits is held as a machine integer, a larger one as a big integer
  as before (the timings below were measured with a 128-bit integer; see the next entry), so the arithmetic on an ordinary amount needs no big integer and allocates nothing for
  it. Against the commit before, on 10,000 transactions: a native load takes 11% less time (39.2 ms to 34.7 ms, median of 7
  alternated rounds); in the wasm `load` and `transactions()` take 7% less (45.2 ms to 42.3 ms,
  median of 11 runs) and `holdings()` 12% less (5.41 ms to 4.75 ms); the wasm is 17 KB larger before
  compression. Every answer is the same: eight probes with numbers on both sides of the limit
  (in `spec/hledger/probes/`: `decimal-across-64-bit`, the four `decimal-*-across-128-bit`, `decimal-inferred-prices-255`,
  `decimal-many-places` and `decimal-small-around-zero`) are compared with hledger.
- hledger: a number is 24 bytes in the wasm, not 48. A 128-bit integer is 16-aligned on wasm32 and doubled
  the size of every number a ledger keeps, so the wasm memory of a 10,000-transaction load grew by 15 MB
  (`memory.buffer.byteLength` 40.2 MB to 55.2 MB). The machine integer is 64 bits now and the big one is
  boxed: 42.9 MB on the same ledger, under the 50 MB target. Every answer is the same.
- Beancount: a load of several files builds the flat posting list after freeing what reading and
  booking held, as it did before the files became one ledger. Built at the peak, the rows raised the wasm
  memory of a 10,000-transaction load by 3.2 MB (43.5 MB to 46.7 MB); it is back to 43.5 MB.
- hledger: a posting's amount is read once. It was read a second time only to find where it ends,
  for `format()`; the first read says so unless a `D` directive could give the amount a commodity.
  Balancing a transaction borrows the commodity names it used to copy. Against the commit before,
  on 10,000 transactions: a native load takes 18% less time (36.7 ms to 30.1 ms, median of 9
  alternated rounds); in the wasm `load` and `transactions()` take 13% less (42.0 ms to 36.7 ms,
  median of 11 runs) and `format()` 12% less (103.5 ms to 91.4 ms). Every answer is the same.

### Fixed

- Beancount: `holdings()` of several files adds the postings in the reference's order, by date and then
  line with the file not in the key. It added them by date and then file, so a sum held to 28 significant digits
  that rounds at each step could end one digit off when files shared a day. See
  `spec/beancount/several-files.md`.

### Release gate

From the release-gate workflow on commit `50041d8` (run 43723414894, 2026-11-15), the head of the
merged memory PR when it ran, CI on that PR's last commit `898b6df` (run 43725983534), and the
owner's own runs. The only code change between the two commits adds a `drop`, with tests and docs.

- Random hledger journals (5,000): 0 mismatches (2,212 that hledger accepts; the rest rejected by
  both, 45 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches (3,709 that bean-check accepts)
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000): 0 mismatches
- Random sets of several ledgers (5,000): 0 mismatches (1,755 sets the reference accepts; 68
  skipped, all `conversion-postings`)
- Corpus comparison: 13,723 pass, 0 fail, 52 skip
- Desktop bench against 0.1.3 from npm (CI runner, 10,000 transactions): every operation within
  0.48–1.09× of 0.1.3 (the 0.48 is hledger `format`, 185.5 to 89.5 ms; the 1.09 is Beancount
  `holdings`, 7.69 to 8.38 ms); load+transactions 41.2 ms (hledger), 102.6 ms (Beancount); start
  14.7 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 637.2 MB hledger, 611.5 MB Beancount)
- Similarity check score: max 0.088 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.251 (information only)
- Real journals: pass (21 pass, 0 fail; two of the owner's hledger journals, each alone and as one set)
- Device targets: not met (Beancount load+transactions on the owner's phone, Android 10 and Chrome
  157, on the build of `50041d8`: worst of 3 is 542.2 ms (runs 436.5, 421.7, 542.2); 0.1.3 from npm
  on the same phone, alternated: 446.6, 440.8, 536.7 ms, also above 500 ms). Every other target met:
  hledger load+transactions worst 263.9 ms, start 34.3 ms, value 51.5 ms (Beancount, worst),
  holdings 39.1 ms (worst), memory 42.9 MB hledger and 43.5 MB Beancount (0.1.3 on the same phone:
  48.3 MB and 43.5 MB)

## 0.1.3 – 2026-11-03

### Added

- `load` reads several Beancount files, and hledger files together with Beancount files, in one call.
  Each Beancount file is its own ledger (`include` is still refused) and all the hledger
  files together are one. `transactions()`, `postings()` and `prices()` are merged by date, then by
  the position of the item's file in the list; `check()` lists each ledger's findings by the position
  of their file; `at_cost()` and `value()` are answered per ledger and line up with `transactions()`;
  `holdings()` adds the rows of the same account and commodity. The `several-beancount-files` and
  `mixed-formats` refusals are gone. A set of one ledger answers as before. See
  `spec/beancount/several-files.md`.
- Harness: sets of several ledgers are compared with the reference. The reference runs per
  ledger (`bean-check` and `bean-query` on each Beancount file, `hledger` on all the hledger files
  together) and the harness merges the results by the rule of the note with an implementation of its
  own; the wasm loaded with the whole set must give the same transactions, `postings()`, `prices()`,
  `at_cost()`, `value()` and `holdings()` (rows of one account and commodity added by value) and the
  same first error. `compare.ts` has 40 such sets (the `several-files` probes in every order, the
  rejected and the refused ones, Plainledger's own journals); `fuzz.ts --multi` writes random sets
  (60 per push, 5,000 in the release gate); the summary has a `multi-ledger` line. See
  `harness/README.md`, "Several ledgers".

### Fixed

- A Beancount currency of one capital letter glued to the next character (`{2 X}`, `1 X,`, `X;`, `X` at
  the end of a CRLF line or of the file) was accepted; bean-check says `Invalid token: 'X}'`.
  It is now a `parse-error` on the line of the letter, the line bean-check gives. A letter followed by a
  space, a tab or the end of the line, or by more currency characters (`X1`, `X.B`), is read as before.
  `fuzz.ts --beancount` now adds `X` to three journals in ten (seed 411, 1,000 journals: 0 fail; of 300,
  79 use `X`, 49 accepted by bean-check, 25 refused on the `X`).
- A Beancount date or time written with digits other than 0-9 (`٢٠٢٦-01-02`, `time: ١:٢٣`) made the
  parser panic, a crash in a browser or an app. It is now a `parse-error` on its line, the
  line bean-check gives, and `format()` returns the file unchanged. The fix is in our parser fork
  (`ledgermill-beancount-parser` 0.16.4). `fuzz.ts --beancount` now puts such a digit in one journal
  in five.
- hledger: in a transaction with a balance assignment, the postings are now taken in order of their
  own dates (`date:` tag or `[DATE]`). A posting dated before the transaction comes before its
  assignments and undated postings, wherever it is written, as hledger does. It used to be taken in
  the order written, so `check()` could report a different first failing assertion from hledger's
  (fuzz `--multi 500 908`, case 289; 0.1.2 did the same). The block itself stays at the
  transaction's date. See `spec/hledger/assignment-processing.md`.
- Beancount `format()`: an account is now read with the character classes `bean-format` uses. It
  starts with an uppercase letter, a later component with an uppercase letter or a decimal digit
  (`5`, `٣`, `３`), and components go on with letters, decimal digits and `-`. A posting on an
  account with another kind of number in it (`Assets:L²`, `Assets:LⅫ`) used to be aligned and could
  move the column of the whole file; it is now kept as written, as `bean-format` does (fuzz
  `--beancount 500 905` and `909`). See `spec/beancount/format.md`, "Which characters".
- The check for a glued one-letter currency (above) made a Beancount load about 15% slower than in
  0.1.2 on the bench ledger. It now reads each line once: on a Pixel 7 Pro, `load()` and
  `transactions()` on 10,000 transactions take a median of 505 ms, against 491 ms for 0.1.2 (12
  runs each, alternated).

### Release gate

From the release-gate workflow on commit `ea9e776` (run 41521006303, 2026-11-02), CI on the same
commit (run 41513527166), and the owner's own runs.

- Random hledger journals (5,000): 0 mismatches (2,308 that hledger accepts; the rest rejected by
  both, 43 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches (3,735 that bean-check accepts)
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000): 0 mismatches
- Random sets of several ledgers (5,000, new in this gate): 0 mismatches (2,259 sets the reference
  accepts; 63 skipped, all `conversion-postings`)
- Corpus comparison: 12,582 pass, 0 fail, 47 skip
- Desktop bench against 0.1.2 from npm (CI runner, 10,000 transactions): every operation within
  0.78–1.07× of 0.1.2 (the 0.78 is Beancount `prices`, at 0.12 ms; the 1.07 is Beancount `format`,
  452 to 483 ms); load+transactions 95.9 ms (hledger), 138.0 ms (Beancount); start 20.6 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 930 MB hledger, 549 MB Beancount)
- Similarity check score: max 0.089 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.275 (information only)
- Real journals: pass (21 pass, 0 fail)
- Device targets: not met (Beancount load+transactions on a Pixel 7 Pro: median 505 ms over 12 runs,
  worst of 3 above 500 ms in 3 of 4 rounds; 0.1.2 on the same phone, alternated: median 491 ms, also
  above 500 ms in 3 of 4 rounds). Every other target met: hledger load+transactions worst 312 ms,
  start 19 ms, value 61 ms, holdings 36 ms, memory 48.2 MB hledger and 43.4 MB Beancount

## 0.1.2 – 2026-10-27

### Fixed

- hledger: a price on an amount whose quantity and cost are both zero (`0 X @ 3 EUR`) no longer
  stops a price from being inferred; that amount takes the inferred price, as hledger does. Such a
  transaction was refused as unbalanced since 0.1.0 (`c 0 X @ 3 EUR`, `a 1 X`, `b -4 EUR`;
  hledger gives `0 X @ 4 EUR` and `1 X @ 4 EUR`). Found by a fuzz soak (seed 90006).

### Release gate

From the release-gate workflow on commit `f772a9e` (run 40537425419, 2026-10-27), CI on the same
commit (run 40537426399), and the owner's own runs.

- Random hledger journals (5,000): 0 mismatches (2,236 that hledger accepts; the rest rejected by
  both, 34 skipped, all `conversion-postings`)
- Random Beancount journals (5,000): 0 mismatches
- Random price networks (5,000): 0 mismatches
- Random Beancount journals with pairs priced both ways (5,000, new in this gate): 0 mismatches
- Corpus comparison: 11,822 pass, 0 fail, 30 skip
- Desktop bench against 0.1.1 from npm (CI runner, 10,000 transactions): every operation within
  0.73–1.11× of 0.1.1 (the 0.73 is `check`, at 0.02 ms; the 1.11 is hledger `holdings`, 9.6 to
  10.6 ms); load+transactions 92.5 ms (hledger), 132.6 ms (Beancount); start 19.8 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 930 MB hledger, 578 MB Beancount)
- Similarity check score: max 0.102 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.275 (information only)
- Real journals: pass (21 pass, 0 fail)
- Device targets: not run again (the fix changes no timing or memory path)

## 0.1.1 – 2026-10-27

### Fixed

- hledger: a commodity that `==*` or `=*` zeroed on an account, when one posting with a lot on a
  sub-account made it, keeps that lot; zeroing it again gives the lot back, as hledger does.
  0.1.0 dropped it (`a:b 4 X {10 EUR}`, `a 1 X`, `a ==* 3`, then `a == 2 EUR` gave `4 X`, not
  `4 X {10 EUR}`). Found by the release gate run on the `v0.1.0` tag (random journal, seed 303).
- hledger `--cost` (`atCost()`): in a transaction with two conversion pairs, one that fits the
  priced posting and one that does not, and a first plain posting that another repeats, the pair
  that fits is dropped and the other kept, as hledger does. 0.1.0 kept both (so 7 postings where
  hledger gives 5, and holdings followed). Found by CI's random journals (seed 21).

### Release gate

From the release-gate workflow on commit `4643b81` (run 40479812101, 2026-10-27), CI on the same
commit (run 40479812678), and the owner's own runs.

- Random hledger journals (5,000): 0 mismatches (2,232 that hledger accepts; the rest rejected by
  both, 42 skipped)
- Random Beancount journals (5,000): 0 mismatches
- Random price networks (5,000): 0 mismatches
- Corpus comparison: 11,811 pass, 0 fail, 30 skip
- Desktop bench against 0.1.0 from npm (CI runner, 10,000 transactions): every operation within
  0.74–1.06× of 0.1.0 (the 0.74 is `check`, at 0.02 ms); load+transactions 94.5 ms (hledger),
  134.1 ms (Beancount); start 19.3 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 930 MB hledger, 578 MB Beancount)
- Similarity check score: max 0.102 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.275 (information only)
- Real journals: pass
- Device targets: not run again (the fix changes no timing or memory path)

## 0.1.0 – 2026-10-26

The first release. Two ledger engines, one for hledger journals and one for Beancount ledgers,
in a Rust core that compiles to WebAssembly. They compute with exact decimals, never read a file
or a clock, and answer through typed values.

Packages: `ledgermill` and `ledgermill-wasm` on crates.io, `@ledgermill/wasm` on npm (the wasm
and its glue).

### Matches

- hledger **1.52.4**
- Beancount **3.2.3**, and beanquery **0.2.0** for the queries (`bean-query`)

These are the reference tools the comparison harness runs on journals we wrote. A different
version may behave differently; ledgermill makes no promise about it.

### The interface

`load(files)` reads `{ name, content }` files in order, and never fails: every problem becomes a
finding. The format comes from the file name (`.beancount` and `.bean` are Beancount, anything else
is hledger). The loaded ledger answers:

- `transactions()` – the booked transactions, with file and line (Beancount: padding included);
- `postings()` – one row per posting and commodity, with the fields of its transaction;
- `prices()` – the `P` directives (hledger) or `price` directives (Beancount);
- `check()` – the problems found, as findings;
- `atCost()` – the transactions with every cost applied (`hledger print --cost`; Beancount `cost(position)`);
- `value(date, commodity)` – every amount valued at the prices known on a date
  (`hledger print --value=DATE,COMMODITY`; Beancount `convert(position, V, date)`);
- `holdings(query)` – per account and commodity, the units, cost, value and cost value;
- `free()` – releases the ledger held in wasm memory.

`format(name, content)` realigns the postings of a file, changing only whitespace: hledger
journals like `hledger print` lays them out, Beancount ledgers like `bean-format`. A file that
ledgermill refuses, or whose formatted text would not read as the same ledger, comes back
unchanged.

In Rust the same interface is the `ledgermill` crate (`load`, `Ledger`, `format`); the wasm
binding returns each answer as a JSON string in the core's own shape.

### Both formats

- hledger: transactions, postings, virtual postings, costs and lots, balance assertions and
  assignments, `P` prices, aliases, `apply account`, `D`, `decimal-mark`, `Y`, and the errors
  hledger gives for them, with the same first error (file and line).
- Beancount: the transactions and every directive `bean-check` checks (accounts, `open` and
  `close`, `balance`, `pad`, currency constraints, duplicates, booking), booking of costs, `price`
  directives and the same first error as `bean-check`.

### Findings

`check()` returns findings: `{ code, severity, file, line, column?, details, message }`. The
`code` and the keys of `details` are stable; `message` is a short English sentence for people and
may change. Errors are `parse-error`, `unsupported-syntax`, `unbalanced-transaction`,
`assertion-failed`, `booking-error`, `account-not-open` and others; warnings are
`ignored-syntax`. [spec/README.md](spec/README.md) lists every code and its `details`.

### What is refused or ignored

A construct ledgermill cannot reproduce is never guessed: it is an `unsupported-syntax` error on
the line (and the transaction is not returned), or an `ignored-syntax` warning when hledger
itself does nothing with it.

- hledger: `include`, timeclock, timedot and CSV files, dates with no year when no `Y` is in force,
  and a few more are refused. Automated (`=`) and periodic (`~`) rules are read and then left
  out, with a warning each, because hledger applies them only with `--auto` and `--forecast`.
  [spec/hledger/syntax.md](spec/hledger/syntax.md) lists every construct and its class.
- Beancount: `include`, `plugin`, options outside a harmless list, AVERAGE booking, arithmetic in
  numbers, partial costs and a few more are refused, and several Beancount files, or Beancount
  and hledger files, cannot be loaded together yet. A Beancount file with a refused construct
  lists no transaction. `document` directives are read and skipped with a warning.
  [spec/README.md](spec/README.md) and [spec/beancount/syntax.md](spec/beancount/syntax.md)
  have the details.
- `format` and the valuation reads answer only for what ledgermill reads; see their spec notes.

### Release gate

From the release-gate workflow on commit `fe79e24` (run 40360104607, 2026-10-26) and the owner's
own runs.

- Random hledger journals (5,000): 0 mismatches (2,287 that hledger accepts, compared on
  transactions, postings, prices and holdings; the rest rejected by both, 45 skipped)
- Random Beancount journals (5,000): 0 mismatches (transactions, prices, cost, value and holdings)
- Random price networks (5,000): 0 mismatches
- Corpus comparison: 11,797 pass, 0 fail, 30 skip
- Every interface method compared: yes (`harness/interface.test.ts`)
- Desktop bench: first release, so this is the baseline (CI runner, 10,000 transactions):
  load+transactions 80.1 ms (hledger), 118.3 ms (Beancount); start 15.4 ms
- Stress test, 100,000 transactions: ok, no crash (peak wasm memory 930 MB hledger, 578 MB Beancount)
- Similarity check score: max 0.102 (JPlag against rustledger 0.24.0; fail at 0.15), 0 fail,
  8 warn; copydetect max 0.275 (information only)
- Real journals: pass
- Device targets: met
