# bean-check's verdict on every journal of the corpus

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-22.

Status: built.

## Rule

`bean-check` accepts a journal (exit 0) or rejects it (exit 1, with errors on stderr as `FILE:LINE: MESSAGE`).
`check()` has to give the same verdict, and its first error has to be on the file and line of the first one
`bean-check` prints. [check-order.md](check-order.md) says which error comes first, and
[check-errors.md](check-errors.md), [balance-directive.md](balance-directive.md), [pad.md](pad.md),
[balancing.md](balancing.md), [lots-and-booking.md](lots-and-booking.md) and
[inferred-cost-and-price.md](inferred-cost-and-price.md) say on which line each error is reported.

This note records the reference's side for each journal, accepted ones included. It does not say what ledgermill
answers: run `bun harness/compare.ts` for that ([harness README](../../harness/README.md)).

## Probe

The journals are `harness/journals/app/*.beancount` and every `*.beancount` under `spec/beancount/probes/`, in all
its folders. To regenerate the output below, run from the repository root:

```sh
spec/beancount/verdicts.sh --write
```

If `git diff` then shows no change to this file, the note was already current. Everything from the
`## Output` heading on is generated: change the script, not the table. Without `--write` the script prints the same
text to stdout, and it takes journal names to print only those.

Run it after adding, renaming or removing a probe: CI runs `spec/beancount/verdicts.sh --check`, which fails when a
journal has no row or a row has no journal. Run it after editing one too, as CI compares the names, not the verdicts.

How to read it:

- The last column is the first error line `bean-check` printed. Directories are cut from file names, and the entry
  that a duplicate's message dumps is shortened to `...`, so that the text is the same on every machine. Other paths
  and URLs come from the journal or the reference and stay.
- When one entry has several bad accounts or tags, the order in which a message names them follows Python's hash
  order. The file and line do not depend on it, but the text does, so the script fixes the hash seed. The shebang of
  `bean-check` runs Python with `-E`, which ignores the seed; the script therefore starts `bean-check` with the same
  interpreter through `run-ref.sh bean-python`.
- `crashes` means that a signal killed `bean-check`, so there is no error to show
  (`probes/refused/number-expression-division-by-zero.beancount`).
- The files of `probes/several-files/` are checked one by one here, while the harness reads them as sets
  ([several-files.md](several-files.md)). A file's verdict alone can differ from that of its set.

## Output

612 journals: 251 accepted, 360 rejected, 1 crashed.

| Journal | Verdict | First error line |
|---|---|---|
| `harness/journals/app/beancount-lot-matrix.beancount` | accepts | |
| `harness/journals/app/crypto-demo.beancount` | accepts | |
| `harness/journals/app/generated-padding.beancount` | accepts | |
| `harness/journals/app/proj002-price-unit.beancount` | accepts | |
| `harness/journals/app/proj007-flagged-unicode.beancount` | accepts | |
| `harness/journals/app/proj008-payee-narration.beancount` | accepts | |
| `harness/journals/app/valuation-costs.beancount` | accepts | |
| `harness/journals/app/valuation-dates.beancount` | accepts | |
| `harness/journals/app/valuation-fifo-components.beancount` | accepts | |
| `harness/journals/app/valuation-graph.beancount` | accepts | |
| `harness/journals/app/valuation-precedence.beancount` | accepts | |
| `harness/journals/app/verbatim-price-annotations.beancount` | accepts | |
| `harness/journals/app/zero-posting.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-booking-error.beancount` | rejects | `auto-accounts-booking-error.beancount:5: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/auto-accounts-close-ok.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-currencies.beancount` | rejects | `auto-accounts-currencies.beancount:11: Invalid currency 'JPY' for Balance directive:` |
| `spec/beancount/probes/auto-accounts-directives.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-errors-order.beancount` | rejects | `auto-accounts-errors-order.beancount:31: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/auto-accounts-first-use.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-mixed.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-open-after-use.beancount` | rejects | `auto-accounts-open-after-use.beancount:5: Invalid reference to inactive account 'Assets:B'` |
| `spec/beancount/probes/auto-accounts-twice.beancount` | accepts | |
| `spec/beancount/probes/auto-accounts-use-after-close.beancount` | rejects | `auto-accounts-use-after-close.beancount:8: Duplicate close directive for Assets:A` |
| `spec/beancount/probes/auto-accounts.beancount` | accepts | |
| `spec/beancount/probes/balance-directive-account-errors.beancount` | rejects | `balance-directive-account-errors.beancount:6: Invalid currency 'USD' for Balance directive:` |
| `spec/beancount/probes/balance-directive-day.beancount` | accepts | |
| `spec/beancount/probes/balance-directive-duplicates.beancount` | rejects | `balance-directive-duplicates.beancount:11: Balance failed for 'Assets:Bank': expected 1 USD != accumulated 0 USD (1 too little)` |
| `spec/beancount/probes/balance-directive-fails.beancount` | rejects | `balance-directive-fails.beancount:29: Balance failed for 'Assets:G': expected 5 USD != accumulated 0 USD (5 too little)` |
| `spec/beancount/probes/balance-directive-lots.beancount` | accepts | |
| `spec/beancount/probes/balance-directive-rejected-transactions.beancount` | rejects | `balance-directive-rejected-transactions.beancount:13: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/balance-directive-subaccounts.beancount` | accepts | |
| `spec/beancount/probes/balance-directive-syntax.beancount` | rejects | `balance-directive-syntax.beancount:7: syntax error, unexpected LCURL, expecting end of file or EOL` |
| `spec/beancount/probes/balance-directive-tolerance.beancount` | accepts | |
| `spec/beancount/probes/balance-directive.beancount` | accepts | |
| `spec/beancount/probes/balance-fails-integers.beancount` | rejects | `balance-fails-integers.beancount:4: Transaction does not balance: (-0.4 EUR)` |
| `spec/beancount/probes/balance-fails-large-residual.beancount` | rejects | `balance-fails-large-residual.beancount:8: Transaction does not balance: (9999.00000000 EUR)` |
| `spec/beancount/probes/balance-fails-price.beancount` | rejects | `balance-fails-price.beancount:4: Transaction does not balance: (-0.005 EUR)` |
| `spec/beancount/probes/balance-fails-residual-1e28.beancount` | rejects | `balance-fails-residual-1e28.beancount:4: Transaction does not balance: (9999999999999999999999999999 EUR)` |
| `spec/beancount/probes/balance-fails-tolerance.beancount` | rejects | `balance-fails-tolerance.beancount:4: Transaction does not balance: (-0.011 EUR)` |
| `spec/beancount/probes/balance-fails-two-elided.beancount` | rejects | `balance-fails-two-elided.beancount:6: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/balance-tolerance.beancount` | accepts | |
| `spec/beancount/probes/balance-total-price-rounding.beancount` | rejects | `balance-total-price-rounding.beancount:4: Transaction does not balance: (-0.000000000000000000000000001 EUR)` |
| `spec/beancount/probes/booking-bought-back-other-currency.beancount` | rejects | `booking-bought-back-other-currency.beancount:7: No position matches "Posting(account='Assets:Stock', units=5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='USD', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-bought-back-other-currency.beancount', 'lineno': 9})" against balance (-10 AAA {1 EUR, 2026-01-02})` |
| `spec/beancount/probes/booking-commodity-blamed.beancount` | rejects | `booking-commodity-blamed.beancount:8: Could not resolve units currency` |
| `spec/beancount/probes/booking-commodity-from-account.beancount` | accepts | |
| `spec/beancount/probes/booking-commodity-nothing-says.beancount` | rejects | `booking-commodity-nothing-says.beancount:13: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/booking-cost-without-currency-errors.beancount` | rejects | `booking-cost-without-currency-errors.beancount:12: Not enough lots to reduce "-14 AAA {}": 10 AAA {1 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-cost-without-currency.beancount` | accepts | |
| `spec/beancount/probes/booking-currency-groups-errors.beancount` | rejects | `booking-currency-groups-errors.beancount:11: Not enough lots to reduce "-50 AAA {1 EUR}": 10 AAA {1 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-currency-groups-fifo-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-default-is-strict.beancount` | rejects | `booking-default-is-strict.beancount:9: Ambiguous matches for "-1 BTC {}": 1 BTC {10 EUR, 2026-01-02}, 1 BTC {20 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-empty-cost-written-first.beancount` | rejects | `booking-empty-cost-written-first.beancount:10: No position matches "Posting(account='Assets:Stock', units=-10 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-empty-cost-written-first.beancount', 'lineno': 12})" against balance (10 AAA {2 EUR, 2026-01-03})` |
| `spec/beancount/probes/booking-exact-figures.beancount` | accepts | |
| `spec/beancount/probes/booking-fifo-several-lots-then-short-sale.beancount` | accepts | |
| `spec/beancount/probes/booking-fifo-several-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-fifo-short-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-fifo-then-another-commodity.beancount` | accepts | |
| `spec/beancount/probes/booking-fifo.beancount` | accepts | |
| `spec/beancount/probes/booking-full-sale-precision.beancount` | accepts | |
| `spec/beancount/probes/booking-full-sale-sum-order.beancount` | rejects | `booking-full-sale-sum-order.beancount:21: Ambiguous matches for "-10 ABC {}": 0.000000000000000000000000005 ABC {1 EUR, 2026-01-02, "first"}, 0.000000000000000000000000005 ABC {1 EUR, 2026-01-02, "second"}, 10 ABC {1 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-group-order.beancount` | rejects | `booking-group-order.beancount:32: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/booking-hifo-short-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-hifo-then-another-commodity-at-cost.beancount` | accepts | |
| `spec/beancount/probes/booking-hifo-tie-none-mixed.beancount` | accepts | |
| `spec/beancount/probes/booking-hifo.beancount` | accepts | |
| `spec/beancount/probes/booking-large-figures.beancount` | accepts | |
| `spec/beancount/probes/booking-lifo-several-lots-twice.beancount` | accepts | |
| `spec/beancount/probes/booking-lifo-short-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-lifo.beancount` | accepts | |
| `spec/beancount/probes/booking-line-elided-after-amounts.beancount` | rejects | `booking-line-elided-after-amounts.beancount:8: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/booking-line-missing-number-first.beancount` | rejects | `booking-line-missing-number-first.beancount:6: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/booking-line-negative-price.beancount` | rejects | `booking-line-negative-price.beancount:7: Negative prices are not allowed: -12.5 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/booking-line-no-matching-lot.beancount` | rejects | `booking-line-no-matching-lot.beancount:10: No position matches "Posting(account='Assets:Stock', units=-1 BTC, cost=CostSpec(number_per=Decimal('20'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-line-no-matching-lot.beancount', 'lineno': 12})" against balance (1 BTC {10 EUR, 2026-01-02})` |
| `spec/beancount/probes/booking-line-no-units-currency.beancount` | rejects | `booking-line-no-units-currency.beancount:7: Could not resolve units currency` |
| `spec/beancount/probes/booking-line-not-enough-lots.beancount` | rejects | `booking-line-not-enough-lots.beancount:10: Not enough lots to reduce "-2 BTC {}": 1 BTC {10 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-line-price-without-units.beancount` | rejects | `booking-line-price-without-units.beancount:7: Could not resolve units currency` |
| `spec/beancount/probes/booking-line-second-posting.beancount` | rejects | `booking-line-second-posting.beancount:8: Failed to categorize posting 2` |
| `spec/beancount/probes/booking-line-three-elided.beancount` | rejects | `booking-line-three-elided.beancount:9: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/booking-line-units-missing-number.beancount` | rejects | `booking-line-units-missing-number.beancount:7: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/booking-lot-cost-digits.beancount` | accepts | |
| `spec/beancount/probes/booking-lots-keep-their-places.beancount` | accepts | |
| `spec/beancount/probes/booking-lots-of-both-signs.beancount` | rejects | `booking-lots-of-both-signs.beancount:14: Not enough lots to reduce "-4 AAA {}": 3 AAA {1 EUR, 2026-01-02}, -2 AAA {2 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-negative-total-units-left-out.beancount` | rejects | `booking-negative-total-units-left-out.beancount:5: Negative prices are not allowed: -10 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/booking-none-cancelled.beancount` | rejects | `booking-none-cancelled.beancount:25: Failed to categorize posting 1` |
| `spec/beancount/probes/booking-none.beancount` | accepts | |
| `spec/beancount/probes/booking-open-costs-errors.beancount` | rejects | `booking-open-costs-errors.beancount:10: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/booking-open-costs.beancount` | accepts | |
| `spec/beancount/probes/booking-option.beancount` | accepts | |
| `spec/beancount/probes/booking-price-without-currency.beancount` | rejects | `booking-price-without-currency.beancount:39: Failed to categorize posting 1` |
| `spec/beancount/probes/booking-refusals-after-errors.beancount` | rejects | `booking-refusals-after-errors.beancount:11: Total price on a posting without units: 10 EUR.` |
| `spec/beancount/probes/booking-residual-in-posting-order.beancount` | rejects | `booking-residual-in-posting-order.beancount:5: Transaction does not balance: (-0.00000000000000000000000001 USD)` |
| `spec/beancount/probes/booking-roles-errors.beancount` | rejects | `booking-roles-errors.beancount:10: Amount is zero: "0 AAA"` |
| `spec/beancount/probes/booking-roles.beancount` | accepts | |
| `spec/beancount/probes/booking-selectors.beancount` | accepts | |
| `spec/beancount/probes/booking-sells-everything-errors.beancount` | rejects | `booking-sells-everything-errors.beancount:32: Ambiguous matches for "-2.0 AAA {}": 1.01 AAA {1 EUR, 2026-01-02}, 1.02 AAA {2 EUR, 2026-01-03}` |
| `spec/beancount/probes/booking-sells-everything.beancount` | accepts | |
| `spec/beancount/probes/booking-short-lots-not-enough.beancount` | rejects | `booking-short-lots-not-enough.beancount:10: Not enough lots to reduce "21 AAA {}": -10 AAA {1 EUR, 2026-01-02}, -10 AAA {2 EUR, 2026-01-03}` |
| `spec/beancount/probes/booking-sold-out-lot-left.beancount` | rejects | `booking-sold-out-lot-left.beancount:8: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-sold-out-lot-left.beancount', 'lineno': 10})" against balance (10 AAA {2 EUR, 2026-01-02})` |
| `spec/beancount/probes/booking-sold-out-open-cost-and-gain.beancount` | rejects | `booking-sold-out-open-cost-and-gain.beancount:10: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/booking-sold-out-other-currency.beancount` | rejects | `booking-sold-out-other-currency.beancount:7: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='USD', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-sold-out-other-currency.beancount', 'lineno': 9})" against balance (10 AAA {1 EUR, 2026-01-02})` |
| `spec/beancount/probes/booking-sold-out-then-more.beancount` | accepts | |
| `spec/beancount/probes/booking-sold-out-two-open-costs.beancount` | accepts | |
| `spec/beancount/probes/booking-sold-short-before-selling-out.beancount` | rejects | `booking-sold-short-before-selling-out.beancount:7: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('2'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': 'booking-sold-short-before-selling-out.beancount', 'lineno': 8})" against balance (10 AAA {1 EUR, 2026-01-02})` |
| `spec/beancount/probes/booking-strict-ambiguous.beancount` | rejects | `booking-strict-ambiguous.beancount:9: Ambiguous matches for "-1 BTC {}": 1 BTC {10 EUR, 2026-01-02}, 1 BTC {20 EUR, 2026-01-02}` |
| `spec/beancount/probes/booking-strict-single-lot.beancount` | accepts | |
| `spec/beancount/probes/booking-strict-with-size.beancount` | accepts | |
| `spec/beancount/probes/booking-tied-lots.beancount` | accepts | |
| `spec/beancount/probes/booking-tolerance-without-currency.beancount` | rejects | `booking-tolerance-without-currency.beancount:33: Transaction does not balance: (-0.0001 USD)` |
| `spec/beancount/probes/booking-units-left-out-errors.beancount` | rejects | `booking-units-left-out-errors.beancount:10: Could not resolve units currency` |
| `spec/beancount/probes/booking-units-left-out-undated.beancount` | accepts | |
| `spec/beancount/probes/booking-units-left-out.beancount` | accepts | |
| `spec/beancount/probes/booking-units-rounded.beancount` | rejects | `booking-units-rounded.beancount:42: Amount is zero: "0.0 AAA"` |
| `spec/beancount/probes/booking-whole-lot-digits.beancount` | accepts | |
| `spec/beancount/probes/booking-zero-amount-at-cost-negative.beancount` | rejects | `booking-zero-amount-at-cost-negative.beancount:5: Amount is zero: "0 BTC"` |
| `spec/beancount/probes/booking-zero-amount-at-cost-places.beancount` | rejects | `booking-zero-amount-at-cost-places.beancount:5: Amount is zero: "0.00 BTC"` |
| `spec/beancount/probes/booking-zero-amount-at-cost-second.beancount` | rejects | `booking-zero-amount-at-cost-second.beancount:6: Amount is zero: "0 BTC"` |
| `spec/beancount/probes/booking-zero-amount-at-cost.beancount` | rejects | `booking-zero-amount-at-cost.beancount:5: Amount is zero: "0 BTC"` |
| `spec/beancount/probes/booking-zero-amount-plain.beancount` | accepts | |
| `spec/beancount/probes/booking-zero-amount-with-price.beancount` | accepts | |
| `spec/beancount/probes/booking-zero-units-total-price.beancount` | rejects | `booking-zero-units-total-price.beancount:26: Total price on a posting without units: 10 EUR.` |
| `spec/beancount/probes/check-accepted.beancount` | accepts | |
| `spec/beancount/probes/check-account-dates.beancount` | rejects | `check-account-dates.beancount:6: Invalid reference to inactive account 'Expenses:Food'` |
| `spec/beancount/probes/check-account-names.beancount` | rejects | `check-account-names.beancount:5: Invalid account name: Asset:Typo` |
| `spec/beancount/probes/check-account-open-close-days.beancount` | accepts | |
| `spec/beancount/probes/check-account-unknown.beancount` | rejects | `check-account-unknown.beancount:3: Invalid reference to unknown account 'Expenses:Food'` |
| `spec/beancount/probes/check-close-errors.beancount` | rejects | `check-close-errors.beancount:6: Unopened account Assets:B is being closed` |
| `spec/beancount/probes/check-closing-auto-accounts.beancount` | rejects | `<check_closing>:0: Balance failed for 'Assets:Unlisted': expected 0 USD != accumulated 2 USD (2 too much)` |
| `spec/beancount/probes/check-closing-booking.beancount` | rejects | `check-closing-booking.beancount:32: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/check-closing-day.beancount` | accepts | |
| `spec/beancount/probes/check-closing-expressions.beancount` | rejects | `<check_closing>:0: Balance failed for 'Assets:NonzeroExpression': expected 0 EUR != accumulated 1 EUR (1 too much)` |
| `spec/beancount/probes/check-closing-late-open.beancount` | rejects | `<check_closing>:0: Balance failed for 'Assets:Box': expected 0 EUR != accumulated 1 EUR (1 too much)` |
| `spec/beancount/probes/check-closing-link-metadata.beancount` | rejects | `check-closing-link-metadata.beancount:6: syntax error, unexpected LINK, expecting end of file or EOL` |
| `spec/beancount/probes/check-closing-markers.beancount` | rejects | `<check_closing>:0: Balance failed for 'Assets:Brass': expected 0 USD != accumulated 0.01 USD (0.01 too much)` |
| `spec/beancount/probes/check-closing-max-date.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.check_closing":` |
| `spec/beancount/probes/check-closing-order.beancount` | rejects | `<check_closing>:0: Duplicate entry: ...` |
| `spec/beancount/probes/check-closing-pad.beancount` | rejects | `check-closing-pad.beancount:8: Unused Pad entry` |
| `spec/beancount/probes/check-closing-rollover.beancount` | rejects | `check-closing-rollover.beancount:12: Duplicate entry: ...` |
| `spec/beancount/probes/check-commodity-accounts.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'CLO' in 'Assets:Closed'` |
| `spec/beancount/probes/check-commodity-booked.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'ELD' in 'Assets:A'` |
| `spec/beancount/probes/check-commodity-duplicate.beancount` | rejects | `check-commodity-duplicate.beancount:2: Duplicate commodity directives for 'EUR'` |
| `spec/beancount/probes/check-commodity-implicit-reversed.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'BTC' in 'Assets:X'` |
| `spec/beancount/probes/check-commodity-implicit.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'BTC' in 'Assets:X'` |
| `spec/beancount/probes/check-commodity-no-config.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'` |
| `spec/beancount/probes/check-commodity-order.beancount` | rejects | `check-commodity-order.beancount:57: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/check-commodity-others.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'PDB' in 'Assets:Pad'` |
| `spec/beancount/probes/check-commodity-pad.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'PDB' in 'Liabilities:T'` |
| `spec/beancount/probes/check-commodity-parse.beancount` | rejects | `check-commodity-parse.beancount:11: Invalid token: 'this'` |
| `spec/beancount/probes/check-commodity-plugins-first.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cash'` |
| `spec/beancount/probes/check-commodity-plugins-last.beancount` | rejects | `check-commodity-plugins-last.beancount:18: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/check-commodity-plugins-middle.beancount` | rejects | `check-commodity-plugins-middle.beancount:27: Duplicate entry: ...` |
| `spec/beancount/probes/check-commodity-rejected.beancount` | rejects | `check-commodity-rejected.beancount:14: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/check-commodity-roots.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'QQQ' in 'Zeta:Cash'` |
| `spec/beancount/probes/check-commodity-sort.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'SSS' in 'Assets:A-B'` |
| `spec/beancount/probes/check-commodity-twice.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'` |
| `spec/beancount/probes/check-commodity-uses.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'BAL' in 'Assets:Bal'` |
| `spec/beancount/probes/check-commodity-which.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'XA' in 'Assets:A'` |
| `spec/beancount/probes/check-commodity.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'GBP' in 'Assets:A'` |
| `spec/beancount/probes/check-currency-constraint-ok.beancount` | accepts | |
| `spec/beancount/probes/check-currency-constraint.beancount` | rejects | `check-currency-constraint.beancount:6: Invalid currency USD for account 'Expenses:Food'` |
| `spec/beancount/probes/check-digits-date.beancount` | rejects | `check-digits-date.beancount:3: Invalid token: '٢٠٢٦-01-02'` |
| `spec/beancount/probes/check-digits-time.beancount` | rejects | `check-digits-time.beancount:5: Invalid account name: ١:٢٣` |
| `spec/beancount/probes/check-directive-accounts.beancount` | rejects | `check-directive-accounts.beancount:4: Invalid reference to unknown account 'Assets:Never'` |
| `spec/beancount/probes/check-directive-dates.beancount` | rejects | `check-directive-dates.beancount:8: Invalid reference to inactive account 'Assets:Late'` |
| `spec/beancount/probes/check-document-existing.beancount` | accepts | |
| `spec/beancount/probes/check-document-missing.beancount` | rejects | `check-document-missing.beancount:2: File does not exist: "/nonexistent/statement.pdf"` |
| `spec/beancount/probes/check-one-letter-currency-accepted.beancount` | accepts | |
| `spec/beancount/probes/check-one-letter-currency-cost-comma.beancount` | rejects | `check-one-letter-currency-cost-comma.beancount:5: Invalid token: 'X,'` |
| `spec/beancount/probes/check-one-letter-currency-cost.beancount` | rejects | `check-one-letter-currency-cost.beancount:5: Invalid token: 'X}'` |
| `spec/beancount/probes/check-one-letter-currency-crlf.beancount` | rejects | `check-one-letter-currency-crlf.beancount:5: Invalid token: 'X'` |
| `spec/beancount/probes/check-one-letter-currency-eof.beancount` | rejects | `check-one-letter-currency-eof.beancount:6: Invalid token: 'X'` |
| `spec/beancount/probes/check-one-letter-currency-first.beancount` | rejects | `check-one-letter-currency-first.beancount:6: Invalid token: 'X}'` |
| `spec/beancount/probes/check-one-letter-currency-list.beancount` | rejects | `check-one-letter-currency-list.beancount:1: Invalid token: 'X,Y'` |
| `spec/beancount/probes/check-open-duplicate.beancount` | rejects | `check-open-duplicate.beancount:6: Duplicate open directive for Assets:C` |
| `spec/beancount/probes/check-order-dates.beancount` | rejects | `check-order-dates.beancount:18: Invalid reference to unknown account 'Assets:UnBal'` |
| `spec/beancount/probes/check-order-phases.beancount` | rejects | `check-order-phases.beancount:39: Invalid account name: Foo:Bad` |
| `spec/beancount/probes/check-parse-errors.beancount` | rejects | `check-parse-errors.beancount:7: Invalid token: 'this'` |
| `spec/beancount/probes/check-tags-and-meta.beancount` | rejects | `check-tags-and-meta.beancount:1: Attempting to pop absent tag: 'never-pushed'` |
| `spec/beancount/probes/close-tree-auto-accounts-expand-again.beancount` | rejects | `close-tree-auto-accounts-expand-again.beancount:7: Non-leaf account 'Assets:Depot:Bay' has postings on it` |
| `spec/beancount/probes/close-tree-auto-accounts-repeat.beancount` | rejects | `close-tree-auto-accounts-repeat.beancount:14: Invalid reference to inactive account 'Assets:Market:Stall'` |
| `spec/beancount/probes/close-tree-auto-accounts-reversed.beancount` | rejects | `close-tree-auto-accounts-reversed.beancount:13: Invalid reference to inactive account 'Assets:Market:Stall'` |
| `spec/beancount/probes/close-tree-auto-accounts.beancount` | rejects | `<beancount.plugins.close_tree>:0: Unopened account Assets:Market:Future is being closed` |
| `spec/beancount/probes/close-tree-explicit-before-open.beancount` | rejects | `close-tree-explicit-before-open.beancount:2: Unopened account Assets:Annex is being closed` |
| `spec/beancount/probes/close-tree-explicit.beancount` | rejects | `close-tree-explicit.beancount:16: Invalid reference to inactive account 'Assets:Studio:Earlier'` |
| `spec/beancount/probes/close-tree-leafonly-reversed.beancount` | rejects | `<leafonly>:0: Non-leaf account 'Assets:Library' has postings on it` |
| `spec/beancount/probes/close-tree-leafonly.beancount` | rejects | `close-tree-leafonly.beancount:4: Non-leaf account 'Assets:Library:Wing' has postings on it` |
| `spec/beancount/probes/close-tree-nested.beancount` | rejects | `<beancount.plugins.close_tree>:0: Unopened account Assets:Museum:Room:Late is being closed` |
| `spec/beancount/probes/close-tree-noduplicates.beancount` | rejects | `close-tree-noduplicates.beancount:11: Duplicate entry: ...` |
| `spec/beancount/probes/close-tree-parent-open.beancount` | rejects | `<beancount.plugins.close_tree>:0: Unopened account Assets:Garden:Upper is being closed` |
| `spec/beancount/probes/close-tree-unopened.beancount` | rejects | `close-tree-unopened.beancount:7: Invalid reference to inactive account 'Assets:Market:Stall'` |
| `spec/beancount/probes/close-tree.beancount` | accepts | |
| `spec/beancount/probes/comment-lines.beancount` | accepts | |
| `spec/beancount/probes/convert-annotations.beancount` | accepts | |
| `spec/beancount/probes/convert-bridge-arith.beancount` | accepts | |
| `spec/beancount/probes/convert-cost-bridge.beancount` | accepts | |
| `spec/beancount/probes/convert-rate-both-ways.beancount` | accepts | |
| `spec/beancount/probes/convert-rate-dates.beancount` | accepts | |
| `spec/beancount/probes/convert-rate-inverse.beancount` | accepts | |
| `spec/beancount/probes/convert-rate-zero-same-day.beancount` | accepts | |
| `spec/beancount/probes/cost-of-position.beancount` | accepts | |
| `spec/beancount/probes/cost-price-currency-accepted.beancount` | accepts | |
| `spec/beancount/probes/cost-price-currency-forms.beancount` | rejects | `cost-price-currency-forms.beancount:11: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-implicit.beancount` | rejects | `cost-price-currency-implicit.beancount:11: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-methods.beancount` | rejects | `cost-price-currency-methods.beancount:16: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-no-cost-currency.beancount` | rejects | `cost-price-currency-no-cost-currency.beancount:10: No position matches "Posting(account='Assets:S', units=-3 AAA, cost=CostSpec(number_per=<class 'beancount.core.number.MISSING'>, number_total=None, currency='USD', date=None, label=None, merge=False), price=9 USD, flag=None, meta={'filename': 'cost-price-currency-no-cost-currency.beancount', 'lineno': 11})" against balance (50 AAA {2 EUR, 2026-01-02})` |
| `spec/beancount/probes/cost-price-currency-order.beancount` | rejects | `cost-price-currency-order.beancount:15: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-sellgains.beancount` | rejects | `cost-price-currency-sellgains.beancount:12: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-syntax-forms.beancount` | rejects | `cost-price-currency-syntax-forms.beancount:13: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-syntax-slashed.beancount` | rejects | `cost-price-currency-syntax-slashed.beancount:7: Cost and price currencies must match: /6J != /7J` |
| `spec/beancount/probes/cost-price-currency-syntax.beancount` | rejects | `cost-price-currency-syntax.beancount:11: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/cost-price-currency-total-units-left-out-bare.beancount` | rejects | `cost-price-currency-total-units-left-out-bare.beancount:16: Total price on a posting without units:  USD.` |
| `spec/beancount/probes/cost-price-currency-total-units-left-out.beancount` | rejects | `cost-price-currency-total-units-left-out.beancount:15: Total price on a posting without units: 9 USD.` |
| `spec/beancount/probes/cost-price-currency-units.beancount` | rejects | `cost-price-currency-units.beancount:16: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/date-slashes.beancount` | accepts | |
| `spec/beancount/probes/directives-ignored.beancount` | accepts | |
| `spec/beancount/probes/format-account-characters-indent.beancount` | accepts | |
| `spec/beancount/probes/format-account-characters.beancount` | accepts | |
| `spec/beancount/probes/format-align-expressions.beancount` | accepts | |
| `spec/beancount/probes/format-align-idempotent.beancount` | accepts | |
| `spec/beancount/probes/format-align-indent-ignored.beancount` | accepts | |
| `spec/beancount/probes/format-align-indent-tie.beancount` | accepts | |
| `spec/beancount/probes/format-align-indent.beancount` | accepts | |
| `spec/beancount/probes/format-align-kinds.beancount` | accepts | |
| `spec/beancount/probes/format-align-string.beancount` | accepts | |
| `spec/beancount/probes/format-align-unaligned-width.beancount` | accepts | |
| `spec/beancount/probes/format-align-unaligned.beancount` | accepts | |
| `spec/beancount/probes/format-align-width-lots.beancount` | accepts | |
| `spec/beancount/probes/format-align-width-narrow.beancount` | accepts | |
| `spec/beancount/probes/format-align-width.beancount` | accepts | |
| `spec/beancount/probes/format-comment-indent.beancount` | accepts | |
| `spec/beancount/probes/format-crlf.beancount` | accepts | |
| `spec/beancount/probes/format-directives.beancount` | accepts | |
| `spec/beancount/probes/format-flag-gap-star.beancount` | accepts | |
| `spec/beancount/probes/format-flag-gap.beancount` | accepts | |
| `spec/beancount/probes/format-indent.beancount` | accepts | |
| `spec/beancount/probes/format-metadata-indent.beancount` | accepts | |
| `spec/beancount/probes/format-no-final-newline.beancount` | accepts | |
| `spec/beancount/probes/format-separator.beancount` | accepts | |
| `spec/beancount/probes/format-trailing.beancount` | accepts | |
| `spec/beancount/probes/hash-line.beancount` | accepts | |
| `spec/beancount/probes/header-flags.beancount` | accepts | |
| `spec/beancount/probes/header-strings.beancount` | accepts | |
| `spec/beancount/probes/holdings-sums.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-auto-accounts-reversed.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-auto-accounts.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-booking-methods.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-both-ways.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-convert.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-cost-and-price.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-cost-places.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-dedupe-values.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-dedupe.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-duplicates.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-inferred.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-negative-and-zero.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-negative-price.beancount` | rejects | `implicit-prices-negative-price.beancount:6: Negative prices are not allowed: -3 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/implicit-prices-numbers.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-order.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-reduction-lots.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-reductions.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-rejected.beancount` | rejects | `implicit-prices-rejected.beancount:13: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/implicit-prices-twice.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices-zero-units-at-cost.beancount` | rejects | `implicit-prices-zero-units-at-cost.beancount:6: Amount is zero: "0 BTC"` |
| `spec/beancount/probes/implicit-prices-zero-units-total.beancount` | accepts | |
| `spec/beancount/probes/implicit-prices.beancount` | accepts | |
| `spec/beancount/probes/indented-tags-after-posting.beancount` | rejects | `indented-tags-after-posting.beancount:8: Tags or links not allowed after first Posting: TagsLinks(tags={'late1'}, links=set())` |
| `spec/beancount/probes/indented-tags-bad-line.beancount` | rejects | `indented-tags-bad-line.beancount:8: Invalid token: 'word'` |
| `spec/beancount/probes/indented-tags-bad-names.beancount` | rejects | `indented-tags-bad-names.beancount:9: Invalid token: 'é'` |
| `spec/beancount/probes/indented-tags-compound-late.beancount` | rejects | `indented-tags-compound-late.beancount:7: Tags or links not allowed after first Posting: TagsLinks(tags={'late1', 'late2'}, links=set())` |
| `spec/beancount/probes/indented-tags-compound.beancount` | rejects | `indented-tags-compound.beancount:14: Duplicate entry: ...` |
| `spec/beancount/probes/indented-tags-directives.beancount` | rejects | `indented-tags-directives.beancount:7: syntax error, unexpected TAG, expecting end of file or EOL or KEY` |
| `spec/beancount/probes/indented-tags-layouts.beancount` | rejects | `indented-tags-layouts.beancount:16: Duplicate entry: ...` |
| `spec/beancount/probes/indented-tags-noduplicates-after-posting.beancount` | rejects | `indented-tags-noduplicates-after-posting.beancount:13: Tags or links not allowed after first Posting: TagsLinks(tags={'x'}, links=set())` |
| `spec/beancount/probes/indented-tags-noduplicates.beancount` | rejects | `indented-tags-noduplicates.beancount:23: Duplicate entry: ...` |
| `spec/beancount/probes/indented-tags-pushtag.beancount` | accepts | |
| `spec/beancount/probes/indented-tags-quiet.beancount` | rejects | `indented-tags-quiet.beancount:7: syntax error, unexpected TAG, expecting end of file or EOL or KEY` |
| `spec/beancount/probes/indented-tags-stray.beancount` | rejects | `indented-tags-stray.beancount:12: syntax error, unexpected INDENT` |
| `spec/beancount/probes/indented-tags.beancount` | accepts | |
| `spec/beancount/probes/interpolation-groups.beancount` | accepts | |
| `spec/beancount/probes/interpolation-rounds-to-zero.beancount` | accepts | |
| `spec/beancount/probes/interpolation-several-currencies.beancount` | accepts | |
| `spec/beancount/probes/interpolation-sum-through-zero.beancount` | accepts | |
| `spec/beancount/probes/interpolation.beancount` | accepts | |
| `spec/beancount/probes/leafonly-auto-accounts.beancount` | rejects | `leafonly-auto-accounts.beancount:5: Non-leaf account 'Assets:Declared' has postings on it` |
| `spec/beancount/probes/leafonly-directives.beancount` | rejects | `leafonly-directives.beancount:13: Non-leaf account 'Assets:Close' has postings on it` |
| `spec/beancount/probes/leafonly-generated-lines.beancount` | rejects | `<auto_accounts>:0: Non-leaf account 'Assets:A' has postings on it` |
| `spec/beancount/probes/leafonly-implicit.beancount` | rejects | `<leafonly>:0: Non-leaf account 'Assets:AbsentParent' has postings on it` |
| `spec/beancount/probes/leafonly-order.beancount` | rejects | `leafonly-order.beancount:30: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/leafonly.beancount` | rejects | `leafonly.beancount:4: Non-leaf account 'Assets:Alpha' has postings on it` |
| `spec/beancount/probes/lots-costs.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-currency-with-price.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-currency-without-payment.beancount` | rejects | `lots-inferred-cost-currency-without-payment.beancount:5: Transaction does not balance: (-50.00 USD)` |
| `spec/beancount/probes/lots-inferred-cost-currency.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-date-and-label.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-division.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-double-braces.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-elided-posting.beancount` | rejects | `lots-inferred-cost-elided-posting.beancount:6: Failed to categorize posting 1` |
| `spec/beancount/probes/lots-inferred-cost-equal-lots.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-integers.beancount` | rejects | `lots-inferred-cost-integers.beancount:6: Transaction does not balance: (-0.000000000000000000000000001 EUR)` |
| `spec/beancount/probes/lots-inferred-cost-label-comma.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-negative-result.beancount` | rejects | `lots-inferred-cost-negative-result.beancount:7: Cost is negative: "Cost(number=Decimal('-12.50'), currency='EUR', date=datetime.date(2026, 1, 2), label=None)"` |
| `spec/beancount/probes/lots-inferred-cost-negative-units.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-paid-with-price.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-price-currency-paid.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-price-currency.beancount` | rejects | `lots-inferred-cost-price-currency.beancount:6: Transaction does not balance: (-50.00 EUR)` |
| `spec/beancount/probes/lots-inferred-cost-then-sale.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-two-currencies.beancount` | rejects | `lots-inferred-cost-two-currencies.beancount:6: Failed to categorize posting 1` |
| `spec/beancount/probes/lots-inferred-cost-two-lots.beancount` | rejects | `lots-inferred-cost-two-lots.beancount:8: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/lots-inferred-cost-two-payments.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-unbalanced.beancount` | rejects | `lots-inferred-cost-unbalanced.beancount:6: Transaction does not balance: (-10.00 USD)` |
| `spec/beancount/probes/lots-inferred-cost-with-price.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-zero-residual.beancount` | accepts | |
| `spec/beancount/probes/lots-inferred-cost-zero-units.beancount` | rejects | `lots-inferred-cost-zero-units.beancount:4: Transaction does not balance: (-5.00 EUR)` |
| `spec/beancount/probes/lots-inferred-cost.beancount` | accepts | |
| `spec/beancount/probes/lots-negative-without-lot.beancount` | accepts | |
| `spec/beancount/probes/margin-comment-quote-errors.beancount` | rejects | `margin-comment-quote-errors.beancount:6: Invalid token: 'X}'` |
| `spec/beancount/probes/margin-comment-quote.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-bang.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-bom.beancount` | rejects | `margin-ends-bom.beancount:1: Invalid token: '﻿!'` |
| `spec/beancount/probes/margin-ends-colon.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-crlf.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-lone-cr.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-lone.beancount` | rejects | `margin-ends-lone.beancount:1: syntax error, unexpected FLAG` |
| `spec/beancount/probes/margin-ends-only.beancount` | accepts | |
| `spec/beancount/probes/margin-ends-query.beancount` | accepts | |
| `spec/beancount/probes/margin-lines-errors.beancount` | rejects | `margin-lines-errors.beancount:3: syntax error, unexpected TAG` |
| `spec/beancount/probes/margin-lines-lone-char-counts.beancount` | rejects | `margin-lines-lone-char-counts.beancount:2: syntax error, unexpected FLAG` |
| `spec/beancount/probes/margin-lines-lone-flag.beancount` | rejects | `margin-lines-lone-flag.beancount:2: syntax error, unexpected FLAG` |
| `spec/beancount/probes/margin-lines.beancount` | accepts | |
| `spec/beancount/probes/negative-price-beside-cost.beancount` | rejects | `negative-price-beside-cost.beancount:12: Negative prices are not allowed: -9.50 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/negative-price-expression.beancount` | rejects | `negative-price-expression.beancount:12: Invalid token: '¤'` |
| `spec/beancount/probes/negative-price-order-readable.beancount` | rejects | `negative-price-order-readable.beancount:14: Negative prices are not allowed: -12 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/negative-price-order.beancount` | rejects | `negative-price-order.beancount:16: Negative prices are not allowed: -12 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/negative-price-stray-run-token.beancount` | rejects | `negative-price-stray-run-token.beancount:10: syntax error, unexpected INDENT` |
| `spec/beancount/probes/negative-price-stray-run.beancount` | rejects | `negative-price-stray-run.beancount:10: syntax error, unexpected INDENT` |
| `spec/beancount/probes/noduplicates-costs.beancount` | rejects | `noduplicates-costs.beancount:13: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-directive-fields.beancount` | rejects | `noduplicates-directive-fields.beancount:46: File does not exist: "/nonexistent/a.pdf"` |
| `spec/beancount/probes/noduplicates-directives.beancount` | rejects | `noduplicates-directives.beancount:32: File does not exist: "/nonexistent/statement.pdf"` |
| `spec/beancount/probes/noduplicates-header.beancount` | rejects | `noduplicates-header.beancount:45: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-metadata.beancount` | rejects | `noduplicates-metadata.beancount:11: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-order-parse.beancount` | rejects | `noduplicates-order-parse.beancount:16: Invalid account name: Foo:Bad` |
| `spec/beancount/probes/noduplicates-order.beancount` | rejects | `noduplicates-order.beancount:48: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/noduplicates-pad.beancount` | rejects | `noduplicates-pad.beancount:16: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-payee.beancount` | rejects | `noduplicates-payee.beancount:20: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-plugins-reversed.beancount` | rejects | `noduplicates-plugins-reversed.beancount:10: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-plugins.beancount` | rejects | `noduplicates-plugins.beancount:10: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-postings.beancount` | rejects | `noduplicates-postings.beancount:13: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates-pushtag.beancount` | rejects | `noduplicates-pushtag.beancount:19: File does not exist: "/nonexistent/statement.pdf"` |
| `spec/beancount/probes/noduplicates-rejected.beancount` | rejects | `noduplicates-rejected.beancount:11: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/noduplicates-twice.beancount` | rejects | `noduplicates-twice.beancount:13: Duplicate entry: ...` |
| `spec/beancount/probes/noduplicates.beancount` | rejects | `noduplicates.beancount:12: Duplicate entry: ...` |
| `spec/beancount/probes/number-expression-balance.beancount` | rejects | `number-expression-balance.beancount:27: Balance failed for 'Assets:B': expected 500 EUR != accumulated 500.01 EUR (0.01 too much)` |
| `spec/beancount/probes/number-expression-display.beancount` | accepts | |
| `spec/beancount/probes/number-expression-division.beancount` | accepts | |
| `spec/beancount/probes/number-expression-errors.beancount` | rejects | `number-expression-errors.beancount:9: syntax error, unexpected RPAREN, expecting PLUS or MINUS or LPAREN or NUMBER` |
| `spec/beancount/probes/number-expression-format.beancount` | rejects | `number-expression-format.beancount:42: Balance failed for 'Assets:A': expected 0 EUR != accumulated 300018.50 EUR (300018.50 too much)` |
| `spec/beancount/probes/number-expression-metadata.beancount` | accepts | |
| `spec/beancount/probes/number-expression-operators.beancount` | accepts | |
| `spec/beancount/probes/number-expression-places.beancount` | accepts | |
| `spec/beancount/probes/number-expression-positions.beancount` | accepts | |
| `spec/beancount/probes/number-expression-price-directive.beancount` | accepts | |
| `spec/beancount/probes/number-expression-tolerance-fails.beancount` | rejects | `number-expression-tolerance-fails.beancount:4: Transaction does not balance: (-0.00000000000000000000000001 EUR)` |
| `spec/beancount/probes/number-expression-tolerance.beancount` | accepts | |
| `spec/beancount/probes/number-expression-zero.beancount` | accepts | |
| `spec/beancount/probes/number-forms.beancount` | accepts | |
| `spec/beancount/probes/option-repeated-last-wins.beancount` | accepts | |
| `spec/beancount/probes/option-title-twice.beancount` | accepts | |
| `spec/beancount/probes/options-harmless.beancount` | accepts | |
| `spec/beancount/probes/ordering.beancount` | accepts | |
| `spec/beancount/probes/org-heading-lines.beancount` | accepts | |
| `spec/beancount/probes/pad-account-errors.beancount` | rejects | `pad-account-errors.beancount:17: Invalid currency 'USD' for Balance directive:` |
| `spec/beancount/probes/pad-again.beancount` | accepts | |
| `spec/beancount/probes/pad-amount.beancount` | accepts | |
| `spec/beancount/probes/pad-child-balance-parent.beancount` | rejects | `pad-child-balance-parent.beancount:8: Unused Pad entry` |
| `spec/beancount/probes/pad-consumed.beancount` | rejects | `pad-consumed.beancount:8: Unused Pad entry` |
| `spec/beancount/probes/pad-lots-at-cost.beancount` | rejects | `pad-lots-at-cost.beancount:13: Attempt to pad an entry with cost for balance: (3 BTC {10 EUR, 2026-01-02}, 2 BTC {12 EUR, 2026-01-03})` |
| `spec/beancount/probes/pad-narration-numbers.beancount` | accepts | |
| `spec/beancount/probes/pad-parent-balance-child.beancount` | rejects | `pad-parent-balance-child.beancount:12: Balance failed for 'Assets:Bank:Sub': expected 500.00 EUR != accumulated 100.00 EUR (400.00 too little)` |
| `spec/beancount/probes/pad-rejected-transactions.beancount` | rejects | `pad-rejected-transactions.beancount:13: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/pad-same-date-as-balance.beancount` | rejects | `pad-same-date-as-balance.beancount:4: Unused Pad entry` |
| `spec/beancount/probes/pad-same-day-order.beancount` | accepts | |
| `spec/beancount/probes/pad-subaccounts.beancount` | accepts | |
| `spec/beancount/probes/pad-two-currencies.beancount` | accepts | |
| `spec/beancount/probes/pad-unused.beancount` | rejects | `pad-unused.beancount:9: Unused Pad entry` |
| `spec/beancount/probes/pad.beancount` | accepts | |
| `spec/beancount/probes/plugin-number-argument.beancount` | rejects | `plugin-number-argument.beancount:1: syntax error, unexpected NUMBER, expecting end of file or EOL or STRING` |
| `spec/beancount/probes/plugin-three-strings.beancount` | rejects | `plugin-three-strings.beancount:1: syntax error, unexpected STRING, expecting end of file or EOL` |
| `spec/beancount/probes/plugin-unquoted-name.beancount` | rejects | `plugin-unquoted-name.beancount:1: Invalid token: 'beancount.plugins.auto_accounts'` |
| `spec/beancount/probes/posting-flags.beancount` | accepts | |
| `spec/beancount/probes/postings-lot-ties.beancount` | accepts | |
| `spec/beancount/probes/postings-order.beancount` | accepts | |
| `spec/beancount/probes/price-table.beancount` | accepts | |
| `spec/beancount/probes/prices-exponent.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-bare.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-conversion.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-currency-two-groups.beancount` | rejects | `prices-inferred-currency-two-groups.beancount:8: Failed to categorize posting 1` |
| `spec/beancount/probes/prices-inferred-currency.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-division.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-negative-units.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-number.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-other-currency.beancount` | rejects | `prices-inferred-other-currency.beancount:6: Transaction does not balance: (-50.00 EUR)` |
| `spec/beancount/probes/prices-inferred-total-number-only.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-total.beancount` | accepts | |
| `spec/beancount/probes/prices-inferred-two-currencies.beancount` | rejects | `prices-inferred-two-currencies.beancount:6: Transaction does not balance: (-10.00 USD)` |
| `spec/beancount/probes/prices-inferred-wrong-sign.beancount` | rejects | `prices-inferred-wrong-sign.beancount:6: Transaction does not balance: (100.00 EUR)` |
| `spec/beancount/probes/prices.beancount` | accepts | |
| `spec/beancount/probes/refused/average-booking.beancount` | rejects | `average-booking.beancount:8: AVERAGE method is not supported` |
| `spec/beancount/probes/refused/check-closing-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.check_closing":` |
| `spec/beancount/probes/refused/check-commodity-config-anchored.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USDX' in 'Assets:AB'` |
| `spec/beancount/probes/refused/check-commodity-config-duplicate-key.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'` |
| `spec/beancount/probes/refused/check-commodity-config-empty-dict.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'` |
| `spec/beancount/probes/refused/check-commodity-config-empty-string.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:A'` |
| `spec/beancount/probes/refused/check-commodity-config-list.beancount` | rejects | `<commodity_attr>:0: Invalid configuration for check_commodity plugin; skipping.` |
| `spec/beancount/probes/refused/check-commodity-config-skip-all.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'YYY' in 'Price Directive Context'` |
| `spec/beancount/probes/refused/check-commodity-config-skip.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:B'` |
| `spec/beancount/probes/refused/check-commodity-config-text.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.check_commodity":` |
| `spec/beancount/probes/refused/check-commodity-config-value-list.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.check_commodity":` |
| `spec/beancount/probes/refused/check-commodity-config-value-number.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.check_commodity":` |
| `spec/beancount/probes/refused/close-tree-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.close_tree":` |
| `spec/beancount/probes/refused/cost-merge.beancount` | rejects | `cost-merge.beancount:5: Cost merging is not supported yet` |
| `spec/beancount/probes/refused/cost-partial-per-unit.beancount` | accepts | |
| `spec/beancount/probes/refused/cost-partial-total.beancount` | accepts | |
| `spec/beancount/probes/refused/cost-price-currency-average.beancount` | rejects | `cost-price-currency-average.beancount:10: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/refused/cost-price-currency-price-number.beancount` | rejects | `cost-price-currency-price-number.beancount:11: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/refused/cost-price-currency-price-without-currency.beancount` | accepts | |
| `spec/beancount/probes/refused/cost-price-currency-total-only.beancount` | rejects | `cost-price-currency-total-only.beancount:6: Cost and price currencies must match: EUR != USD` |
| `spec/beancount/probes/refused/format-account-characters-unread.beancount` | accepts | |
| `spec/beancount/probes/refused/format-bom.beancount` | rejects | `format-bom.beancount:1: Invalid token: '﻿2026-01-01'` |
| `spec/beancount/probes/refused/format-nbsp-separator.beancount` | rejects | `format-nbsp-separator.beancount:5: Invalid token: '.50'` |
| `spec/beancount/probes/refused/format-transaction-ends.beancount` | rejects | `format-transaction-ends.beancount:7: syntax error, unexpected INDENT` |
| `spec/beancount/probes/refused/include.beancount` | rejects | `<load>:0: File glob "other.beancount" does not match any files` |
| `spec/beancount/probes/refused/inferred-price-with-cost.beancount` | rejects | `inferred-price-with-cost.beancount:12: Too many missing numbers for currency group 'EUR'` |
| `spec/beancount/probes/refused/leafonly-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.leafonly":` |
| `spec/beancount/probes/refused/metadata-after-blank.beancount` | rejects | `metadata-after-blank.beancount:4: syntax error, unexpected INDENT` |
| `spec/beancount/probes/refused/noduplicates-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.noduplicates":` |
| `spec/beancount/probes/refused/number-expression-division-by-zero-first-operand.beancount` | rejects | `number-expression-division-by-zero-first-operand.beancount:9: SystemError: <class 'decimal.Decimal'> returned a result with an exception set` |
| `spec/beancount/probes/refused/number-expression-division-by-zero-negative-price.beancount` | rejects | `number-expression-division-by-zero-negative-price.beancount:9: Negative prices are not allowed: -12 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/refused/number-expression-division-by-zero.beancount` | crashes | |
| `spec/beancount/probes/refused/number-expression-operands-too-large.beancount` | accepts | |
| `spec/beancount/probes/refused/number-expression-stacked-sign.beancount` | accepts | |
| `spec/beancount/probes/refused/number-expression-tolerance-sum.beancount` | accepts | |
| `spec/beancount/probes/refused/option-tolerance.beancount` | rejects | `option-tolerance.beancount:7: Transaction does not balance: (-0.4 EUR)` |
| `spec/beancount/probes/refused/option-unknown.beancount` | accepts | |
| `spec/beancount/probes/refused/plugin-auto-accounts-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.auto_accounts":` |
| `spec/beancount/probes/refused/plugin-escaped-control.beancount` | rejects | `<load>:0: Error importing "beancount.plugins.auto_accou` |
| `spec/beancount/probes/refused/plugin-escaped-name.beancount` | accepts | |
| `spec/beancount/probes/refused/plugin-glued-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.auto_accounts":` |
| `spec/beancount/probes/refused/plugin-implicit-prices-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.implicit_prices":` |
| `spec/beancount/probes/refused/plugin-indented.beancount` | rejects | `plugin-indented.beancount:2: syntax error, unexpected PLUGIN, expecting end of file or EOL or KEY` |
| `spec/beancount/probes/refused/plugin-multiline-name.beancount` | rejects | `<load>:0: Error importing "beancount.plugins.auto_accou` |
| `spec/beancount/probes/refused/plugin-unknown-module.beancount` | rejects | `<load>:0: Error importing "no.such.module":` |
| `spec/beancount/probes/refused/price-both-ways-zero.beancount` | accepts | |
| `spec/beancount/probes/refused/sellgains-config.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.sellgains":` |
| `spec/beancount/probes/refused/sellgains-inferred-price.beancount` | rejects | `sellgains-inferred-price.beancount:22: Cannot infer price for postings with units held at cost` |
| `spec/beancount/probes/refused/sellgains-tolerance-cost.beancount` | rejects | `sellgains-tolerance-cost.beancount:23: Invalid price vs. proceeds/gains: (12.01 EUR) vs. (12 EUR); difference: (0.01 EUR)` |
| `spec/beancount/probes/refused/sellgains-tolerance-default-star.beancount` | rejects | `sellgains-tolerance-default-star.beancount:23: Invalid price vs. proceeds/gains: (12.11 EUR) vs. (12 EUR); difference: (0.11 EUR)` |
| `spec/beancount/probes/refused/sellgains-tolerance-multiplier-old-name.beancount` | rejects | `sellgains-tolerance-multiplier-old-name.beancount:6: Renamed to 'tolerance_multiplier'.` |
| `spec/beancount/probes/refused/sellgains-tolerance-multiplier.beancount` | rejects | `sellgains-tolerance-multiplier.beancount:23: Invalid price vs. proceeds/gains: (60 EUR) vs. (60.01 EUR); difference: (-0.01 EUR)` |
| `spec/beancount/probes/refused/sellgains-tolerance-options.beancount` | rejects | `sellgains-tolerance-options.beancount:27: Invalid price vs. proceeds/gains: (12.11 EUR) vs. (12 EUR); difference: (0.11 EUR)` |
| `spec/beancount/probes/refused/unique-prices-config-dict.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/refused/unique-prices-config-empty-dict.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/refused/unique-prices-config-empty-string.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/refused/unique-prices-config-list.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/refused/unique-prices-config-number.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/refused/unique-prices-config-text.beancount` | rejects | `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` |
| `spec/beancount/probes/root-names-account-options.beancount` | accepts | |
| `spec/beancount/probes/root-names-after-use.beancount` | accepts | |
| `spec/beancount/probes/root-names-backslash.beancount` | accepts | |
| `spec/beancount/probes/root-names-before-option.beancount` | rejects | `root-names-before-option.beancount:2: Invalid account name: Actifs:Banque` |
| `spec/beancount/probes/root-names-characters.beancount` | accepts | |
| `spec/beancount/probes/root-names-check-findings.beancount` | rejects | `root-names-check-findings.beancount:10: Unused Pad entry` |
| `spec/beancount/probes/root-names-english.beancount` | accepts | |
| `spec/beancount/probes/root-names-french.beancount` | accepts | |
| `spec/beancount/probes/root-names-invalid-escapes.beancount` | rejects | `root-names-invalid-escapes.beancount:2: Error for option 'name_assets': Invalid root account name: 'Ac\tifs'` |
| `spec/beancount/probes/root-names-invalid-values.beancount` | rejects | `root-names-invalid-values.beancount:2: Error for option 'name_assets': Invalid root account name: 'actifs'` |
| `spec/beancount/probes/root-names-non-ascii-initial.beancount` | accepts | |
| `spec/beancount/probes/root-names-old-name.beancount` | rejects | `root-names-old-name.beancount:7: Invalid account name: Assets:Banque` |
| `spec/beancount/probes/root-names-pad.beancount` | accepts | |
| `spec/beancount/probes/root-names-repeated-same.beancount` | accepts | |
| `spec/beancount/probes/root-names-repeated-stale.beancount` | rejects | `root-names-repeated-stale.beancount:4: Invalid account name: Actifs:Banque` |
| `spec/beancount/probes/root-names-repeated.beancount` | accepts | |
| `spec/beancount/probes/root-names-same-name.beancount` | accepts | |
| `spec/beancount/probes/root-names-swap.beancount` | accepts | |
| `spec/beancount/probes/root-names-takes-default.beancount` | accepts | |
| `spec/beancount/probes/sellgains-currencies-order.beancount` | rejects | `sellgains-currencies-order.beancount:22: Invalid price vs. proceeds/gains: (55 USD, 60 EUR, 75 JPY, 80 CAD, 65 GBP, 70 AAA, 85 BBB) vs. (); difference: (55 USD, 60 EUR, 75 JPY, 80 CAD, 65 GBP, 70 AAA, 85 BBB)` |
| `spec/beancount/probes/sellgains-currencies.beancount` | rejects | `sellgains-currencies.beancount:36: Invalid price vs. proceeds/gains: (115 EUR) vs. (114 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-forms.beancount` | rejects | `sellgains-forms.beancount:20: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-lots-none.beancount` | rejects | `sellgains-lots-none.beancount:20: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-lots.beancount` | rejects | `sellgains-lots.beancount:28: Invalid price vs. proceeds/gains: (144 EUR) vs. (143 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-negative-price.beancount` | rejects | `sellgains-negative-price.beancount:16: Negative prices are not allowed: -12 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)` |
| `spec/beancount/probes/sellgains-order.beancount` | rejects | `sellgains-order.beancount:63: Invalid account name: Foo:Bad` |
| `spec/beancount/probes/sellgains-plugins-reversed.beancount` | rejects | `sellgains-plugins-reversed.beancount:17: Duplicate entry: ...` |
| `spec/beancount/probes/sellgains-plugins.beancount` | rejects | `sellgains-plugins.beancount:13: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-proceeds.beancount` | rejects | `sellgains-proceeds.beancount:36: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-rejected.beancount` | rejects | `sellgains-rejected.beancount:15: No position matches "Posting(account='Assets:Stock', units=-5 STOCK, cost=CostSpec(number_per=Decimal('11'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=12 EUR, flag=None, meta={'filename': 'sellgains-rejected.beancount', 'lineno': 16})" against balance (10 STOCK {10 EUR, 2026-01-02})` |
| `spec/beancount/probes/sellgains-roots-after.beancount` | rejects | `sellgains-roots-after.beancount:22: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-roots-equity-takes-income.beancount` | rejects | `sellgains-roots-equity-takes-income.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (50 EUR); difference: (10 EUR)` |
| `spec/beancount/probes/sellgains-roots-expenses-takes-income.beancount` | rejects | `sellgains-roots-expenses-takes-income.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (50 EUR); difference: (10 EUR)` |
| `spec/beancount/probes/sellgains-roots-income-takes-assets.beancount` | rejects | `sellgains-roots-income-takes-assets.beancount:15: Invalid price vs. proceeds/gains: (60 EUR) vs. (50 EUR); difference: (10 EUR)` |
| `spec/beancount/probes/sellgains-roots-income-takes-expenses.beancount` | rejects | `sellgains-roots-income-takes-expenses.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (50 EUR); difference: (10 EUR)` |
| `spec/beancount/probes/sellgains-roots-income.beancount` | rejects | `sellgains-roots-income.beancount:22: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-roots-others.beancount` | rejects | `sellgains-roots-others.beancount:24: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains-roots-swap.beancount` | accepts | |
| `spec/beancount/probes/sellgains-roots-unknown.beancount` | rejects | `sellgains-roots-unknown.beancount:19: Invalid account name: Assets:Cash` |
| `spec/beancount/probes/sellgains-tolerance.beancount` | rejects | `sellgains-tolerance.beancount:22: Invalid price vs. proceeds/gains: (12.001 EUR) vs. (12 EUR); difference: (0.001 EUR)` |
| `spec/beancount/probes/sellgains-twice.beancount` | rejects | `sellgains-twice.beancount:16: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/sellgains.beancount` | rejects | `sellgains.beancount:22: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/several-files/a.beancount` | accepts | |
| `spec/beancount/probes/several-files/auto-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/auto-b.beancount` | rejects | `auto-b.beancount:1: Invalid reference to unknown account 'Income:Gift'` |
| `spec/beancount/probes/several-files/b.beancount` | rejects | `b.beancount:9: Invalid reference to unknown account 'Assets:Bank'` |
| `spec/beancount/probes/several-files/bal-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/bal-b.beancount` | rejects | `bal-b.beancount:6: Invalid reference to unknown account 'Assets:Bank'` |
| `spec/beancount/probes/several-files/bal-wrong-b.beancount` | rejects | `bal-wrong-b.beancount:6: Invalid reference to unknown account 'Assets:Bank'` |
| `spec/beancount/probes/several-files/check-closing-included.beancount` | rejects | `<check_closing>:0: Invalid reference to unknown account 'Assets:Parcel'` |
| `spec/beancount/probes/several-files/check-closing-root-off.beancount` | accepts | |
| `spec/beancount/probes/several-files/check-closing-root.beancount` | rejects | `<check_closing>:0: Balance failed for 'Assets:Parcel': expected 0 USD != accumulated 5 USD (5 too much)` |
| `spec/beancount/probes/several-files/check-commodity-a.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'DECL' in 'Assets:Y'` |
| `spec/beancount/probes/several-files/check-commodity-b.beancount` | rejects | `check-commodity-b.beancount:5: Invalid reference to unknown account 'Equity:Opening'` |
| `spec/beancount/probes/several-files/check-commodity-c.beancount` | rejects | `<check_commodity>:0: Missing Commodity directive for 'CAD' in 'Assets:A'` |
| `spec/beancount/probes/several-files/close-tree-included.beancount` | accepts | |
| `spec/beancount/probes/several-files/close-tree-root-off.beancount` | accepts | |
| `spec/beancount/probes/several-files/close-tree-root.beancount` | rejects | `close-tree-included.beancount:8: Invalid reference to inactive account 'Assets:Gallery:Prints'` |
| `spec/beancount/probes/several-files/empty.beancount` | accepts | |
| `spec/beancount/probes/several-files/fifo-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/implicit-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/implicit-b.beancount` | rejects | `implicit-b.beancount:4: Invalid reference to unknown account 'Assets:Bank'` |
| `spec/beancount/probes/several-files/include-open.beancount` | rejects | `open-b.beancount:1: Duplicate open directive for Assets:Bank` |
| `spec/beancount/probes/several-files/include-rename.beancount` | rejects | `rename-a.beancount:4: Duplicate open directive for Equity:Opening` |
| `spec/beancount/probes/several-files/leafonly-included.beancount` | accepts | |
| `spec/beancount/probes/several-files/leafonly-root-off.beancount` | accepts | |
| `spec/beancount/probes/several-files/leafonly-root.beancount` | rejects | `leafonly-included.beancount:3: Non-leaf account 'Assets:Other' has postings on it` |
| `spec/beancount/probes/several-files/leafonly-tie-a-second.beancount` | accepts | |
| `spec/beancount/probes/several-files/leafonly-tie-root.beancount` | rejects | `leafonly-tie-a-second.beancount:4: Non-leaf account 'Assets:Date' has postings on it` |
| `spec/beancount/probes/several-files/leafonly-tie-z-first.beancount` | accepts | |
| `spec/beancount/probes/several-files/lots-a.beancount` | rejects | `lots-a.beancount:14: Ambiguous matches for "-1 STOCK {}": 1 STOCK {10 EUR, 2026-01-02}, 1 STOCK {20 EUR, 2026-01-03}` |
| `spec/beancount/probes/several-files/noduplicates-a.beancount` | rejects | `noduplicates-a.beancount:14: Duplicate entry: ...` |
| `spec/beancount/probes/several-files/noduplicates-b.beancount` | rejects | `noduplicates-b.beancount:3: Invalid reference to unknown account 'Assets:A'` |
| `spec/beancount/probes/several-files/noduplicates-same-line-1.beancount` | accepts | |
| `spec/beancount/probes/several-files/noduplicates-same-line-2.beancount` | rejects | `noduplicates-same-line-2.beancount:7: Invalid reference to unknown account 'Equity:Opening'` |
| `spec/beancount/probes/several-files/open-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/open-b.beancount` | accepts | |
| `spec/beancount/probes/several-files/options-only.beancount` | accepts | |
| `spec/beancount/probes/several-files/order-open-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/order-open-b.beancount` | accepts | |
| `spec/beancount/probes/several-files/pad-a.beancount` | rejects | `pad-a.beancount:3: Unused Pad entry` |
| `spec/beancount/probes/several-files/pad-b.beancount` | rejects | `pad-b.beancount:1: Invalid reference to unknown account 'Assets:Bank'` |
| `spec/beancount/probes/several-files/refused.beancount` | rejects | `<load>:0: Error importing "beancount.plugins.leakage":` |
| `spec/beancount/probes/several-files/rename-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/renames-biens.beancount` | rejects | `renames-biens.beancount:5: Invalid reference to unknown account 'Equity:Opening'` |
| `spec/beancount/probes/several-files/root-actifs.beancount` | accepts | |
| `spec/beancount/probes/several-files/root-plain.beancount` | accepts | |
| `spec/beancount/probes/several-files/sale-b.beancount` | rejects | `sale-b.beancount:3: Failed to categorize posting 1` |
| `spec/beancount/probes/several-files/sellgains-a.beancount` | rejects | `sellgains-a.beancount:14: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/several-files/sellgains-b.beancount` | rejects | `sellgains-b.beancount:3: Invalid reference to unknown account 'Assets:Cash'` |
| `spec/beancount/probes/several-files/sellgains-c.beancount` | rejects | `sellgains-c.beancount:6: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/several-files/settings-only.beancount` | accepts | |
| `spec/beancount/probes/several-files/sum-order-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/sum-order-b.beancount` | rejects | `sum-order-b.beancount:1: Invalid reference to unknown account 'Equity:Opening'` |
| `spec/beancount/probes/several-files/unbalanced.beancount` | rejects | `unbalanced.beancount:4: Transaction does not balance: (1 EUR)` |
| `spec/beancount/probes/several-files/unique-prices-a.beancount` | accepts | |
| `spec/beancount/probes/several-files/unique-prices-b.beancount` | accepts | |
| `spec/beancount/probes/several-files/unique-prices-c.beancount` | accepts | |
| `spec/beancount/probes/several-files/unique-prices-d.beancount` | accepts | |
| `spec/beancount/probes/several-files/uses-actifs.beancount` | rejects | `uses-actifs.beancount:2: Invalid account name: Actifs:Bank` |
| `spec/beancount/probes/several-files/uses-assets.beancount` | rejects | `uses-assets.beancount:3: Invalid reference to unknown account 'Equity:Opening'` |
| `spec/beancount/probes/source-lines.beancount` | accepts | |
| `spec/beancount/probes/stray-indent-after-cut-short.beancount` | rejects | `stray-indent-after-cut-short.beancount:8: syntax error, unexpected EOL, expecting ACCOUNT` |
| `spec/beancount/probes/stray-indent-after-error.beancount` | rejects | `stray-indent-after-error.beancount:8: syntax error, unexpected ACCOUNT, expecting end of file or EOL or KEY` |
| `spec/beancount/probes/stray-indent-after-semantic-error.beancount` | rejects | `stray-indent-after-semantic-error.beancount:7: Too many strings on transaction description: ['a', 'b', 'c']` |
| `spec/beancount/probes/stray-indent-lexical-errors.beancount` | rejects | `stray-indent-lexical-errors.beancount:8: syntax error, unexpected INDENT` |
| `spec/beancount/probes/stray-indent-silent-expression.beancount` | rejects | `stray-indent-silent-expression.beancount:9: syntax error, unexpected INDENT` |
| `spec/beancount/probes/syntax-eof-no-newline-spaces.beancount` | rejects | `syntax-eof-no-newline-spaces.beancount:7: syntax error, unexpected end of file, expecting STRING` |
| `spec/beancount/probes/syntax-eof-no-newline.beancount` | rejects | `syntax-eof-no-newline.beancount:7: syntax error, unexpected end of file, expecting STRING` |
| `spec/beancount/probes/syntax-eol-balance.beancount` | rejects | `syntax-eol-balance.beancount:5: syntax error, unexpected EOL, expecting PLUS or MINUS or LPAREN or NUMBER` |
| `spec/beancount/probes/syntax-eol-blank-next.beancount` | rejects | `syntax-eol-blank-next.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-comment-at-eof.beancount` | rejects | `syntax-eol-comment-at-eof.beancount:7: syntax error, unexpected end of file, expecting STRING` |
| `spec/beancount/probes/syntax-eol-comment-next.beancount` | rejects | `syntax-eol-comment-next.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-crlf.beancount` | rejects | `syntax-eol-crlf.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-event.beancount` | rejects | `syntax-eol-event.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-last-blank-lines.beancount` | rejects | `syntax-eol-last-blank-lines.beancount:8: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-last-line.beancount` | rejects | `syntax-eol-last-line.beancount:8: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-note.beancount` | rejects | `syntax-eol-note.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-open.beancount` | rejects | `syntax-eol-open.beancount:5: syntax error, unexpected EOL, expecting ACCOUNT` |
| `spec/beancount/probes/syntax-eol-option-alone.beancount` | rejects | `syntax-eol-option-alone.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-plugin-alone.beancount` | rejects | `syntax-eol-plugin-alone.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-then-indented-line.beancount` | rejects | `syntax-eol-then-indented-line.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-eol-then-margin-line.beancount` | rejects | `syntax-eol-then-margin-line.beancount:6: syntax error, unexpected EOL, expecting ACCOUNT` |
| `spec/beancount/probes/syntax-eol-trailing-comment.beancount` | rejects | `syntax-eol-trailing-comment.beancount:5: syntax error, unexpected EOL, expecting STRING` |
| `spec/beancount/probes/syntax-other-token-same-line.beancount` | rejects | `syntax-other-token-same-line.beancount:4: syntax error, unexpected NUMBER, expecting STRING` |
| `spec/beancount/probes/syntax-third-string-hash-in-string.beancount` | rejects | `syntax-third-string-hash-in-string.beancount:6: Too many strings on transaction description: ['a #1', 'b', 'c']` |
| `spec/beancount/probes/unique-prices-blamed-order.beancount` | rejects | `unique-prices-blamed-order.beancount:9: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-blamed.beancount` | rejects | `unique-prices-blamed.beancount:7: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-groups.beancount` | rejects | `unique-prices-groups.beancount:24: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-implicit-off.beancount` | accepts | |
| `spec/beancount/probes/unique-prices-implicit-reversed.beancount` | rejects | `unique-prices-implicit-reversed.beancount:9: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-implicit-sandwich.beancount` | rejects | `unique-prices-implicit-sandwich.beancount:10: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-implicit-twice.beancount` | rejects | `unique-prices-implicit-twice.beancount:9: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-implicit.beancount` | accepts | |
| `spec/beancount/probes/unique-prices-metadata.beancount` | rejects | `unique-prices-metadata.beancount:4: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-order-written.beancount` | rejects | `unique-prices-order-written.beancount:5: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-order.beancount` | rejects | `unique-prices-order.beancount:62: You may not have more than one auto-posting per currency` |
| `spec/beancount/probes/unique-prices-pairs.beancount` | accepts | |
| `spec/beancount/probes/unique-prices-parse.beancount` | rejects | `unique-prices-parse.beancount:5: Invalid token: 'this'` |
| `spec/beancount/probes/unique-prices-places-short.beancount` | rejects | `unique-prices-places-short.beancount:26: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-places.beancount` | rejects | `unique-prices-places.beancount:25: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-plugins-first.beancount` | rejects | `unique-prices-plugins-first.beancount:30: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-plugins-last.beancount` | rejects | `unique-prices-plugins-last.beancount:17: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)` |
| `spec/beancount/probes/unique-prices-plugins-middle.beancount` | rejects | `unique-prices-plugins-middle.beancount:26: Duplicate entry: ...` |
| `spec/beancount/probes/unique-prices-three.beancount` | rejects | `unique-prices-three.beancount:4: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-twice.beancount` | rejects | `unique-prices-twice.beancount:5: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices-value.beancount` | rejects | `unique-prices-value.beancount:8: Disagreeing price entries` |
| `spec/beancount/probes/unique-prices.beancount` | rejects | `unique-prices.beancount:5: Disagreeing price entries` |
