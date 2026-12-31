# Lots and booking

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-10-21; the probes on several commodities
and currencies, short positions, selling after selling out, tied lots and costs without a currency, 2026-12-23; selling everything and units left out, 2026-12-24; sales of undated lots, 2026-12-30.

## Rule

Cost of a lot. `{100 EUR}` is a cost per unit, `{{300.00 EUR}}` a total (divided by the units, and
written plainly, 28 digits when inexact: `3 XRP {{10 EUR}}` is `3.333333333333333333333333333`),
and `{100 # 5 EUR}` a per-unit part plus a total part divided by the units (100 + 5/4 = `101.25`).
A new lot takes the transaction's date unless the cost specifies a date (`{1.50 EUR, 2025-12-31, "lbl"}`)
or the units are left out (see below). A lot may carry a label. A `;` inside the label is part of it.
The weight of the posting is its units times the cost per unit.

The digits of a row which reduces a lot (`probes/booking-whole-lot-digits.beancount`). Each lot is
written with the digits of the smaller of what it holds and what is left to sell, and with the
**lot's** where the two are equal: `-2.0` of a lot of `2.00` is `-2.00`, and `-2.00` of a lot of `2`
is `-2`. The sign is the posting's, also where it is matched with a lot of its own sign, and the lot then takes the digits of the row. What is left to sell, and what a lot holds after a sale, keep the finer digits of what they
come from: after `-2.0` of `5.00`, a sale of `-3` takes `-3.00`. So under every method which matches
lots; NONE matches none and writes the posting. What is worked out from the rows follows them, and so
does the tolerance of the balance (balancing.md). The amounts left out are still rounded by the places
of the amounts **as written**, not those of the rows.

The digits of a lot's cost (`probes/booking-lot-cost-digits.beancount`). Costs equal in value are
one lot, also written `7.00` and `7.0000`, and the lot shows the cost with the digits of the **last
posting applied to it**, in the order written, whether they are more or fewer. A reduction counts
too, with the digits of its row, which are those the lot had before the transaction: what it writes
itself (`{7.0000}` of a lot held at `7.00`) is not taken. A cost worked out (`{EUR}`) takes its
place in that order like a written one. A NONE account matches nothing, and its rows keep what they
write.

Adding and reducing. A posting with positive units and a cost adds a lot to its account. A
negative one reduces matching lots; the cost spec (`{}`, `{20 EUR}`, `{2026-01-02}`, `{"second"}`)
selects among the lots the account holds in that commodity, and the account's booking method
decides what happens when several lots match. A reduction spanning lots gives one row per lot (in
the order consumed), all with the line of the posting written; a price may follow (`{} @ 20 EUR`).
Each row shows the lot's cost, date and label.

A negative posting with a cost, in an account that holds none of that commodity (or only others),
adds a negative lot instead of failing; a positive posting with a matching cost then reduces it
(and shows the first lot's date). Buying back a short position works like a sale with the signs
reversed: the same selectors and booking methods, over one lot or several, and "not enough lots"
only when more is bought back than is held short.

Selling out, then going on. A posting is a reduction only while units of the opposite sign are
left when its turn comes. Once the earlier postings have sold everything out, a further sale
adds a short lot (and once a short position is bought back, a further purchase adds a lot),
also with `{}` or `{EUR}`, whose cost then balances the transaction (inferred-cost-and-price.md),
and a price for it under `implicit_prices` has the digits it was written with. "Its turn" is:

- The order is that of the currency group: the order written, also for a posting whose currency
  is inferred (`{}`). An extra sale written above the sale that empties the lot finds the lot
  still held, and matches nothing.
- Only the postings of its own currency group count. Sold out in euros, a sale in dollars in
  the same transaction still finds the lot held, and matches nothing. In the same way one group
  does not reduce what another has just bought.
- While another lot of the same sign is left, the posting is still a reduction and fails when
  none matches.

Everything. STRICT and STRICT_WITH_SIZE take all matching lots if the signed sum of the lots'
units equals the opposite of the sale's units. Start with zero and add in acquisition order,
rounding each sum to 28 significant digits, half to even. Compare for equality, without a tolerance;
do not start the sum with the sale. Each row takes the lot's full units as held. This works for
undated lots and for buying back shorts too. See [Full sales at the precision limit](#full-sales-at-the-precision-limit).

FIFO, LIFO and HIFO instead take what is left of the request as they visit each lot. `-2.0` of
`1.01` and `1.02` held is ambiguous under STRICT, and under FIFO takes `1.01` and `0.99`. So it is
also in a transaction that does not balance. Asking for everything does not bypass date ordering
under FIFO or LIFO.

Refused lots come first within a currency group. A sale that asks for more than it matches, or
matches no lot, is the error of its transaction, at its header line, also when a later posting of
the commodity leaves a cost to work out, and whether or not the units asked for add up to all
that is held (`probes/booking-sells-everything-errors.beancount`). Each group is matched and then
worked out before the next, so a number missing or a negative cost in an earlier group comes
before too few lots in a later one (`probes/booking-open-costs-errors.beancount`).

Matching decides what a posting does, not the units held: an account with lots of both signs has
some to reduce for a sale and for a purchase, a posting that names a lot of its own sign is
matched with it, and one of no units reduces none (`probes/booking-roles.beancount`). Numbers
the journal leaves out are its error also then, `Too many missing numbers`, and leave out one
transaction. The currencies an elided posting stands for are those of the other postings, in
the order of the groups (`probes/booking-roles-errors.beancount`).

A lot of no units is gone: bought and sold out in one transaction, it is not there for a later
sale to find. A zero of something held without a cost stays, and a later sale of that commodity
at a cost still finds nothing to reduce (`probes/booking-open-costs.beancount`).

Units left out. `BBB {2 USD}` against `-6 USD` adds 3 BBB, with the cost as written. The posting
never reduces a lot. Units that come out negative form a negative lot even beside a positive lot,
and a later `{}` sale can match both. If the cost has no date, the added lot has no date. A later
reduction of that lot keeps the date blank. A date selector, including the date of the transaction
that added the lot, never matches it. A cost selector or `{}` can match it. See
[Sales of undated lots](#sales-of-undated-lots) for method-specific results.
A cost with a number and no currency (`BBB {5}`) is in the currency it balances in.
`3 {2 USD}`, with no commodity, takes that of its account (below).

Their digits (`probes/booking-units-rounded.beancount`). The units are what the other postings of
the currency group weigh, with its sign changed, divided by the cost or price of each, to 28
digits; then rounded half to even to the fewest places among the units written for that commodity
in the transaction, integers aside, and left in full when none has places. A price works the same
way. The lot holds, and the balance weighs, the rounded units. When the others weigh nothing
there is no row. When the units only round to zero there is one (`0.0`, `-0.0`), and at a cost it
is also an error on its line, `Amount is zero`.

The cost currency. A posting matches only lots whose cost is in the currency of the group it
balances in: the cost's or price's currency, else the one the rest of the transaction leaves for
it. So `{}`, `{DATE}` and `{"label"}` pick the euro lots when euros balance the posting, also
under STRICT when the account holds dollar lots of the same commodity, and a purchase in dollars
in the same transaction does not get in the way of a sale of euro lots. Too few lots in that
currency is "not enough lots", and none is "no matching lot". When nothing says which currency
is meant, the posting cannot be categorised (`cannot-infer-currency` on its line). When only the
commodity could, because the other postings are in it, the reference finds no position and
ledgermill says `several-cost-currencies-match` on the transaction's line.

A price which names no currency (`@ 20`, `@`), where nothing else in the transaction leaves one,
takes the same: the currency the account's lots cost. Cash held says nothing, nor do units held,
nor lots at two currencies (`probes/booking-price-without-currency.beancount`).

A posting with a cost or a price and neither units nor currency (`{}`, `@ EUR` alone) is no elided
posting. It takes the commodity of its account, the one held before the transaction, and where the
account holds none or several it is `cannot infer currency`; a position of no units is not held. So
it is for units with a cost or price and no commodity (`7 {}`, `0 {EUR}`). The refusal is said after a
second elided posting and before anything is booked (`probes/booking-commodity-nothing-says.beancount`).
Of several such postings the one blamed is found currency group by currency group, the groups in the
order of the first posting which names their currency, and in a group the postings which name it before
those whose group was inferred: so not always the one written first
(`probes/booking-commodity-blamed.beancount`). Where there is one commodity the posting is
booked and judged as if it wrote it (`probes/booking-commodity-from-account.beancount`). A total price on written zero units is a price of
zero (`probes/booking-zero-units-total-price.beancount`). A sum of weights takes each lot a posting
reduces on its own, which shows at the 28th digit (`probes/booking-exact-figures.beancount`).

A total price on units left out is
rejected at its posting, `cannot-infer-units`, as the file is read: before every booking error. The
posting is then booked without the price. Where the posting also lacks its total (`BBB @@ USD`) the
reference reports this and then the missing numbers; ledgermill reports only the second. A total written below zero is also `negative-price`,
reported first (`probes/booking-negative-total-units-left-out.beancount`). The postings are listed by currency group,
in the order booking took the groups, also when the first posting of a group has no row
(`probes/booking-group-order.beancount`).

An account can hold lots of both signs (two currencies, or a purchase and a short sale in one
transaction). FIFO, LIFO and HIFO consume only those opposite in sign to the posting; when too
few of those match, that is "not enough lots".

Booking method, in order: the quoted word on the account's `open` directive, else
`option "booking_method"`, else STRICT.

- STRICT: one matching lot is used, also for a partial sale; several matching lots are an error.
- STRICT_WITH_SIZE: as STRICT, but when several match and one lot's size equals the sale, that
  lot is used.
- FIFO, LIFO, HIFO: lots are consumed oldest first (by date), newest first, or dearest first.
- NONE: no matching; a sale with a cost is another lot, a sale without one has no lot. Units are
  still added to a lot of the same cost, date and label, and a lot that comes to zero is gone: it
  gives no currency to a later posting which names none (`probes/booking-none-cancelled.beancount`).
- AVERAGE: refused (refused.md).

Tied lots. An account keeps its lots in the order they were added, which is the order booked:
by transaction date, then file order, then posting order. Lots a method ranks equal are taken
in that order: lots of one date under FIFO and also under LIFO (which does not reverse them),
lots of one cost under HIFO whatever their dates and labels. STRICT_WITH_SIZE takes the oldest
lot of the size, and of one date the first added. A lot which is added to while still held keeps
its place; one sold out and bought again goes last. So it is within one transaction: reductions are
matched with what was held before it, but the lots kept afterwards are those left when the postings
are applied **one after the other as written**. A lot bought into and then sold from stays where it
was, and only one which reaches zero on the way comes back last
(`probes/booking-lots-keep-their-places.beancount`). A sale of everything that matches gives its
rows in the same order the method takes them (STRICT and STRICT_WITH_SIZE: the order added).

An ambiguous reduction is rejected by bean-check at the posting's transaction, which bean-query
then leaves out of its results. ledgermill reports `booking-error` (`details.reason:
ambiguous-lot-match`) and does not return the transaction. The lot matching itself is done by
the booking crate (through `lima.rs`); the figures are ours.

One account, several commodities. A sale changes only the lots of its own commodity, also when
FIFO, LIFO or HIFO find several lots and some stay. Later sales, in the same transaction or
after, find every other lot as it was, and a commodity not held can still be sold short in the
same transaction, after a sale over several lots.

Several currencies in one transaction. Booking takes the postings one currency at a time (the
cost or price currency, else that of the units), in the order of the first posting that writes
each currency; `{EUR}` or `{1 EUR}` writes it. A posting whose currency the account has to
supply (`{}`) does not count, unless no posting writes that currency: then the first one supplied
does. So `{}` above `{5 USD}` and a payment in euros books the dollars first. A posting with
neither units nor currency does not count either; one with a currency and no amount (`Cash  USD`)
writes that currency, also when its amount is zero and it has no row
(`probes/booking-open-costs.beancount`). Every posting is given its currency before anything is booked, also before
a second elided posting is objected to. The order decides what a later posting finds and which
error comes first. bean-check prints an error for each currency that fails; ledgermill gives one
finding per transaction, the first. The answer is the same on every load.

## Probe

`probes/lots-costs.beancount`, `probes/lots-negative-without-lot.beancount`, `probes/booking-default-is-strict.beancount`, `probes/booking-strict-ambiguous.beancount`, `probes/booking-strict-single-lot.beancount`, `probes/booking-strict-with-size.beancount`, `probes/booking-fifo.beancount`, `probes/booking-lifo.beancount`, `probes/booking-hifo.beancount`, `probes/booking-none.beancount`, `probes/booking-option.beancount`, `probes/booking-selectors.beancount`, `probes/booking-lifo-several-lots-twice.beancount`, `probes/booking-fifo-then-another-commodity.beancount`, `probes/booking-hifo-then-another-commodity-at-cost.beancount`, `probes/booking-fifo-several-lots-then-short-sale.beancount`, `probes/booking-currency-groups-fifo-lots.beancount`, `probes/booking-currency-groups-errors.beancount`, `probes/booking-fifo-short-lots.beancount`, `probes/booking-lifo-short-lots.beancount`, `probes/booking-hifo-short-lots.beancount`, `probes/booking-sold-out-then-more.beancount`, `probes/booking-short-lots-not-enough.beancount`, `probes/booking-sold-out-lot-left.beancount`, `probes/booking-sold-out-other-currency.beancount`, `probes/booking-bought-back-other-currency.beancount`, `probes/booking-sold-short-before-selling-out.beancount`, `probes/booking-empty-cost-written-first.beancount`, `probes/booking-sold-out-open-cost-and-gain.beancount`, `probes/booking-lots-of-both-signs.beancount`, `probes/booking-tied-lots.beancount`, `probes/booking-cost-without-currency.beancount`, `probes/booking-cost-without-currency-errors.beancount`, `probes/booking-sells-everything.beancount`, `probes/booking-sells-everything-errors.beancount`, `probes/booking-units-left-out.beancount`, `probes/booking-units-left-out-errors.beancount`, `probes/booking-units-left-out-undated.beancount`, `probes/booking-roles.beancount`, `probes/booking-roles-errors.beancount`, `probes/booking-open-costs.beancount`, `probes/booking-open-costs-errors.beancount`, `probes/booking-sold-out-two-open-costs.beancount`, `probes/booking-lots-keep-their-places.beancount`, `probes/booking-whole-lot-digits.beancount`, `probes/booking-lot-cost-digits.beancount`, `probes/booking-tolerance-without-currency.beancount`, `probes/booking-commodity-blamed.beancount`, `probes/booking-residual-in-posting-order.beancount`, `probes/booking-commodity-from-account.beancount`, `probes/booking-commodity-nothing-says.beancount`, `probes/booking-negative-total-units-left-out.beancount`, `probes/booking-none-cancelled.beancount`, `probes/booking-zero-units-total-price.beancount`, `probes/booking-group-order.beancount`, `probes/booking-refusals-after-errors.beancount`, `probes/booking-price-without-currency.beancount`, `probes/booking-units-rounded.beancount`, `probes/booking-large-figures.beancount`, `probes/booking-exact-figures.beancount`

Command:

```sh
spec/beancount/show.sh spec/beancount/probes/lots-costs.beancount
spec/beancount/show.sh spec/beancount/probes/lots-negative-without-lot.beancount
spec/beancount/show.sh spec/beancount/probes/booking-default-is-strict.beancount
spec/beancount/show.sh spec/beancount/probes/booking-strict-ambiguous.beancount
spec/beancount/show.sh spec/beancount/probes/booking-strict-single-lot.beancount
spec/beancount/show.sh spec/beancount/probes/booking-strict-with-size.beancount
spec/beancount/show.sh spec/beancount/probes/booking-fifo.beancount
spec/beancount/show.sh spec/beancount/probes/booking-lifo.beancount
spec/beancount/show.sh spec/beancount/probes/booking-hifo.beancount
spec/beancount/show.sh spec/beancount/probes/booking-none.beancount
spec/beancount/show.sh spec/beancount/probes/booking-option.beancount
spec/beancount/show.sh spec/beancount/probes/booking-selectors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-lifo-several-lots-twice.beancount
spec/beancount/show.sh spec/beancount/probes/booking-fifo-then-another-commodity.beancount
spec/beancount/show.sh spec/beancount/probes/booking-hifo-then-another-commodity-at-cost.beancount
spec/beancount/show.sh spec/beancount/probes/booking-fifo-several-lots-then-short-sale.beancount
spec/beancount/show.sh spec/beancount/probes/booking-currency-groups-fifo-lots.beancount
spec/beancount/run-ref.sh bean-check spec/beancount/probes/booking-currency-groups-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-fifo-short-lots.beancount
spec/beancount/show.sh spec/beancount/probes/booking-lifo-short-lots.beancount
spec/beancount/show.sh spec/beancount/probes/booking-hifo-short-lots.beancount
spec/beancount/show.sh spec/beancount/probes/booking-sold-out-then-more.beancount
for f in short-lots-not-enough sold-out-lot-left sold-out-other-currency bought-back-other-currency \
  sold-short-before-selling-out empty-cost-written-first sold-out-open-cost-and-gain lots-of-both-signs; do
  spec/beancount/run-ref.sh bean-check spec/beancount/probes/booking-$f.beancount
done
spec/beancount/show.sh spec/beancount/probes/booking-tied-lots.beancount
spec/beancount/show.sh spec/beancount/probes/booking-cost-without-currency.beancount
spec/beancount/run-ref.sh bean-check spec/beancount/probes/booking-cost-without-currency-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-sells-everything.beancount
spec/beancount/show.sh spec/beancount/probes/booking-sells-everything-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-units-left-out.beancount
spec/beancount/show.sh spec/beancount/probes/booking-units-left-out-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-roles.beancount
spec/beancount/show.sh spec/beancount/probes/booking-roles-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-open-costs.beancount
spec/beancount/show.sh spec/beancount/probes/booking-open-costs-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-sold-out-two-open-costs.beancount
spec/beancount/show.sh spec/beancount/probes/booking-lots-keep-their-places.beancount
spec/beancount/show.sh spec/beancount/probes/booking-whole-lot-digits.beancount
spec/beancount/show.sh spec/beancount/probes/booking-lot-cost-digits.beancount
spec/beancount/show.sh spec/beancount/probes/booking-tolerance-without-currency.beancount
spec/beancount/show.sh spec/beancount/probes/booking-commodity-blamed.beancount
spec/beancount/show.sh spec/beancount/probes/booking-residual-in-posting-order.beancount
spec/beancount/show.sh spec/beancount/probes/booking-commodity-from-account.beancount
spec/beancount/show.sh spec/beancount/probes/booking-commodity-nothing-says.beancount
spec/beancount/show.sh spec/beancount/probes/booking-negative-total-units-left-out.beancount
spec/beancount/show.sh spec/beancount/probes/booking-none-cancelled.beancount
spec/beancount/show.sh spec/beancount/probes/booking-zero-units-total-price.beancount
spec/beancount/show.sh spec/beancount/probes/booking-group-order.beancount
spec/beancount/show.sh spec/beancount/probes/booking-refusals-after-errors.beancount
spec/beancount/show.sh spec/beancount/probes/booking-price-without-currency.beancount
spec/beancount/show.sh spec/beancount/probes/booking-units-rounded.beancount
spec/beancount/show.sh spec/beancount/probes/booking-large-figures.beancount
spec/beancount/show.sh spec/beancount/probes/booking-exact-figures.beancount
```

`show.sh` prints one row per posting: `id` (the first 6 characters of its transaction's id), account, posting flag, number, currency, cost number, cost currency, cost date, cost label, price number, price currency, line (here without the file name). A transaction row is `id,type,line,date,flag,payee,narration`. `bean-check:` is the first line it printed, if any.

## Output

lots-costs:

```text
bean-check: (no output, exit 0)
c6387f,Assets:S,,2,BTC,100,EUR,2026-01-02,,,,5
c6387f,Assets:Bank,,-200,EUR,,,,,,,6
fe6950,Assets:S,,3,ETH,100.00,EUR,2026-01-03,,,,8
fe6950,Assets:Bank,,-300.00,EUR,,,,,,,9
f854e6,Assets:S,,3,XRP,3.333333333333333333333333333,EUR,2026-01-04,,,,11
f854e6,Assets:Bank,,-9.999999999999999999999999999,EUR,,,,,,,12
ab3aab,Assets:S,,4,SOL,101.25,EUR,2026-01-05,,,,14
ab3aab,Assets:Bank,,-405.00,EUR,,,,,,,15
fe07a0,Assets:S,,1,ADA,1.50,EUR,2025-12-31,lbl,,,17
fe07a0,Assets:Bank,,-1.50,EUR,,,,,,,18
526bac,Assets:S,,1,DOT,2,EUR,2026-01-07,a;b,,,20
526bac,Assets:Bank,,-2,EUR,,,,,,,21
```

lots-negative-without-lot:

```text
bean-check: (no output, exit 0)
35c7bc,Assets:A,,-10,EUR,2,BTC,2026-01-02,,,,5
35c7bc,Assets:S,,20,BTC,,,,,,,6
a5b2a5,Assets:S,,-5,EUR,4,BTC,2026-01-03,,,,8
a5b2a5,Assets:S,,20,BTC,,,,,,,9
c75310,Assets:A,,4,EUR,2,BTC,2026-01-02,,,,11
c75310,Assets:S,,-8,BTC,,,,,,,12
```

booking-default-is-strict:

```text
bean-check: booking-default-is-strict.beancount:9: Ambiguous matches for "-1 BTC {}": 1 BTC {10 EUR, 2026-01-02}, 1 BTC {20 EUR, 2026-01-02}
d0df1b,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
d0df1b,Assets:Stock,,1,BTC,20,EUR,2026-01-02,,,,7
d0df1b,Assets:Bank,,-30,EUR,,,,,,,8
```

booking-strict-ambiguous:

```text
bean-check: booking-strict-ambiguous.beancount:9: Ambiguous matches for "-1 BTC {}": 1 BTC {10 EUR, 2026-01-02}, 1 BTC {20 EUR, 2026-01-02}
9b6afd,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
9b6afd,Assets:Stock,,1,BTC,20,EUR,2026-01-02,,,,7
9b6afd,Assets:Bank,,-30,EUR,,,,,,,8
```

booking-strict-single-lot:

```text
bean-check: (no output, exit 0)
556032,Assets:Stock,,2,BTC,10,EUR,2026-01-02,,,,6
556032,Assets:Bank,,-20,EUR,,,,,,,7
4399df,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,9
4399df,Assets:Bank,,15,EUR,,,,,,,10
4399df,Income:Gain,,-5,EUR,,,,,,,11
d25f52,Assets:Stock,,1,BTC,20,EUR,2026-01-11,,,,13
d25f52,Assets:Bank,,-20,EUR,,,,,,,14
318a55,Assets:Stock,,-1,BTC,20,EUR,2026-01-11,,,,16
318a55,Assets:Bank,,25,EUR,,,,,,,17
318a55,Income:Gain,,-5,EUR,,,,,,,18
7c5e47,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,20
7c5e47,Assets:Bank,,25,EUR,,,,,,,21
7c5e47,Income:Gain,,-15,EUR,,,,,,,22
```

booking-strict-with-size:

```text
bean-check: (no output, exit 0)
29f2c3,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
29f2c3,Assets:Bank,,-10,EUR,,,,,,,7
9a4c1b,Assets:Stock,,2,BTC,20,EUR,2026-01-03,,,,9
9a4c1b,Assets:Bank,,-40,EUR,,,,,,,10
7ca7a9,Assets:Stock,,-2,BTC,20,EUR,2026-01-03,,,,12
7ca7a9,Assets:Bank,,50,EUR,,,,,,,13
7ca7a9,Income:Gain,,-10,EUR,,,,,,,14
```

booking-fifo:

```text
bean-check: (no output, exit 0)
f08dcb,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
f08dcb,Assets:Bank,,-10,EUR,,,,,,,7
40682d,Assets:Stock,,1,BTC,30,EUR,2026-01-03,,,,9
40682d,Assets:Bank,,-30,EUR,,,,,,,10
3a5c8a,Assets:Stock,,1,BTC,20,EUR,2026-01-04,,,,12
3a5c8a,Assets:Bank,,-20,EUR,,,,,,,13
e466b0,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,15
e466b0,Assets:Stock,,-1,BTC,30,EUR,2026-01-03,,,,15
e466b0,Assets:Bank,,100,EUR,,,,,,,16
e466b0,Income:Gain,,-60,EUR,,,,,,,17
f77fa4,Assets:Stock,,-1,BTC,20,EUR,2026-01-04,,,,19
f77fa4,Assets:Bank,,25,EUR,,,,,,,20
f77fa4,Income:Gain,,-5,EUR,,,,,,,21
```

booking-lifo:

```text
bean-check: (no output, exit 0)
400713,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
400713,Assets:Bank,,-10,EUR,,,,,,,7
18df1d,Assets:Stock,,1,BTC,30,EUR,2026-01-03,,,,9
18df1d,Assets:Bank,,-30,EUR,,,,,,,10
94e09f,Assets:Stock,,1,BTC,20,EUR,2026-01-04,,,,12
94e09f,Assets:Bank,,-20,EUR,,,,,,,13
33de73,Assets:Stock,,-1,BTC,20,EUR,2026-01-04,,,,15
33de73,Assets:Stock,,-1,BTC,30,EUR,2026-01-03,,,,15
33de73,Assets:Bank,,100,EUR,,,,,,,16
33de73,Income:Gain,,-50,EUR,,,,,,,17
d3fc8e,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,19
d3fc8e,Assets:Bank,,25,EUR,,,,,,,20
d3fc8e,Income:Gain,,-15,EUR,,,,,,,21
```

booking-hifo:

```text
bean-check: (no output, exit 0)
d806f6,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
d806f6,Assets:Bank,,-10,EUR,,,,,,,7
4bf2fd,Assets:Stock,,1,BTC,30,EUR,2026-01-03,,,,9
4bf2fd,Assets:Bank,,-30,EUR,,,,,,,10
0f1cc5,Assets:Stock,,1,BTC,20,EUR,2026-01-04,,,,12
0f1cc5,Assets:Bank,,-20,EUR,,,,,,,13
df7cfb,Assets:Stock,,-1,BTC,30,EUR,2026-01-03,,,,15
df7cfb,Assets:Stock,,-1,BTC,20,EUR,2026-01-04,,,,15
df7cfb,Assets:Bank,,100,EUR,,,,,,,16
df7cfb,Income:Gain,,-50,EUR,,,,,,,17
21fee1,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,,,,19
21fee1,Assets:Bank,,25,EUR,,,,,,,20
21fee1,Income:Gain,,-15,EUR,,,,,,,21
```

booking-none:

```text
bean-check: (no output, exit 0)
7e0ac6,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,6
7e0ac6,Assets:Bank,,-10,EUR,,,,,,,7
cb71d5,Assets:Stock,,1,BTC,30,EUR,2026-01-03,,,,9
cb71d5,Assets:Bank,,-30,EUR,,,,,,,10
3275fe,Assets:Stock,,-1,BTC,15,EUR,2026-01-10,,,,12
3275fe,Assets:Bank,,15,EUR,,,,,,,13
9b6ef9,Assets:Stock,,-1,BTC,,,,,20,EUR,15
9b6ef9,Assets:Bank,,20,EUR,,,,,,,16
```

booking-option:

```text
bean-check: (no output, exit 0)
4eccc1,Assets:Stock,,1,BTC,10,EUR,2026-01-02,,,,8
4eccc1,Assets:Other,,1,BTC,10,EUR,2026-01-02,,,,9
4eccc1,Assets:Bank,,-20,EUR,,,,,,,10
9df09f,Assets:Stock,,1,BTC,30,EUR,2026-01-03,,,,12
9df09f,Assets:Other,,1,BTC,30,EUR,2026-01-03,,,,13
9df09f,Assets:Bank,,-60,EUR,,,,,,,14
7b9f8d,Assets:Stock,,-1,BTC,30,EUR,2026-01-03,,,,16
7b9f8d,Assets:Bank,,35,EUR,,,,,,,17
7b9f8d,Income:Gain,,-5,EUR,,,,,,,18
0a40d7,Assets:Other,,-1,BTC,10,EUR,2026-01-02,,,,20
0a40d7,Assets:Bank,,35,EUR,,,,,,,21
0a40d7,Income:Gain,,-25,EUR,,,,,,,22
```

booking-selectors:

```text
bean-check: (no output, exit 0)
99b69f,Assets:Stock,,1,BTC,10,EUR,2026-01-02,first,,,6
99b69f,Assets:Bank,,-10,EUR,,,,,,,7
bf732f,Assets:Stock,,1,BTC,10,EUR,2026-01-03,second,,,9
bf732f,Assets:Bank,,-10,EUR,,,,,,,10
286e5f,Assets:Stock,,1,BTC,12,EUR,2026-01-04,,,,12
286e5f,Assets:Bank,,-12,EUR,,,,,,,13
c3a12c,Assets:Stock,,-1,BTC,10,EUR,2026-01-03,second,,,15
c3a12c,Assets:Bank,,15,EUR,,,,,,,16
c3a12c,Income:Gain,,-5,EUR,,,,,,,17
9509e3,Assets:Stock,,-1,BTC,12,EUR,2026-01-04,,,,19
9509e3,Assets:Bank,,15,EUR,,,,,,,20
9509e3,Income:Gain,,-3,EUR,,,,,,,21
c658b0,Assets:Stock,,-1,BTC,10,EUR,2026-01-02,first,20,EUR,23
c658b0,Assets:Bank,,20,EUR,,,,,,,24
c658b0,Income:Gain,,-10,EUR,,,,,,,25
```

booking-lifo-several-lots-twice:

```text
bean-check: (no output, exit 0)
c8bd96,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,6
c8bd96,Assets:Stock,,5,BBB,7,EUR,2026-01-02,,,,7
c8bd96,Assets:Bank,,-45,EUR,,,,,,,8
8478e9,Assets:Stock,,10,AAA,2,EUR,2026-01-03,,,,10
8478e9,Assets:Bank,,-20,EUR,,,,,,,11
5c7d02,Assets:Stock,,-10,AAA,2,EUR,2026-01-03,,3,EUR,13
5c7d02,Assets:Stock,,-2,AAA,1,EUR,2026-01-02,,3,EUR,13
5c7d02,Assets:Bank,,36,EUR,,,,,,,14
5c7d02,Income:Gain,,-14,EUR,,,,,,,15
695bdd,Assets:Stock,,-4,AAA,1,EUR,2026-01-02,,3,EUR,17
695bdd,Assets:Bank,,12,EUR,,,,,,,18
695bdd,Income:Gain,,-8,EUR,,,,,,,19
0a80ae,Assets:Stock,,-5,BBB,7,EUR,2026-01-02,,9,EUR,21
0a80ae,Assets:Bank,,45,EUR,,,,,,,22
0a80ae,Income:Gain,,-10,EUR,,,,,,,23
```

booking-fifo-then-another-commodity:

```text
bean-check: (no output, exit 0)
bba4f7,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,6
bba4f7,Assets:Stock,,10,BBB,7,EUR,2026-01-02,,,,7
bba4f7,Assets:Bank,,-80,EUR,,,,,,,8
82f512,Assets:Stock,,10,AAA,2,EUR,2026-01-03,,,,10
82f512,Assets:Bank,,-20,EUR,,,,,,,11
91f8ff,Assets:Stock,,-4,AAA,1,EUR,2026-01-02,,3,EUR,13
91f8ff,Assets:Bank,,12,EUR,,,,,,,14
91f8ff,Income:Gain,,-8,EUR,,,,,,,15
68f6a4,Assets:Stock,,-4,BBB,7,EUR,2026-01-02,,9,EUR,17
68f6a4,Assets:Bank,,36,EUR,,,,,,,18
68f6a4,Income:Gain,,-8,EUR,,,,,,,19
```

booking-hifo-then-another-commodity-at-cost:

```text
bean-check: (no output, exit 0)
5e3b53,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,6
5e3b53,Assets:Stock,,10,BBB,7,EUR,2026-01-02,,,,7
5e3b53,Assets:Bank,,-80,EUR,,,,,,,8
461cf1,Assets:Stock,,10,AAA,2,EUR,2026-01-03,,,,10
461cf1,Assets:Bank,,-20,EUR,,,,,,,11
a62f05,Assets:Stock,,-4,AAA,2,EUR,2026-01-03,,3,EUR,13
a62f05,Assets:Bank,,12,EUR,,,,,,,14
a62f05,Income:Gain,,-4,EUR,,,,,,,15
4f7658,Assets:Stock,,-4,BBB,7,EUR,2026-01-02,,9,EUR,17
4f7658,Assets:Bank,,36,EUR,,,,,,,18
4f7658,Income:Gain,,-8,EUR,,,,,,,19
```

booking-fifo-several-lots-then-short-sale:

```text
bean-check: (no output, exit 0)
739de4,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,6
739de4,Assets:Bank,,-10,EUR,,,,,,,7
1d5a6d,Assets:Stock,,10,AAA,2,EUR,2026-01-03,,,,9
1d5a6d,Assets:Bank,,-20,EUR,,,,,,,10
4e1ac0,Assets:Stock,,-10,AAA,1,EUR,2026-01-02,,,,12
4e1ac0,Assets:Stock,,-2,AAA,2,EUR,2026-01-03,,,,12
4e1ac0,Assets:Stock,,-4,ZZZ,5,EUR,2026-01-10,,,,13
4e1ac0,Assets:Bank,,34,EUR,,,,,,,14
```

booking-currency-groups-fifo-lots:

```text
bean-check: (no output, exit 0)
12fd76,Assets:S,,1,AAA,0,EUR,2026-01-02,,,,3
12fd76,Assets:S,,1,AAA,0,EUR,2026-01-01,,,,4
12fd76,Assets:S,,1,BBB,0,USD,2026-01-02,,,,5
a0579c,Assets:S,,-1,AAA,0,EUR,2026-01-01,,,,7
a0579c,Assets:S,,-1,BBB,0,USD,2026-01-02,,,,8
```

booking-currency-groups-errors, the error lines only (the directory is cut from the file name, and `"..."` stands for the dump of the posting). Lines 11, 16 and 21 are the three sales: two errors each, the one of the currency booked first on top:

```text
booking-currency-groups-errors.beancount:11: Not enough lots to reduce "-50 AAA {1 EUR}": 10 AAA {1 EUR, 2026-01-02}
booking-currency-groups-errors.beancount:11: No position matches "..." against balance (10 BBB {1 USD, 2026-01-03})
booking-currency-groups-errors.beancount:16: No position matches "..." against balance (10 BBB {1 USD, 2026-01-03})
booking-currency-groups-errors.beancount:16: Not enough lots to reduce "-50 AAA {1 EUR}": 10 AAA {1 EUR, 2026-01-02}
booking-currency-groups-errors.beancount:21: No position matches "..." against balance (10 BBB {1 USD, 2026-01-03})
booking-currency-groups-errors.beancount:21: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR, 2026-01-02}
```

booking-fifo-short-lots:

```text
bean-check: (no output, exit 0)
bb3f42,Assets:Stock,,-10,AAA,1,EUR,2026-01-02,,,,6
bb3f42,Assets:Stock,,5,BBB,7,EUR,2026-01-02,,,,7
bb3f42,Assets:Bank,,-25,EUR,,,,,,,8
2f4a78,Assets:Stock,,-10,AAA,1,EUR,2026-01-03,,,,10
2f4a78,Assets:Bank,,10,EUR,,,,,,,11
daf934,Assets:Stock,,-10,AAA,2,EUR,2026-01-04,,,,13
daf934,Assets:Bank,,20,EUR,,,,,,,14
aeaf71,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,16
aeaf71,Assets:Stock,,4,AAA,1,EUR,2026-01-03,,,,16
aeaf71,Assets:Bank,,-14,EUR,,,,,,,17
9631ec,Assets:Stock,,-5,BBB,7,EUR,2026-01-02,,,,19
9631ec,Assets:Bank,,35,EUR,,,,,,,20
47af94,Assets:Stock,,6,AAA,1,EUR,2026-01-03,,,,22
47af94,Assets:Stock,,10,AAA,2,EUR,2026-01-04,,,,22
47af94,Assets:Stock,,5,AAA,3,EUR,2026-01-12,,,,23
47af94,Assets:Bank,,-41,EUR,,,,,,,24
```

booking-lifo-short-lots:

```text
bean-check: (no output, exit 0)
ba0a3d,Assets:Stock,,-10,AAA,1,EUR,2026-01-02,,,,6
ba0a3d,Assets:Bank,,10,EUR,,,,,,,7
77ec38,Assets:Stock,,-10,AAA,2,EUR,2026-01-03,,,,9
77ec38,Assets:Bank,,20,EUR,,,,,,,10
513088,Assets:Stock,,10,AAA,2,EUR,2026-01-03,,1,EUR,12
513088,Assets:Stock,,4,AAA,1,EUR,2026-01-02,,1,EUR,12
513088,Assets:Bank,,-14,EUR,,,,,,,13
513088,Income:Gain,,-10,EUR,,,,,,,14
a39c78,Assets:Stock,,6,AAA,1,EUR,2026-01-02,,,,16
a39c78,Assets:Bank,,-6,EUR,,,,,,,17
```

booking-hifo-short-lots:

```text
bean-check: (no output, exit 0)
81dea1,Assets:Stock,,-10,AAA,1,EUR,2026-01-02,,,,5
81dea1,Assets:Bank,,10,EUR,,,,,,,6
321eca,Assets:Stock,,-10,AAA,3,EUR,2026-01-03,,,,8
321eca,Assets:Bank,,30,EUR,,,,,,,9
8def13,Assets:Stock,,-10,AAA,2,EUR,2026-01-04,,,,11
8def13,Assets:Bank,,20,EUR,,,,,,,12
63eba9,Assets:Stock,,10,AAA,3,EUR,2026-01-03,,,,14
63eba9,Assets:Stock,,4,AAA,2,EUR,2026-01-04,,,,14
63eba9,Assets:Bank,,-38,EUR,,,,,,,15
```

booking-sold-out-then-more:

```text
bean-check: (no output, exit 0)
1aeef1,Assets:Newcost,,10,AAA,1.00,EUR,2026-01-02,,,,15
1aeef1,Assets:Open,,10,AAA,1.00,EUR,2026-01-02,,,,16
1aeef1,Assets:Digits,,10,DDD,1.00,EUR,2026-01-02,,,,17
1aeef1,Assets:Both,,10,AAA,1,EUR,2026-01-02,,,,18
1aeef1,Assets:Inferred,,-10,AAA,1,EUR,2026-01-02,,,,19
1aeef1,Assets:Back,,-10,CCC,1,EUR,2026-01-02,,,,20
1aeef1,Assets:Part,,10,AAA,1,EUR,2026-01-02,,,,21
1aeef1,Assets:Between,,10,AAA,1,EUR,2026-01-02,,,,22
1aeef1,Assets:Bank,,-40,EUR,,,,,,,23
258092,Assets:Both,,10,AAA,2,EUR,2026-01-03,,,,25
258092,Assets:Between,,10,AAA,2,EUR,2026-01-03,,,,26
258092,Assets:Bank,,-40,EUR,,,,,,,27
d45476,Assets:Newcost,,-10,AAA,1.00,EUR,2026-01-02,,,,30
d45476,Assets:Newcost,,-5,AAA,2,EUR,2026-01-04,,,,31
d45476,Assets:Newcost,,-2,AAA,2,EUR,2026-01-04,,,,32
d45476,Assets:Bank,,24,EUR,,,,,,,33
e3f239,Assets:Open,,-10,AAA,1.00,EUR,2026-01-02,,,,35
e3f239,Assets:Open,,-5,AAA,1.00,EUR,2026-01-04,,,,36
e3f239,Assets:Bank,,15,EUR,,,,,,,37
bb0034,Assets:Digits,,-10,DDD,1.00,EUR,2026-01-02,,,,39
bb0034,Assets:Digits,,-5,DDD,1.0,EUR,2026-01-04,,,,40
bb0034,Assets:Bank,,15,EUR,,,,,,,41
817373,Assets:Both,,-10,AAA,1,EUR,2026-01-02,,,,43
817373,Assets:Both,,-4,AAA,2,EUR,2026-01-03,,,,43
817373,Assets:Both,,-6,AAA,2,EUR,2026-01-03,,,,44
817373,Assets:Both,,-5,AAA,3,EUR,2026-01-04,,,,45
817373,Assets:Bank,,45,EUR,,,,,,,46
d5fc40,Assets:Back,,10,CCC,1,EUR,2026-01-02,,,,48
d5fc40,Assets:Back,,5,CCC,1.0,EUR,2026-01-04,,,,49
d5fc40,Assets:Bank,,-15,EUR,,,,,,,50
fc724a,Assets:Inferred,,10,AAA,1,EUR,2026-01-02,,,,52
fc724a,Assets:Inferred,,5,AAA,2,EUR,2026-01-04,,,,53
fc724a,Assets:Bank,,-20,EUR,,,,,,,54
c9089e,Assets:Part,,-10,AAA,1,EUR,2026-01-02,,,,56
c9089e,Assets:Part,,-5,AAA,2,EUR,2026-01-04,,,,57
c9089e,Assets:Part,,2,AAA,2,EUR,2026-01-04,,,,58
c9089e,Assets:Bank,,16,EUR,,,,,,,59
f1a68e,Assets:Between,,-10,AAA,1,EUR,2026-01-02,,,,61
f1a68e,Assets:Between,,-10,AAA,2,EUR,2026-01-03,,,,62
f1a68e,Assets:Between,,-5,AAA,3,EUR,2026-01-04,,,,63
f1a68e,Assets:Bank,,45,EUR,,,,,,,64
f85e3f,Assets:Currencies,,5,BBB,1,EUR,2026-01-04,,,,66
f85e3f,Assets:Bank,,-5,EUR,,,,,,,68
f85e3f,Assets:Currencies,,-3,BBB,1,USD,2026-01-04,,,,67
f85e3f,Assets:Bank,,3,USD,,,,,,,69
600f61,Assets:Digits,,5,DDD,1.0,EUR,2026-01-04,,,,71
600f61,Assets:Bank,,-5.0,EUR,,,,,,,72
```

The refusals, the error lines only:

```text
booking-short-lots-not-enough.beancount:10: Not enough lots to reduce "21 AAA {}": -10 AAA {1 EUR, 2026-01-02}, -10 AAA {2 EUR, 2026-01-03}
booking-sold-out-lot-left.beancount:8: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': '…/booking-sold-out-lot-left.beancount', 'lineno': 10})" against balance (10 AAA {2 EUR, 2026-01-02})
booking-sold-out-other-currency.beancount:7: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='USD', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': '…/booking-sold-out-other-currency.beancount', 'lineno': 9})" against balance (10 AAA {1 EUR, 2026-01-02})
booking-bought-back-other-currency.beancount:7: No position matches "Posting(account='Assets:Stock', units=5 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='USD', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': '…/booking-bought-back-other-currency.beancount', 'lineno': 9})" against balance (-10 AAA {1 EUR, 2026-01-02})
booking-sold-short-before-selling-out.beancount:7: No position matches "Posting(account='Assets:Stock', units=-5 AAA, cost=CostSpec(number_per=Decimal('2'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': '…/booking-sold-short-before-selling-out.beancount', 'lineno': 8})" against balance (10 AAA {1 EUR, 2026-01-02})
booking-empty-cost-written-first.beancount:10: No position matches "Posting(account='Assets:Stock', units=-10 AAA, cost=CostSpec(number_per=Decimal('1'), number_total=None, currency='EUR', date=None, label=None, merge=False), price=None, flag=None, meta={'filename': '…/booking-empty-cost-written-first.beancount', 'lineno': 12})" against balance (10 AAA {2 EUR, 2026-01-03})
booking-sold-out-open-cost-and-gain.beancount:10: Too many missing numbers for currency group 'EUR'
booking-lots-of-both-signs.beancount:14: Not enough lots to reduce "-4 AAA {}": 3 AAA {1 EUR, 2026-01-02}, -2 AAA {2 EUR, 2026-01-02}
```

booking-tied-lots:

```text
bean-check: (no output, exit 0)
325c34,Assets:Fifo,,1,AAA,3,EUR,2026-01-02,,,,13
325c34,Assets:Fifo,,1,BBB,9,EUR,2026-01-02,,,,14
325c34,Assets:Fifo,,1,AAA,2,EUR,2026-01-02,,,,15
325c34,Assets:Kept,,2,AAA,3,EUR,2026-01-02,,,,16
325c34,Assets:Kept,,1,AAA,2,EUR,2026-01-02,,,,17
325c34,Assets:Again,,1,AAA,3,EUR,2026-01-02,,,,18
325c34,Assets:Again,,1,AAA,2,EUR,2026-01-02,,,,19
325c34,Assets:Lifo,,1,AAA,2,EUR,2026-01-02,,,,20
325c34,Assets:Lifo,,1,AAA,3,EUR,2026-01-02,,,,21
325c34,Assets:Lifo,,1,AAA,1,EUR,2026-01-02,,,,22
325c34,Assets:Hifo,,1,AAA,3,EUR,2026-01-02,z,,,23
325c34,Assets:Hifo,,1,AAA,3,EUR,2026-01-01,a,,,24
325c34,Assets:Hifo,,1,AAA,1,EUR,2026-01-02,,,,25
325c34,Assets:Sized,,2,AAA,3,EUR,2026-01-02,,,,26
325c34,Assets:Sized,,2,AAA,2,EUR,2026-01-02,,,,27
325c34,Assets:Sized,,1,AAA,1,EUR,2026-01-02,,,,28
325c34,Assets:All,,1,AAA,3,EUR,2026-01-02,,,,29
325c34,Assets:All,,1,AAA,2,EUR,2026-01-01,,,,30
325c34,Assets:All,,1,AAA,4,EUR,2026-01-02,,,,31
325c34,Assets:Short,,-1,AAA,3,EUR,2026-01-02,,,,32
325c34,Assets:Short,,-1,AAA,2,EUR,2026-01-02,,,,33
325c34,Assets:Bank,,-55,EUR,,,,,,,34
db9ff4,Assets:Kept,,-1,AAA,3,EUR,2026-01-02,,,,37
db9ff4,Assets:Again,,-1,AAA,3,EUR,2026-01-02,,,,38
db9ff4,Assets:Bank,,6,EUR,,,,,,,39
6fe622,Assets:Kept,,1,AAA,3,EUR,2026-01-02,,,,42
6fe622,Assets:Again,,1,AAA,3,EUR,2026-01-02,,,,43
6fe622,Assets:Bank,,-6,EUR,,,,,,,44
5d3cd3,Assets:Booked,,1,AAA,3,EUR,2026-01-04,,,,51
5d3cd3,Assets:Bank,,-3,EUR,,,,,,,52
984361,Assets:Booked,,1,AAA,1,EUR,2026-01-04,,,,47
984361,Assets:Bank,,-1,EUR,,,,,,,48
f2eef7,Assets:Fifo,,-1,AAA,3,EUR,2026-01-02,,,,55
f2eef7,Assets:Fifo,,-1,BBB,9,EUR,2026-01-02,,,,56
f2eef7,Assets:Bank,,12,EUR,,,,,,,57
169a5c,Assets:Kept,,-2,AAA,3,EUR,2026-01-02,,,,60
169a5c,Assets:Bank,,6,EUR,,,,,,,61
085110,Assets:Again,,-1,AAA,2,EUR,2026-01-02,,,,64
085110,Assets:Bank,,2,EUR,,,,,,,65
e2c311,Assets:Booked,,-1,AAA,3,EUR,2026-01-04,,,,68
e2c311,Assets:Bank,,3,EUR,,,,,,,69
a29a8e,Assets:Lifo,,-1,AAA,2,EUR,2026-01-02,,,,72
a29a8e,Assets:Lifo,,-1,AAA,3,EUR,2026-01-02,,,,72
a29a8e,Assets:Bank,,5,EUR,,,,,,,73
e0524e,Assets:Hifo,,-1,AAA,3,EUR,2026-01-02,z,,,76
e0524e,Assets:Hifo,,-1,AAA,3,EUR,2026-01-01,a,,,76
e0524e,Assets:Bank,,6,EUR,,,,,,,77
b429dd,Assets:Sized,,-2,AAA,3,EUR,2026-01-02,,,,80
b429dd,Assets:Bank,,6,EUR,,,,,,,81
eca67e,Assets:All,,-1,AAA,3,EUR,2026-01-02,,,,84
eca67e,Assets:All,,-1,AAA,2,EUR,2026-01-01,,,,84
eca67e,Assets:All,,-1,AAA,4,EUR,2026-01-02,,,,84
eca67e,Assets:Bank,,9,EUR,,,,,,,85
3e06f1,Assets:Short,,1,AAA,3,EUR,2026-01-02,,,,88
3e06f1,Assets:Bank,,-3,EUR,,,,,,,89
```

booking-cost-without-currency:

```text
bean-check: (no output, exit 0)
2fd938,Assets:Empty,,10,AAA,1,EUR,2026-01-02,,,,12
2fd938,Assets:Dated,,10,AAA,1,EUR,2026-01-02,,,,14
2fd938,Assets:Labelled,,5,AAA,1,EUR,2026-01-02,x,,,16
2fd938,Assets:Price,,10,AAA,1,EUR,2026-01-02,,,,18
2fd938,Assets:Lifo,,10,AAA,1,EUR,2026-01-02,,,,20
2fd938,Assets:Short,,-10,AAA,1,EUR,2026-01-02,,,,22
2fd938,Assets:Beside,,8,AAA,1,EUR,2026-01-02,,,,24
2fd938,Assets:Beside,,5,AAA,2,EUR,2026-01-02,,,,25
2fd938,Assets:Bank,,-53,EUR,,,,,,,26
2fd938,Assets:Empty,,10,AAA,2,USD,2026-01-02,,,,13
2fd938,Assets:Dated,,10,AAA,2,USD,2026-01-02,,,,15
2fd938,Assets:Labelled,,5,AAA,2,USD,2026-01-02,x,,,17
2fd938,Assets:Price,,10,AAA,2,USD,2026-01-02,,,,19
2fd938,Assets:Lifo,,10,AAA,2,USD,2026-01-02,,,,21
2fd938,Assets:Short,,-10,AAA,2,USD,2026-01-02,,,,23
2fd938,Assets:Bank,,-70,USD,,,,,,,27
82d09e,Assets:Empty,,-4,AAA,1,EUR,2026-01-02,,,,30
82d09e,Assets:Bank,,4,EUR,,,,,,,31
1e54f8,Assets:Dated,,-10,AAA,1,EUR,2026-01-02,,,,34
1e54f8,Assets:Bank,,10,EUR,,,,,,,35
1e15d3,Assets:Labelled,,-4,AAA,2,USD,2026-01-02,x,,,38
1e15d3,Assets:Bank,,8,USD,,,,,,,39
92a0e7,Assets:Price,,-4,AAA,1,EUR,2026-01-02,,3,EUR,42
92a0e7,Assets:Bank,,12,EUR,,,,,,,43
92a0e7,Income:Gain,,-8,EUR,,,,,,,44
afb1a5,Assets:Lifo,,-4,AAA,2,USD,2026-01-02,,,,47
afb1a5,Assets:Bank,,8,USD,,,,,,,48
0e9039,Assets:Short,,4,AAA,1,EUR,2026-01-02,,,,51
0e9039,Assets:Bank,,-4,EUR,,,,,,,52
bc5a17,Assets:Beside,,3,AAA,1.25,USD,2026-01-02,,,,55
bc5a17,Assets:Bank,,-3.75,USD,,,,,,,58
bc5a17,Assets:Beside,,-8,AAA,1,EUR,2026-01-02,,9,EUR,56
bc5a17,Assets:Beside,,-5,AAA,2,EUR,2026-01-02,,9,EUR,56
bc5a17,Assets:Bank,,18,EUR,,,,,,,57
```

booking-cost-without-currency-errors, the error lines only (`"..."` stands for the dump of the posting):

```text
booking-cost-without-currency-errors.beancount:12: Not enough lots to reduce "-14 AAA {}": 10 AAA {1 EUR, 2026-01-02}
booking-cost-without-currency-errors.beancount:16: No position matches "..." against balance (10 AAA {1 EUR, 2026-01-02}, 10 AAA {2 USD, 2026-01-02})
booking-cost-without-currency-errors.beancount:20: No position matches "..." against balance (10 AAA {2 USD, 2026-01-02})
```

booking-sells-everything:

```text
bean-check: (no output, exit 0)
5013bc,Assets:Fifo,,1.01,AAA,1,EUR,2026-01-02,,,,6
5013bc,Assets:Strict,,1.01,AAA,1,EUR,2026-01-02,,,,7
5013bc,Assets:Cash,,-2.02,EUR,,,,,,,8
40541c,Assets:Fifo,,1.02,AAA,2,EUR,2026-01-03,,,,11
40541c,Assets:Strict,,1.02,AAA,2,EUR,2026-01-03,,,,12
40541c,Assets:Cash,,-4.08,EUR,,,,,,,13
8b9b4a,Assets:Fifo,,-1.01,AAA,1,EUR,2026-01-02,,,,16
8b9b4a,Assets:Fifo,,-0.99,AAA,2,EUR,2026-01-03,,,,16
8b9b4a,Assets:Cash,,2.99,EUR,,,,,,,17
24a91c,Assets:Strict,,-1.01,AAA,1,EUR,2026-01-02,,,,20
24a91c,Assets:Strict,,-1.02,AAA,2,EUR,2026-01-03,,,,20
24a91c,Assets:Cash,,3.05,EUR,,,,,,,21
```

booking-sells-everything-errors:

```text
bean-check: booking-sells-everything-errors.beancount:32: Ambiguous matches for "-2.0 AAA {}": 1.01 AAA {1 EUR, 2026-01-02}, 1.02 AAA {2 EUR, 2026-01-03}
bean-check: booking-sells-everything-errors.beancount:36: Ambiguous matches for "-2.0 AAA {}": 1.0 AAA {1 EUR, 2026-01-02}, 1.01 AAA {2 EUR, 2026-01-03}
bean-check: booking-sells-everything-errors.beancount:88: Not enough lots to reduce "-1.17 AAA {3 USD}": 1.02 AAA {3 USD, 2026-01-07, "l1"}
bean-check: booking-sells-everything-errors.beancount:93: Not enough lots to reduce "-2 AAA {3 USD}": 1 AAA {3 USD, 2026-01-07}
bean-check: booking-sells-everything-errors.beancount:98: Not enough lots to reduce "-10 AAA {3 EUR}": 5 AAA {3 EUR, 2026-01-07}
bean-check: booking-sells-everything-errors.beancount:103: No position matches "..." against balance (5 AAA {3 USD, 2026-01-07})
bean-check: booking-sells-everything-errors.beancount:40: Transaction does not balance: (1 EUR)
bean-check: booking-sells-everything-errors.beancount:44: Transaction does not balance: (-12 EUR)
bean-check: booking-sells-everything-errors.beancount:48: Transaction does not balance: (1 EUR)
bean-check: booking-sells-everything-errors.beancount:52: Transaction does not balance: (-1 EUR)
bean-check: booking-sells-everything-errors.beancount:56: Transaction does not balance: (-3 EUR)
bean-check: booking-sells-everything-errors.beancount:61: Transaction does not balance: (1 EUR)
44083c,Assets:Close,,1.01,AAA,1,EUR,2026-01-02,,,,13
44083c,Assets:Places,,1.0,AAA,1,EUR,2026-01-02,,,,14
44083c,Assets:Fifo,,10,AAA,1,EUR,2026-01-02,,,,15
44083c,Assets:Over,,10,AAA,1,EUR,2026-01-02,,,,16
44083c,Assets:Sized,,3,AAA,1,EUR,2026-01-02,,,,17
44083c,Assets:Sized,,5,AAA,2,EUR,2026-01-02,,,,18
44083c,Assets:Short,,-10,AAA,1,EUR,2026-01-02,,,,19
44083c,Assets:Two,,10,AAA,1,EUR,2026-01-02,,,,20
44083c,Assets:Other,,-35.01,EUR,,,,,,,21
ef2879,Assets:Close,,1.02,AAA,2,EUR,2026-01-03,,,,24
ef2879,Assets:Places,,1.01,AAA,2,EUR,2026-01-03,,,,25
ef2879,Assets:Fifo,,10,AAA,2,EUR,2026-01-03,,,,26
ef2879,Assets:Over,,10,AAA,2,EUR,2026-01-03,,,,27
ef2879,Assets:Short,,-10,AAA,2,EUR,2026-01-03,,,,28
ef2879,Assets:Two,,10,AAA,2,EUR,2026-01-03,,,,29
ef2879,Assets:Other,,-44.06,EUR,,,,,,,30
7ae364,Assets:Fifo,,-3,AAA,1,EUR,2026-01-02,,,,41
7ae364,Assets:Cash,,4,EUR,,,,,,,42
009428,Assets:Over,,-10,AAA,1,EUR,2026-01-02,,,,45
009428,Assets:Over,,-3,AAA,2,EUR,2026-01-03,,,,45
009428,Assets:Cash,,4,EUR,,,,,,,46
d5b77e,Assets:Sized,,-3,AAA,1,EUR,2026-01-02,,,,49
d5b77e,Assets:Cash,,4,EUR,,,,,,,50
6dfeea,Assets:Short,,3,AAA,1,EUR,2026-01-02,,,,53
6dfeea,Assets:Cash,,-4,EUR,,,,,,,54
81bafa,Assets:Two,,-3,AAA,1,EUR,2026-01-02,,,,57
81bafa,Assets:Two,,-4,AAA,1,EUR,2026-01-02,,,,58
81bafa,Assets:Cash,,4,EUR,,,,,,,59
c37bf9,Assets:Cash,,1,EUR,,,,,,,62
c37bf9,Assets:Units,,3,BBB,2,USD,,,,,63
c37bf9,Assets:Cash,,-6,USD,,,,,,,64
f136d6,Assets:Fifo,,-1,AAA,1,EUR,2026-01-02,,,,67
f136d6,Assets:Over,,-1,AAA,2,EUR,2026-01-03,,,,68
f136d6,Assets:Short,,1,AAA,1,EUR,2026-01-02,,,,69
f136d6,Assets:Two,,-1,AAA,1,EUR,2026-01-02,,,,70
f136d6,Assets:Cash,,3,EUR,,,,,,,71
16964b,Assets:Named,,1.02,AAA,3,USD,2026-01-07,l1,,,79
16964b,Assets:Filter,,1,AAA,3,USD,2026-01-07,,,,80
16964b,Assets:Filter,,1,AAA,4,USD,2026-01-07,,,,81
16964b,Assets:Currencies,,5,AAA,4,USD,2026-01-07,,,,83
16964b,Assets:Gone,,5,AAA,3,USD,2026-01-07,,,,84
16964b,Assets:Other,,-10,USD,,,,,,,85
16964b,Assets:Other,,-35.06,USD,,,,,,,86
16964b,Assets:Currencies,,5,AAA,3,EUR,2026-01-07,,,,82
16964b,Assets:Other,,-15,EUR,,,,,,,86
```

booking-units-left-out:

```text
bean-check: (no output, exit 0)
8232df,Assets:Short,,5,BBB,2.00,USD,2026-01-02,,,,12
8232df,Assets:Held,,5,BBB,2.00,USD,2026-01-02,,,,13
8232df,Assets:Other,,5,BBB,2.00,USD,2026-01-02,,,,14
8232df,Assets:Sold,,5,BBB,2.00,USD,2026-01-02,,,,15
8232df,Assets:First,,5,BBB,2.00,USD,2026-01-02,,,,16
8232df,Assets:Cash,,-50.00,USD,,,,,,,17
384b50,Assets:New,,3,BBB,2,USD,2026-01-04,,,,20
384b50,Assets:Cash,,-6,USD,,,,,,,21
45a1bf,Assets:Dated,,3,BBB,2.00,USD,2026-01-02,x,,,24
45a1bf,Assets:Cash,,-6,USD,,,,,,,25
8024fc,Assets:Short,,-3,BBB,2.00,USD,2026-01-04,,,,28
8024fc,Assets:Cash,,6,USD,,,,,,,29
71e1b0,Assets:Held,,3,BBB,2,USD,2026-01-02,,,,32
71e1b0,Assets:Cash,,-6,USD,,,,,,,33
d10a5b,Assets:Other,,2,BBB,3,USD,2026-01-04,,,,36
d10a5b,Assets:Cash,,-6,USD,,,,,,,37
b1b0d4,Assets:Sold,,-2,BBB,2.00,USD,2026-01-02,,,,40
b1b0d4,Assets:Sold,,3.00,BBB,2,USD,2026-01-04,,,,41
b1b0d4,Assets:Cash,,-2,USD,,,,,,,42
2097c5,Assets:First,,3.00,BBB,2,USD,2026-01-04,,,,45
2097c5,Assets:First,,-2,BBB,2.00,USD,2026-01-02,,,,46
2097c5,Assets:Cash,,-2,USD,,,,,,,47
770c73,Assets:Beside,,1,BBB,2,USD,2026-01-04,,,,50
770c73,Assets:Beside,,2,BBB,3,USD,2026-01-04,,,,51
770c73,Assets:Cash,,-8,USD,,,,,,,52
```

booking-units-left-out-errors:

```text
bean-check: booking-units-left-out-errors.beancount:10: Could not resolve units currency
bean-check: booking-units-left-out-errors.beancount:17: Ambiguous matches for "-1 BBB {}": 5 BBB {2.00 USD, 2026-01-02}, -2 BBB {3 USD}
ca9819,Assets:S,,5,BBB,2.00,USD,2026-01-02,,,,6
ca9819,Assets:Cash,,-10.00,USD,,,,,,,7
05ed36,Assets:S,,-2,BBB,3,USD,,,,,14
05ed36,Assets:Cash,,6,USD,,,,,,,15
```

### Full sales at the precision limit

Beancount 3.2.3 and beanquery 0.2.0. The case came from booking fuzz seed 232, journal index 31
(zero-based), where the first sale in `t8` takes all of the two remaining lots. The reduced
[probe](probes/booking-full-sale-precision.beancount) buys 3 ABC for a total of 100 EUR. The
rounded per-unit cost weighs `99.99999999999999999999999999 EUR` for 3 ABC. The rest of the
116 EUR payment buys `8.000000000000000000000000005 ABC` at 2 EUR. The two quantities sum to
`11` at 28 significant digits. Starting with `-11` and then adding the lots leaves `5E-27` instead.

```sh
ref=spec/beancount/run-ref.sh
f=spec/beancount/probes/booking-full-sale-precision.beancount
"$ref" bean-check "$f"
"$ref" bean-query -f csv "$f" \
  "SELECT date, number, cost_number, cost_date WHERE account = 'Assets:Fund'"
```

Both commands exit 0. The sale rows, with CSV padding removed, are:

```csv
date,number,cost_number,cost_date
2026-01-03,-8.000000000000000000000000005,2,2026-01-02
2026-01-03,-3,33.33333333333333333333333333,2026-01-02
```

Run the same two commands on each variant below, changing the probe afresh each time:

- Use STRICT instead of STRICT_WITH_SIZE, or omit `, 2026-01-02` from the cost, or both.
  The sale is still accepted; when the date was omitted its column is empty on the first row.
- Reverse the signs on `3 ABC`, `-116 EUR` and `-11 ABC` under either strict method. The buy-back
  is accepted and has the same two quantities with positive signs.
- Under either strict method, change `-11 ABC` to `-10.99999999999999999999999999 ABC`.
  `bean-check` exits 1 with `Ambiguous matches` at line 9, and the query lists only the buys.
- With both dates present, FIFO and LIFO sell `-8.000000000000000000000000005` at 2 EUR, then
  `-2.999999999999999999999999995` at the other cost. HIFO sells `-3` at the higher cost, then
  `-8` at 2 EUR. All three accept a next-day sale of `(-0.000000000000005 / 1000000000000) ABC {}`
  against a blank cash posting, and its stock row shows `-5E-27` at the cost of the last lot taken.

[The sum-order probe](probes/booking-full-sale-sum-order.beancount) distinguishes rounding at
each step from rounding just the final sum:

```sh
f=spec/beancount/probes/booking-full-sale-sum-order.beancount
spec/beancount/run-ref.sh bean-check "$f"
spec/beancount/run-ref.sh bean-query -f csv "$f" \
  "SELECT account, number, cost_label WHERE date = 2026-01-03"
```

With the large lot first, adding each `5E-27` to `10` rounds back to `10`, so the sale has rows
`-10`, `-5E-27` (`first`), and `-5E-27` (`second`). With the small lots first, their sum is `1E-26`
before adding `10`, so the result is `10.00000000000000000000000001`. STRICT rejects the sale at
line 21 with `Ambiguous matches` (`bean-check` exits 1); the query has no rows for that sale.
Opening both stock accounts with STRICT_WITH_SIZE leaves the first sale unchanged, but accepts
the second as a sale of the one 10 ABC lot, not of all three lots.

### Sales of undated lots

Beancount 3.2.3 and beanquery 0.2.0, 2026-12-30. For the
[accepted probe](probes/booking-units-left-out-undated.beancount), run:

```sh
ref=spec/beancount/run-ref.sh
f=spec/beancount/probes/booking-units-left-out-undated.beancount
"$ref" bean-check "$f"
"$ref" bean-query -f csv "$f" \
  "SELECT date, account, number, cost_number, cost_date WHERE currency = 'BBB'"
```

Both commands exit 0. `bean-check` prints nothing. The query prints these rows, with
column padding removed:

```csv
date,account,number,cost_number,cost_date
2026-01-02,Assets:Short,5,2.00,2026-01-02
2026-01-04,Assets:New,3,2,
2026-01-04,Assets:Short,-3,2.00,
2026-01-06,Assets:Fifo,3,4,
2026-01-06,Assets:Hifo,2,3,
2026-01-07,Assets:Fifo,2,3,2026-01-07
2026-01-07,Assets:Hifo,4,3,2026-01-07
2026-01-08,Assets:Fifo,-1,4,
2026-01-09,Assets:Fifo,-2,3,2026-01-07
2026-01-10,Assets:Fifo,-2,4,
2026-01-11,Assets:Hifo,-2,3,
2026-01-11,Assets:Hifo,-2,3,2026-01-07
```

#### Later sales by method

In separate loads, the undated lot has 3 BBB at 2 USD. The mixed inventory adds 5 BBB
at 1 USD, dated 2026-01-03. Under STRICT, STRICT_WITH_SIZE, FIFO, LIFO, and HIFO,
`{2026-01-02}` reports `No position matches` in both inventories. A partial sale with
`{2 USD}` reduces the undated lot. In the mixed inventory, `{1 USD}` or `{2026-01-03}`
reduces the dated lot. Both kinds of reduction retain the matched lot's cost date.
Asking for 4 BBB with `{2 USD}` reports `Not enough lots to reduce` even in the mixed
inventory. With just the undated lot, `{}` also works up to the 3 BBB held, including
under FIFO and LIFO. Asking for 4 BBB with `{}` in that inventory reports the same
shortage.

The mixed inventory gives these results when the sale uses `{}` and leaves the cash
amount blank:

| Method | Sell 1 BBB | Sell 3 BBB | Sell all 8 BBB |
| --- | --- | --- | --- |
| STRICT | Ambiguous matches | Ambiguous matches | Both lots in acquisition order |
| STRICT_WITH_SIZE | Ambiguous matches | The undated lot, the only lot of size 3 | Both lots in acquisition order |
| FIFO, LIFO | Date ordering raises `TypeError` | Same | Same |
| HIFO | 1 BBB from the undated lot | The undated lot | Both lots, highest cost first |
| NONE | Too many missing numbers | Too many missing numbers | Too many missing numbers |
| AVERAGE | AVERAGE method is not supported | Same | Same |

If both lots cost 2 USD, `{2 USD}` matches both, just like `{}`. HIFO breaks the tie
in acquisition order regardless of the missing date. STRICT_WITH_SIZE can pick a unique
exact-size lot even if another match has a different date. It raises a date comparison
`TypeError` if both lots are size 3 and the sale asks for 3. STRICT in that case reports
`Ambiguous matches`.

NONE does not match inventory. With a cash leg of 2 USD, a sale of 1 BBB with `{}`,
`{2 USD}`, or `{2026-01-02}` adds a negative lot in either inventory. In all three
cases the cost is 2 USD. The first two take the sale date (2026-01-05); the date
selector takes the written date. If the selector gives no cost number and the cash
amount is also missing, the transaction has too many missing numbers.

AVERAGE accepts the purchases in both inventories. On a sale, a selector with at least
one match reports `AVERAGE method is not supported`, even for one sufficiently large
lot. A date that matches neither lot reports `No position matches` instead. For these
normal booking errors, `bean-check` exits 1 with a journal diagnostic at the sale's
transaction header, and `bean-query` omits the sale.

#### Reproduce the date ordering failure

Run from the repository root. This journal is temporary because the exception aborts
the load instead of reporting a journal diagnostic.

```sh
(
  ref=spec/beancount/run-ref.sh
  f=$(mktemp spec/beancount/.undated-sale.XXXXXX) || exit
  trap 'rm -f "$f"' EXIT
  cat >"$f" <<'BEAN'
2026-01-01 open Assets:Stock BBB "FIFO"
2026-01-01 open Assets:Cash USD

2026-01-02 * "Undated buy"
  Assets:Stock BBB {2 USD}
  Assets:Cash -6 USD

2026-01-03 * "Dated buy"
  Assets:Stock 5 BBB {1 USD}
  Assets:Cash -5 USD

2026-01-05 * "Sale"
  Assets:Stock -1 BBB {}
  Assets:Cash
BEAN
  status=0
  "$ref" bean-check "$f" || status=$?
  printf 'bean-check exit %s\n' "$status"
  status=0
  "$ref" bean-query -f csv "$f" \
    "SELECT number, cost_number, cost_date WHERE date = 2026-01-05 AND account = 'Assets:Stock'" || status=$?
  printf 'bean-query exit %s\n' "$status"
)
```

Both commands exit 1 without stdout or a journal diagnostic. Their stderr, before the
wrapper's redaction notice, is:

```text
TypeError: '<' not supported between instances of 'datetime.date' and 'NoneType'
```

Changing only the method to LIFO reverses the order of the two type names in the
exception. If the dated buy comes first, the type names are reversed for both methods.
Selling exactly all 8 BBB still raises the exception, as does filtering by `{2 USD}`
when both lots cost 2 USD. Filtering down to one match avoids it, even if both lots
remain in inventory. Removing the dated buy also avoids it.

To reproduce the STRICT_WITH_SIZE failure, set the method to `STRICT_WITH_SIZE`,
change the dated buy to 3 BBB with a cash leg of -3 USD, and sell 3 BBB. The exception
is the same as for FIFO above. With the buy quantities and sales unchanged, omit the
units from the second buy as well to get two distinct undated lots. The FIFO, LIFO,
and STRICT_WITH_SIZE failures then name `'NoneType' and 'NoneType'`.

FIFO orders matches before it skips lots of the sale's own sign or checks whether
there are enough units. In the FIFO reproduction, change the first cash leg to -4 USD
and the second posting to `BBB {3 USD}` against 6 USD. The result is two undated lots,
+2 BBB at 2 USD and -2 BBB at 3 USD. Both `-1 BBB {}` and `-5 BBB {}` raise the
`'NoneType' and 'NoneType'` exception. With `{2 USD}` instead, the smaller sale reduces
the positive lot and the larger sale reports `Not enough lots to reduce`.

Use the same temporary journal to reproduce the other rows in the table. Change the
method and the sale's units and selector. Remove the second buy for the single-lot
cases. For NONE with an open cost or only a date selector, include the cash amount
when testing successful cost inference.

#### Ledgermill verdict when the reference aborts

When date ordering would raise this exception, ledgermill must reject the sale with
`booking-error` (`details.reason: ambiguous-lot-match`) and leave inventory unchanged.
This rule covers the failed ordering only. An undated lot that does not cause an
ordering failure remains eligible for reduction.

### Other booking probes

booking-roles:

```text
bean-check: (no output, exit 0)
bcd831,Assets:Named,,10,AAA,2,EUR,2026-01-02,,,,6
bcd831,Assets:Named,,-1,AAA,3,EUR,2026-01-02,s,,,7
bcd831,Assets:Both,,5,AAA,2,EUR,2026-01-02,,,,8
bcd831,Assets:Both,,-2,AAA,4,EUR,2026-01-02,,,,9
bcd831,Assets:Cash,,-19,EUR,,,,,,,10
e880d7,Assets:Named,,2,AAA,2,EUR,2026-01-02,,,,13
e880d7,Assets:Named,,1,AAA,3,EUR,2026-01-02,s,,,14
e880d7,Assets:Cash,,-7,EUR,,,,,,,15
56e587,Assets:Both,,-5,AAA,2,EUR,2026-01-02,,,,18
56e587,Assets:Both,,2,AAA,4,EUR,2026-01-02,,,,18
56e587,Assets:Both,,-1,AAA,4,EUR,2026-01-04,,,,19
56e587,Assets:Cash,,6,EUR,,,,,,,20
bee193,Assets:Strict,,5,AAA,1,EUR,2026-01-05,,,,26
bee193,Assets:Strict,,-5,AAA,1,EUR,2026-01-05,,,,27
bee193,Assets:Fifo,,5,AAA,1,EUR,2026-01-05,,,,28
bee193,Assets:Fifo,,-5,AAA,1,EUR,2026-01-05,,,,29
fdbbbe,Assets:Strict,,3,AAA,2,EUR,2026-01-06,,,,32
fdbbbe,Assets:Fifo,,3,AAA,2,EUR,2026-01-06,,,,33
fdbbbe,Assets:Cash,,-12,EUR,,,,,,,34
03f0fc,Assets:Strict,,-1,AAA,2,EUR,2026-01-06,,,,37
03f0fc,Assets:Fifo,,-1,AAA,2,EUR,2026-01-06,,,,38
03f0fc,Assets:Cash,,4,EUR,,,,,,,39
697890,Assets:Fifo,,-1,AAA,2,EUR,2026-01-06,,,,42
697890,Assets:Cash,,2,EUR,,,,,,,43
```

booking-roles-errors (the second error of line 36 names the posting; its text is cut):

```text
bean-check: booking-roles-errors.beancount:10: Amount is zero: "0 AAA"
bean-check: booking-roles-errors.beancount:26: Too many missing numbers for currency group 'EUR'
bean-check: booking-roles-errors.beancount:36: Not enough lots to reduce "-50 AAA {1 USD}": 5 AAA {1 USD, 2026-01-08}
bean-check: booking-roles-errors.beancount:36: No position matches "..." against balance (5 BBB {1 EUR, 2026-01-08}, 5 AAA {1 USD, 2026-01-08})
bean-check: booking-roles-errors.beancount:43: Not enough lots to reduce "-9 AAA {1 USD}": 5 AAA {1 USD, 2026-01-08}
bean-check: booking-roles-errors.beancount:46: Cost is negative: "Cost(number=Decimal('-11.00000000000000000000000000'), currency='EUR', date=datetime.date(2026, 1, 10), label=None)"
e28157,Assets:Short,,-5,AAA,1,EUR,2026-01-02,,,,6
e28157,Assets:Cash,,5,EUR,,,,,,,7
199efa,Assets:Short,,0,AAA,2,EUR,2026-01-04,,,,10
199efa,Assets:Cash,,1,EUR,,,,,,,11
199efa,Assets:Cash,,-1,EUR,,,,,,,12
673383,Assets:Cash,,2,EUR,,,,,,,15
673383,Assets:Other,,-2,EUR,,,,,,,16
7c2eed,Assets:Over,,5,AAA,1,EUR,2026-01-06,,,,21
7c2eed,Assets:Cash,,-5,EUR,,,,,,,22
cc611b,Assets:First,,5,AAA,1,USD,2026-01-08,,,,32
cc611b,Assets:Cash,,-5,USD,,,,,,,34
cc611b,Assets:First,,5,BBB,1,EUR,2026-01-08,,,,33
cc611b,Assets:Cash,,-5,EUR,,,,,,,34
8bfaff,Assets:Total,,7,BBB,1.428571428571428571428571429,EUR,2026-01-10,,,,45
8bfaff,Assets:Total,,1,DDD,-11.00000000000000000000000000,EUR,2026-01-10,,,,46
8bfaff,Assets:Cash,,1,EUR,,,,,,,47
```

booking-open-costs:

```text
bean-check: (no output, exit 0)
c22c68,Assets:S,,30,AAA,1,EUR,2026-01-02,,,,8
c22c68,Assets:N,,10,AAA,1,EUR,2026-01-02,,,,9
c22c68,Assets:Cash,,-40,EUR,,,,,,,10
25b974,Assets:S,,-10,AAA,1,EUR,2026-01-02,,,,13
25b974,Assets:Cash,,-100,USD,,,,,0.9,EUR,14
25b974,Assets:Cash,,50,EUR,,,,,,,15
25b974,Assets:X,,5,BBB,10.0,EUR,2026-01-04,,,,16
010bfd,Assets:X,,5,BBB,2,EUR,2026-01-04,,,,19
010bfd,Assets:Cash,,-10,EUR,,,,,,,21
010bfd,Assets:X,,5,CCC,2,USD,2026-01-04,,,,20
010bfd,Assets:Cash,,-10,USD,,,,,,,22
995a67,Assets:N,,-5,AAA,1,EUR,2026-01-04,,,,25
995a67,Assets:N,,1,AAA,3,EUR,2026-01-04,,,,26
995a67,Assets:Cash,,2,EUR,,,,,,,27
ed045c,Assets:S,,-5,AAA,1,EUR,2026-01-02,,,,30
ed045c,Assets:Cash,,5,EUR,,,,,,,32
6ffe7c,Assets:S,,2,AAA,5,EUR,2026-01-04,,,,35
6ffe7c,Assets:Cash,,-10,EUR,,,,,,,36
6ffe7c,Assets:Cash,,-3,USD,,,,,,,37
6ffe7c,Assets:Cash,,3,USD,,,,,,,38
ba2417,Assets:F,,10,AAA,1,EUR,2026-01-05,,,,41
ba2417,Assets:F,,10,AAA,2,EUR,2026-01-05,,,,42
ba2417,Assets:Cash,,-30,EUR,,,,,,,44
ba2417,Assets:F,,5,BBB,,,,,,,43
ba2417,Assets:Cash,,-5,BBB,,,,,,,45
472203,Assets:F,,-5,BBB,,,,,,,48
472203,Assets:Cash,,5,BBB,,,,,,,49
32f9a7,Assets:F,,-10,AAA,1,EUR,2026-01-05,,,,52
32f9a7,Assets:F,,-5,AAA,2,EUR,2026-01-05,,,,52
32f9a7,Assets:F,,-4,BBB,3,EUR,2026-01-06,,,,53
32f9a7,Assets:Cash,,32,EUR,,,,,,,54
564da6,Assets:F,,1,BBB,3,EUR,2026-01-06,,,,57
564da6,Assets:Cash,,-3,EUR,,,,,,,58
71bad6,Assets:Cash,,-4,USD,,,,,,,62
71bad6,Assets:Cash,,4,USD,,,,,,,63
71bad6,Assets:N,,1,AAA,2,EUR,2026-01-08,,,,61
71bad6,Assets:Cash,,-2,EUR,,,,,,,64
c4af10,Assets:Cash,,-14,USD,,,,,,,67
c4af10,Assets:S,,2,BBB,,,,,7,USD,70
c4af10,Assets:S,,2,BBB,,,,,7,EUR,68
c4af10,Assets:Cash,,-14,EUR,,,,,,,69
e51714,Assets:S,,13,CCC,0,USD,2026-01-09,,,,74
e51714,Assets:S,,-7,AAA,1,EUR,2026-01-02,,,,73
e51714,Assets:Cash,,7,EUR,,,,,,,75
e10ad7,Assets:Cash,,3,USD,,,,,,,81
e10ad7,Assets:Cash,,-3,USD,,,,,,,82
e10ad7,Assets:Cash,,2,EUR,,,,,,,79
e10ad7,Assets:Cash,,-2,EUR,,,,,,,80
```

booking-open-costs-errors:

```text
bean-check: booking-open-costs-errors.beancount:10: Too many missing numbers for currency group 'EUR'
bean-check: booking-open-costs-errors.beancount:9: Not enough lots to reduce "-50 AAA {1 USD}": 10 AAA {1 USD, 2026-01-02}
bean-check: booking-open-costs-errors.beancount:17: Cost is negative: "Cost(number=Decimal('-1'), currency='EUR', date=datetime.date(2026, 1, 4), label=None)"
bean-check: booking-open-costs-errors.beancount:16: Not enough lots to reduce "-50 AAA {1 USD}": 10 AAA {1 USD, 2026-01-02}
bean-check: booking-open-costs-errors.beancount:23: Too many missing numbers for currency group 'EUR'
bean-check: booking-open-costs-errors.beancount:33: Failed to categorize posting 1
354006,Assets:S,,10,AAA,1,USD,2026-01-02,,,,6
354006,Assets:Cash,,-10,USD,,,,,,,7
3e8e4c,Assets:X,,5,BBB,-1,EUR,2026-01-04,,,,17
3e8e4c,Assets:Cash,,5,EUR,,,,,,,18
7a5b13,Assets:X,,5,CCC,2,USD,2026-01-04,,,,24
7a5b13,Assets:Cash,,-10,USD,,,,,,,26
a499e8,Assets:S,,1,AAA,2,EUR,2026-01-05,,,,29
a499e8,Assets:Cash,,-2,EUR,,,,,,,30
```

booking-sold-out-two-open-costs:

```text
bean-check: (no output, exit 0)
7a1e81,Assets:Stock,,10,AAA,1,EUR,2026-01-02,,,,5
7a1e81,Assets:Bank,,-10,EUR,,,,,,,6
179013,Assets:Stock,,-10,AAA,1,EUR,2026-01-02,,,,8
179013,Assets:Stock,,-5,AAA,1,EUR,2026-01-04,,,,9
179013,Assets:Bank,,15,EUR,,,,,,,10
```

booking-exact-figures:

```text
bean-check: (no output, exit 0)
13e4b6,Assets:C,,-3000,JPY,,,,,0.006666666666666666666666666667,EUR,6
13e4b6,Assets:C,,-5.00,EUR,,,,,,,7
13e4b6,Assets:X,,10,BBB,2.50000000000000000000000000,EUR,2026-01-02,,,,8
83d6de,Assets:X,,-10,BBB,2.50000000000000000000000000,EUR,2026-01-02,,,,11
83d6de,Assets:C,,25,EUR,,,,,,,12
8c6f64,Assets:S,,-3000,AAA,0.006666666666666666666666666667,EUR,2026-01-04,,,,15
8c6f64,Assets:X,,10,CCC,2.00000000000000000000000000,EUR,2026-01-04,,,,16
27cdd2,Assets:S,,3000,DDD,0.006666666666666666666666666667,EUR,2026-01-05,,,,19
27cdd2,Assets:C,,-20,EUR,,,,,,,20
d6e9b1,Assets:S,,-3000,DDD,0.006666666666666666666666666667,EUR,2026-01-05,,,,23
d6e9b1,Assets:X,,10,EEE,2.00000000000000000000000000,EUR,2026-01-06,,,,24
ba3bbc,Assets:S,,2,FFF,2.00,EUR,2026-01-07,,,,27
ba3bbc,Assets:S,,3,GGG,2,EUR,2026-01-07,,,,28
ba3bbc,Assets:C,,-4.00,EUR,,,,,,,29
ba3bbc,Assets:C,,-6,EUR,,,,,,,30
cf7339,Assets:S,,-2,FFF,2.00,EUR,2026-01-07,,,,33
cf7339,Assets:S,,-3,GGG,2,EUR,2026-01-07,,,,34
cf7339,Assets:C,,10,EUR,,,,,,,35
c034e7,Assets:C,,-2.00,EUR,,,,,,,38
c034e7,Assets:C,,2.00,EUR,,,,,,,39
c034e7,Assets:C,,-6,EUR,,,,,,,40
c034e7,Assets:X,,3,HHH,2,EUR,2026-01-09,,,,41
32c325,Assets:C,,-2.00,EUR,,,,,,,44
32c325,Assets:C,,2.00,EUR,,,,,,,45
32c325,Assets:C,,-6,EUR,,,,,,,46
32c325,Assets:X,,3,III,,,,,2,EUR,47
9a0ae3,Assets:C,,-1234567890123456.55,EUR,,,,,,,50
9a0ae3,Assets:C,,-0.12345678901234567,EUR,,,,,,,51
9a0ae3,Assets:C,,-1,EUR,,,,,,,52
9a0ae3,Assets:X,,1,JJJ,1234567890123457.673456789012,EUR,2026-01-11,,,,53
```

booking-large-figures:

```text
bean-check: (no output, exit 0)
d0e538,Assets:A,,10000000000000000000,AAPL,10000000000000000000,EUR,2026-01-02,,,,5
d0e538,Assets:Cash,,-1.000000000000000000000000000E+38,EUR,,,,,,,6
2e7a06,Assets:B,,10000000000000000000,AAPL,,,,,10000000000000000000,EUR,8
2e7a06,Assets:Cash,,-1.000000000000000000000000000E+38,EUR,,,,,,,9
f5cdba,Assets:A,,5.000000000000000000000000000E+28,EUR,,,,,,,11
f5cdba,Assets:B,,5.000000000000000000000000000E+28,EUR,,,,,,,12
f5cdba,Assets:Cash,,-1.000000000000000000000000000E+29,EUR,,,,,,,13
7f7bc0,Assets:A,,1.524157875323883675019051999E+38,USD,,,,,,,15
7f7bc0,Assets:B,,-1.524157875323883675019051999E+38,USD,,,,,,,16
```

booking-units-rounded:

```text
bean-check: booking-units-rounded.beancount:42: Amount is zero: "0.0 AAA"
bean-check: booking-units-rounded.beancount:47: Amount is zero: "-0.0 AAA"
bean-check: booking-units-rounded.beancount:5: Transaction does not balance: (0.025 EUR)
bean-check: booking-units-rounded.beancount:13: Transaction does not balance: (-0.1 EUR)
bean-check: booking-units-rounded.beancount:24: Transaction does not balance: (-0.10 EUR)
bean-check: booking-units-rounded.beancount:40: Transaction does not balance: (-99.50 EUR)
bean-check: booking-units-rounded.beancount:45: Transaction does not balance: (100.50 EUR)
bean-check: booking-units-rounded.beancount:50: Transaction does not balance: (-99.50 EUR)
0238f0,Assets:S,,2.5,AAA,1,EUR,2026-01-02,,,,6
0238f0,Assets:S,,2.125,AAA,1,EUR,2026-01-02,,,,7
0238f0,Assets:S,,1.50,BBB,1,EUR,2026-01-02,,,,8
0238f0,Assets:S,,3,AAA,1,EUR,2026-01-02,,,,9
0238f0,Assets:X,,30.3,AAA,3,EUR,2026-01-02,,,,10
0238f0,Assets:C,,-100.00,EUR,,,,,,,11
79cd77,Assets:S,,2.5,AAA,,,,,,,14
79cd77,Assets:S,,-2.5,AAA,,,,,,,15
79cd77,Assets:X,,33.3,AAA,3,EUR,2026-01-03,,,,16
79cd77,Assets:C,,-100,EUR,,,,,,,17
ac4660,Assets:S,,2,AAA,1,EUR,2026-01-04,,,,20
ac4660,Assets:X,,32.66666666666666666666666667,AAA,3,EUR,2026-01-04,,,,21
ac4660,Assets:C,,-100.00,EUR,,,,,,,22
bfea90,Assets:S,,33.3,BBB,,,,,3,EUR,25
bfea90,Assets:C,,-100.00,EUR,,,,,,,27
bfea90,Assets:C,,2.0,BBB,,,,,,,26
bfea90,Assets:C,,-2.0,BBB,,,,,,,28
5bb44a,Assets:C,,-100,EUR,,,,,,,32
5bb44a,Assets:C,,100,EUR,,,,,,,33
14183f,Assets:C,,-100,EUR,,,,,,,37
14183f,Assets:C,,100,EUR,,,,,,,38
a73bd4,Assets:S,,0.5,AAA,1,EUR,2026-01-08,,,,41
a73bd4,Assets:X,,0.0,AAA,3000,EUR,2026-01-08,,,,42
a73bd4,Assets:C,,-100.00,EUR,,,,,,,43
19a14c,Assets:S,,0.5,AAA,1,EUR,2026-01-09,,,,46
19a14c,Assets:X,,-0.0,AAA,3000,EUR,2026-01-09,,,,47
19a14c,Assets:C,,100.00,EUR,,,,,,,48
f84821,Assets:S,,0.5,AAA,1,EUR,2026-01-10,,,,51
f84821,Assets:X,,0.0,AAA,,,,,3000,EUR,52
f84821,Assets:C,,-100.00,EUR,,,,,,,53
booking-units-rounded.beancount:42: Amount is zero: "0.0 AAA"
booking-units-rounded.beancount:47: Amount is zero: "-0.0 AAA"
booking-units-rounded.beancount:5: Transaction does not balance: (0.025 EUR)
   2026-01-02 * "the fewest places written for the commodity,whatever another is written with"
     Assets:S      2.5 AAA {1 EUR,2026-01-02}
     Assets:S    2.125 AAA {1 EUR,2026-01-02}
     Assets:S     1.50 BBB {1 EUR,2026-01-02}
     Assets:S        3 AAA {1 EUR,2026-01-02}
     Assets:X     30.3 AAA {3 EUR,2026-01-02}
     Assets:C  -100.00 EUR
booking-units-rounded.beancount:13: Transaction does not balance: (-0.1 EUR)
   2026-01-03 * "plain units and units at a price count too,and the rounded units are weighed"
     Assets:S   2.5 AAA
     Assets:S  -2.5 AAA
     Assets:X  33.3 AAA {3 EUR,2026-01-03}
     Assets:C  -100 EUR
booking-units-rounded.beancount:24: Transaction does not balance: (-0.10 EUR)
   2026-01-05 * "at a price"
     Assets:S     33.3 BBB @ 3 EUR
     Assets:C  -100.00 EUR
     Assets:C      2.0 BBB
     Assets:C     -2.0 BBB
booking-units-rounded.beancount:40: Transaction does not balance: (-99.50 EUR)
   2026-01-08 * "they round to zero at a cost: a row of zero,and an error on its line"
     Assets:S      0.5 AAA {1 EUR,2026-01-08}
     Assets:X      0.0 AAA {3000 EUR,2026-01-08}
     Assets:C  -100.00 EUR
booking-units-rounded.beancount:45: Transaction does not balance: (100.50 EUR)
   2026-01-09 * "a zero with a sign"
     Assets:S     0.5 AAA {1 EUR,2026-01-09}
     Assets:X    -0.0 AAA {3000 EUR,2026-01-09}
     Assets:C  100.00 EUR
booking-units-rounded.beancount:50: Transaction does not balance: (-99.50 EUR)
   2026-01-10 * "rounded to zero at a price: no error for that"
     Assets:S      0.5 AAA {1 EUR,2026-01-10}
     Assets:X      0.0 AAA @ 3000 EUR
     Assets:C  -100.00 EUR
```

booking-price-without-currency:

```text
bean-check: booking-price-without-currency.beancount:39: Failed to categorize posting 1
bean-check: booking-price-without-currency.beancount:45: Failed to categorize posting 1
8b8c55,Assets:Cash,,1000,USD,,,,,,,8
8b8c55,Assets:Lot,,10,AAA,1,USD,2026-01-02,,,,9
8b8c55,Assets:Both,,10,AAA,1,USD,2026-01-02,,,,11
8b8c55,Assets:Two,,10,AAA,1,USD,2026-01-02,,,,12
8b8c55,Assets:C,,-1000,USD,,,,,,,14
8b8c55,Assets:C,,-30,USD,,,,,,,16
8b8c55,Assets:Both,,1000,EUR,,,,,,,10
8b8c55,Assets:Two,,10,AAA,1,EUR,2026-01-02,,,,13
8b8c55,Assets:C,,-1000,EUR,,,,,,,15
8b8c55,Assets:C,,-10,EUR,,,,,,,17
c2c240,Assets:Lot,,5,BBB,,,,,20,USD,20
c2c240,Assets:C,,-100,USD,,,,,,,21
c2c240,Assets:C,,-2,EUR,,,,,,,22
c2c240,Assets:C,,2,EUR,,,,,,,23
4db7b1,Assets:Both,,5,BBB,,,,,20,USD,26
4db7b1,Assets:C,,-100,USD,,,,,,,27
4db7b1,Assets:C,,-2,EUR,,,,,,,28
4db7b1,Assets:C,,2,EUR,,,,,,,29
6cfb36,Assets:Lot,,5,BBB,,,,,20,USD,32
6cfb36,Assets:Lot,,-5,AAA,,,,,2,USD,33
6cfb36,Assets:C,,-90,USD,,,,,,,34
6cfb36,Assets:C,,-2,EUR,,,,,,,35
6cfb36,Assets:C,,2,EUR,,,,,,,36
booking-price-without-currency.beancount:39: Failed to categorize posting 1
   2026-01-07 * "cash held says nothing"
     Assets:Cash     5 BBB @ 20 <class 'beancount.core.number.MISSING'>
     Assets:C     -100 USD
     Assets:C       -2 EUR
     Assets:C        2 EUR
booking-price-without-currency.beancount:45: Failed to categorize posting 1
   2026-01-08 * "nor do lots at two currencies"
     Assets:Two     5 BBB @ 20 <class 'beancount.core.number.MISSING'>
     Assets:C    -100 USD
     Assets:C      -2 EUR
     Assets:C       2 EUR
```

booking-refusals-after-errors:

```text
bean-check: booking-refusals-after-errors.beancount:11: Total price on a posting without units: 10 EUR.
bean-check: booking-refusals-after-errors.beancount:7: Too many missing numbers for currency group 'EUR'
bean-check: booking-refusals-after-errors.beancount:9: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR, 2026-01-02}
bean-check: booking-refusals-after-errors.beancount:13: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR, 2026-01-02}
bean-check: booking-refusals-after-errors.beancount:17: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR, 2026-01-02}
bean-check: booking-refusals-after-errors.beancount:21: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR, 2026-01-02}
c65f7d,Assets:S,,10,AAA,1,EUR,2026-01-02,,,,4
c65f7d,Assets:C,,-10,EUR,,,,,,,5
booking-refusals-after-errors.beancount:11: Total price on a posting without units: 10 EUR.
booking-refusals-after-errors.beancount:7: Too many missing numbers for currency group 'EUR'
booking-refusals-after-errors.beancount:9: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR,2026-01-02}
   2026-01-04 * "a total price on units left out"
     Assets:S      -50 AAA {}
     Assets:C          AAA
     Assets:C  -100.00 EUR
booking-refusals-after-errors.beancount:13: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR,2026-01-02}
   2026-01-05 * "no units at a total,beside too few lots"
     Assets:S    0 BBB {0 # 10 EUR}
     Assets:S  -50 AAA {}
     Assets:C    5 EUR
booking-refusals-after-errors.beancount:17: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR,2026-01-02}
   2026-01-06 * "a price to work out next to a cost,beside too few lots"
     Assets:S    5 BBB {1 EUR} @  EUR
     Assets:S  -50 AAA {}
     Assets:C    5 EUR
booking-refusals-after-errors.beancount:21: Not enough lots to reduce "-50 AAA {}": 10 AAA {1 EUR,2026-01-02}
   2026-01-07 * "too few lots"
     Assets:S  -50 AAA {}
     Assets:C    5 EUR
```

booking-group-order:

```text
bean-check: booking-group-order.beancount:32: Too many missing numbers for currency group 'EUR'
bean-check: booking-group-order.beancount:36: Too many missing numbers for currency group 'EUR'
bean-check: booking-group-order.beancount:40: Not enough lots to reduce "-50 AAA {}": 5 AAA {1 EUR, 2026-01-02}
bean-check: booking-group-order.beancount', 'lineno': 42})" against balance (5 BBB {1 USD, 2026-01-02}, 2 CCC {4 EUR, 2026-01-05})
f261b1,Assets:S,,10,AAA,1,EUR,2026-01-02,,,,6
f261b1,Assets:C,,-10,EUR,,,,,,,8
f261b1,Assets:X,,10,BBB,1,USD,2026-01-02,,,,7
f261b1,Assets:C,,-10,USD,,,,,,,9
c6a8b9,Assets:C,,-5,EUR,,,,,,,15
c6a8b9,Assets:C,,5,EUR,,,,,,,16
c6a8b9,Assets:C,,-3,USD,,,,,,,13
c6a8b9,Assets:C,,3,USD,,,,,,,14
00e057,Assets:C,,-3,USD,,,,,,,22
00e057,Assets:C,,3,USD,,,,,,,23
00e057,Assets:C,,-5,EUR,,,,,,,20
00e057,Assets:C,,5,EUR,,,,,,,21
0105f6,Assets:C,,5,USD,,,,,,,26
0105f6,Assets:X,,-5,BBB,1,USD,2026-01-02,,,,27
0105f6,Assets:C,,-3,EUR,,,,,,,26
0105f6,Assets:S,,-5,AAA,1,EUR,2026-01-02,,,,28
0105f6,Assets:X,,2,CCC,4,EUR,2026-01-05,,,,29
eec673,Assets:C,,2,GBP,,,,,,,43
eec673,Assets:C,,-2,GBP,,,,,,,44
booking-group-order.beancount:32: Too many missing numbers for currency group 'EUR'
booking-group-order.beancount:36: Too many missing numbers for currency group 'EUR'
booking-group-order.beancount:40: Not enough lots to reduce "-50 AAA {}": 5 AAA {1 EUR,2026-01-02}
   2026-01-08 * "too few lots,beside an elided posting in three currencies"
     Assets:S  -50 AAA {}
     Assets:X   -5 BBB {5 USD}
     Assets:C    2 GBP
     Assets:C
booking-group-order.beancount:40: No position matches "Posting(account='Assets:X',units=-5 BBB,cost=CostSpec(number_per=Decimal('5'),number_total=None,currency='USD',date=None,label=None,merge=False),price=None,flag=None,meta={'filename': '…/booking-group-order.beancount','lineno': 42})" against balance (5 BBB {1 USD,2026-01-02},2 CCC {4 EUR,2026-01-05})
   2026-01-08 * "too few lots,beside an elided posting in three currencies"
     Assets:S  -50 AAA {}
     Assets:X   -5 BBB {5 USD}
     Assets:C    2 GBP
     Assets:C
```

booking-zero-units-total-price:

```text
bean-check: booking-zero-units-total-price.beancount:14: Could not resolve units currency
bean-check: booking-zero-units-total-price.beancount:18: Could not resolve units currency
bean-check: booking-zero-units-total-price.beancount:22: Too many missing numbers for currency group 'EUR'
d81886,Assets:S,,10,AAA,1,EUR,2026-01-02,,,,6
d81886,Assets:C,,-10,EUR,,,,,,,7
1d31c4,Assets:X,,0,BBB,,,,,0,EUR,10
booking-zero-units-total-price.beancount:14: Could not resolve units currency
   2026-01-04 * "nothing held says no commodity,whatever the cost or price names"
     Assets:X   <class 'beancount.core.number.MISSING'> {}
     Assets:C                               5 EUR
booking-zero-units-total-price.beancount:18: Could not resolve units currency
   2026-01-05 * "also with a price alone"
     Assets:X   <class 'beancount.core.number.MISSING'> @  EUR
     Assets:C                               5 EUR
booking-zero-units-total-price.beancount:22: Too many missing numbers for currency group 'EUR'
```

booking-none-cancelled:

```text
bean-check: booking-none-cancelled.beancount:25: Failed to categorize posting 1
bean-check: booking-none-cancelled.beancount:31: Failed to categorize posting 1
c4f6fc,Assets:S,,5,AAA,3,GBP,2026-01-02,,,,8
c4f6fc,Assets:T,,5,AAA,3,GBP,2026-01-02,,,,9
c4f6fc,Assets:C,,-30,GBP,,,,,,,10
94ab73,Assets:S,,-5,AAA,3,GBP,2026-01-02,,,,13
94ab73,Assets:C,,15,GBP,,,,,,,14
fe969e,Assets:T,,-6,AAA,3,GBP,2026-01-02,,,,17
fe969e,Assets:C,,18,GBP,,,,,,,18
a96764,Assets:U,,5,AAA,3,GBP,2026-01-04,,,,21
a96764,Assets:U,,-5,AAA,3,GBP,2026-01-04,,,,22
d4b7e6,Assets:T,,1,BBB,,,,,20,GBP,37
d4b7e6,Assets:C,,-20,GBP,,,,,,,38
d4b7e6,Assets:C,,-7,EUR,,,,,,,39
d4b7e6,Assets:X,,7,EUR,,,,,,,40
booking-none-cancelled.beancount:25: Failed to categorize posting 1
   2026-01-05 * "no commodity is held,so none to take for a price alone"
     Assets:S    1 BBB @ 20 <class 'beancount.core.number.MISSING'>
     Assets:C  -20 GBP
     Assets:C   -7 EUR
     Assets:X    7 EUR
booking-none-cancelled.beancount:31: Failed to categorize posting 1
   2026-01-06 * "nor after buying and selling in one"
     Assets:U    1 BBB @ 20 <class 'beancount.core.number.MISSING'>
     Assets:C  -20 GBP
     Assets:C   -7 EUR
     Assets:X    7 EUR
```

booking-negative-total-units-left-out:

```text
bean-check: bug-negative-prices for workaround)
bean-check: booking-negative-total-units-left-out.beancount:5: Total price on a posting without units: 10 EUR.
bean-check: booking-negative-total-units-left-out.beancount:9: Total price on a posting without units: 0 EUR.
bean-check: bug-negative-prices for workaround)
bean-check: booking-negative-total-units-left-out.beancount:13: Total price on a posting without units: 10 <class 'beancount.core.number.MISSING'>.
bean-check: bug-negative-prices for workaround)
bean-check: booking-negative-total-units-left-out.beancount:17: Total price on a posting without units: 10 EUR.
bean-check: booking-negative-total-units-left-out.beancount:4: Transaction does not balance: (-10 EUR)
bean-check: booking-negative-total-units-left-out.beancount:8: Transaction does not balance: (-10 EUR)
bean-check: booking-negative-total-units-left-out.beancount:12: Transaction does not balance: (-10 EUR)
02f540,Assets:C,,-10,EUR,,,,,,,6
dcf36c,Assets:C,,-10,EUR,,,,,,,10
b8c59a,Assets:C,,-10,EUR,,,,,,,14
55f1a7,Assets:S,,10,EUR,,,,,,,17
55f1a7,Assets:C,,-10,EUR,,,,,,,18
booking-negative-total-units-left-out.beancount:5: Negative prices are not allowed: -10 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)
booking-negative-total-units-left-out.beancount:5: Total price on a posting without units: 10 EUR.
booking-negative-total-units-left-out.beancount:9: Total price on a posting without units: 0 EUR.
booking-negative-total-units-left-out.beancount:13: Negative prices are not allowed: -10 <class 'beancount.core.number.MISSING'> (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)
booking-negative-total-units-left-out.beancount:13: Total price on a posting without units: 10 <class 'beancount.core.number.MISSING'>.
booking-negative-total-units-left-out.beancount:17: Negative prices are not allowed: -10 EUR (see http://furius.ca/beancount/doc/bug-negative-prices for workaround)
booking-negative-total-units-left-out.beancount:17: Total price on a posting without units: 10 EUR.
booking-negative-total-units-left-out.beancount:4: Transaction does not balance: (-10 EUR)
   2026-01-02 * "a negative total price on units left out has two things wrong with it"
     Assets:C  -10 EUR
booking-negative-total-units-left-out.beancount:8: Transaction does not balance: (-10 EUR)
   2026-01-03 * "minus nothing is not negative"
     Assets:C  -10 EUR
booking-negative-total-units-left-out.beancount:12: Transaction does not balance: (-10 EUR)
   2026-01-04 * "also with no currency after the number"
     Assets:C  -10 EUR
```

booking-commodity-nothing-says:

```text
bean-check: booking-commodity-nothing-says.beancount:13: You may not have more than one auto-posting per currency
bean-check: booking-commodity-nothing-says.beancount:11: Could not resolve units currency
bean-check: booking-commodity-nothing-says.beancount:17: Could not resolve units currency
bean-check: booking-commodity-nothing-says.beancount:21: Could not resolve units currency
bean-check: booking-commodity-nothing-says.beancount:25: Failed to categorize posting 1
bean-check: booking-commodity-nothing-says.beancount:27: Could not resolve units currency
cd6654,Assets:S,,2,AAA,4,EUR,2026-01-02,,,,7
cd6654,Assets:C,,-8,EUR,,,,,,,8
booking-commodity-nothing-says.beancount:13: You may not have more than one auto-posting per currency
   2026-01-06 * "two elided postings are said before a commodity nothing gives"
     Assets:X   <class 'beancount.core.number.MISSING'> {10 EUR}
     Income:G
     Assets:C
booking-commodity-nothing-says.beancount:11: Could not resolve units currency
   2026-01-06 * "two elided postings are said before a commodity nothing gives"
     Assets:X   <class 'beancount.core.number.MISSING'> {10 EUR}
     Income:G
     Assets:C
booking-commodity-nothing-says.beancount:17: Could not resolve units currency
   2026-01-07 * "units need a commodity too,asked for before anything is booked"
     Assets:S                              -50 AAA {}
     Assets:X  7 <class 'beancount.core.number.MISSING'> {}
     Assets:C                              -10 EUR
booking-commodity-nothing-says.beancount:21: Could not resolve units currency
   2026-01-08 * "zero units as well"
     Assets:X  0 <class 'beancount.core.number.MISSING'> {}
     Assets:C                              -10 EUR
booking-commodity-nothing-says.beancount:25: Failed to categorize posting 1
   2026-01-09 * "of two such postings the first written is blamed"
     Assets:X                          -0.125 AAA {}
     Assets:C                           -3000 JPY @ 33.33 EUR
     Assets:X   <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C                              -2 USD
     Assets:X                               2 USD
booking-commodity-nothing-says.beancount:27: Could not resolve units currency
   2026-01-09 * "of two such postings the first written is blamed"
     Assets:X                          -0.125 AAA {}
     Assets:C                           -3000 JPY @ 33.33 EUR
     Assets:X   <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C                              -2 USD
     Assets:X                               2 USD
```

booking-commodity-from-account:

```text
bean-check: (no output, exit 0)
202309,Assets:S,,5,AAA,4,EUR,2026-01-02,,,,7
202309,Assets:T,,5,BBB,4,EUR,2026-01-02,,,,8
202309,Assets:C,,-40,EUR,,,,,,,9
680539,Assets:S,,7,AAA,2,EUR,2026-01-03,,,,12
680539,Assets:S,,1,AAA,10,EUR,2026-01-03,,,,13
680539,Assets:S,,-1,AAA,4,EUR,2026-01-02,,,,14
680539,Assets:C,,-20,EUR,,,,,,,15
e0a593,Assets:S,,7,AAA,2,EUR,2026-01-04,,,,18
e0a593,Assets:T,,1,BBB,10,EUR,2026-01-04,,,,19
e0a593,Assets:C,,-24,EUR,,,,,,,20
878da4,Assets:S,,2,AAA,,,,,5,EUR,23
878da4,Assets:T,,3,BBB,,,,,1,EUR,24
878da4,Assets:C,,-10,EUR,,,,,,,25
878da4,Assets:C,,-3,EUR,,,,,,,26
12f1bb,Assets:T,,-2,BBB,4,EUR,2026-01-02,,6,EUR,29
12f1bb,Assets:C,,12,EUR,,,,,,,30
12f1bb,Income:G,,-4,EUR,,,,,,,31
a4e733,Assets:S,,5,CCC,1,EUR,2026-01-07,,,,34
a4e733,Assets:S,,7,AAA,2,EUR,2026-01-07,,,,35
a4e733,Assets:C,,-19,EUR,,,,,,,36
```

booking-residual-in-posting-order:

```text
bean-check: booking-residual-in-posting-order.beancount:5: Transaction does not balance: (-0.00000000000000000000000001 USD)
bean-check: booking-residual-in-posting-order.beancount:10: Transaction does not balance: (-0.00000000000000000000000001 USD)
bean-check: booking-residual-in-posting-order.beancount:20: Transaction does not balance: (-0.00000000000000000000000001 USD)
bean-check: booking-residual-in-posting-order.beancount:25: Transaction does not balance: (-0.00000000000000000000000001 USD)
bean-check: booking-residual-in-posting-order.beancount:31: Transaction does not balance: (-0.00000000000000000000000001 USD)
9ce480,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,6
9ce480,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,7
9ce480,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,8
9e28f5,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,11
9e28f5,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,12
9e28f5,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,13
863938,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,16
863938,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,17
863938,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,18
66ea0b,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,21
66ea0b,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,22
66ea0b,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,23
31e81b,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,26
31e81b,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,27
31e81b,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,28
31e81b,Assets:C,,-99.99999999999999999999999999,EUR,,,,,,,26
31e81b,Assets:X,,0.99,DDD,101.0101010101010101010101010,EUR,2026-01-04,,,,29
1cb20f,Assets:X,,5,USD,,,,,,,32
1cb20f,Assets:X,,-5,USD,,,,,,,33
1cb20f,Assets:C,,-100.0000098400000000000000000,USD,,,,,,,34
1cb20f,Assets:S,,8,BBB,0.00000123,USD,2026-01-04,,,,35
1cb20f,Assets:S,,0.99,CCC,101.0101010101010101010101010,USD,2026-01-04,,,,36
booking-residual-in-posting-order.beancount:5: Transaction does not balance: (-0.00000000000000000000000001 USD)
   2026-01-04 * "the elided amount written first: left over at the 28th digit"
     Assets:C  -100.0000098400000000000000000 USD
     Assets:S                               8 BBB {0.00000123 USD,2026-01-04}
     Assets:S                            0.99 CCC {101.0101010101010101010101010 USD,2026-01-04}
booking-residual-in-posting-order.beancount:10: Transaction does not balance: (-0.00000000000000000000000001 USD)
   2026-01-04 * "written between"
     Assets:S                               8 BBB {0.00000123 USD,2026-01-04}
     Assets:C  -100.0000098400000000000000000 USD
     Assets:S                            0.99 CCC {101.0101010101010101010101010 USD,2026-01-04}
booking-residual-in-posting-order.beancount:20: Transaction does not balance: (-0.00000000000000000000000001 USD)
   2026-01-04 * "so does a currency written alone"
     Assets:C  -100.0000098400000000000000000 USD
     Assets:S                            0.99 CCC {101.0101010101010101010101010 USD,2026-01-04}
     Assets:S                               8 BBB {0.00000123 USD,2026-01-04}
booking-residual-in-posting-order.beancount:25: Transaction does not balance: (-0.00000000000000000000000001 USD)
   2026-01-04 * "one of two currencies an elided posting stands for"
     Assets:C  -100.0000098400000000000000000 USD
     Assets:S                               8 BBB {0.00000123 USD,2026-01-04}
     Assets:S                            0.99 CCC {101.0101010101010101010101010 USD,2026-01-04}
     Assets:C  -99.99999999999999999999999999 EUR
     Assets:X                            0.99 DDD {101.0101010101010101010101010 EUR,2026-01-04}
booking-residual-in-posting-order.beancount:31: Transaction does not balance: (-0.00000000000000000000000001 USD)
   2026-01-04 * "a sum which reaches zero on the way starts again there"
     Assets:X                               5 USD
     Assets:X                              -5 USD
     Assets:C  -100.0000098400000000000000000 USD
     Assets:S                               8 BBB {0.00000123 USD,2026-01-04}
     Assets:S                            0.99 CCC {101.0101010101010101010101010 USD,2026-01-04}
```

booking-commodity-blamed:

```text
bean-check: booking-commodity-blamed.beancount:8: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:7: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:13: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:12: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:17: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:19: Could not resolve units currency
bean-check: booking-commodity-blamed.beancount:18: Could not resolve units currency
booking-commodity-blamed.beancount:8: Could not resolve units currency
   2026-01-04 * "the one written second: the first one's group is inferred"
     Assets:S  1 <class 'beancount.core.number.MISSING'> {2}
     Assets:X  3 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C
booking-commodity-blamed.beancount:7: Could not resolve units currency
   2026-01-04 * "the one written second: the first one's group is inferred"
     Assets:S  1 <class 'beancount.core.number.MISSING'> {2}
     Assets:X  3 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C
booking-commodity-blamed.beancount:13: Could not resolve units currency
   2026-01-05 * "with prices"
     Assets:S  1 <class 'beancount.core.number.MISSING'> @ 2 <class 'beancount.core.number.MISSING'>
     Assets:X  3 <class 'beancount.core.number.MISSING'> @ 2 EUR
     Assets:C
booking-commodity-blamed.beancount:12: Could not resolve units currency
   2026-01-05 * "with prices"
     Assets:S  1 <class 'beancount.core.number.MISSING'> @ 2 <class 'beancount.core.number.MISSING'>
     Assets:X  3 <class 'beancount.core.number.MISSING'> @ 2 EUR
     Assets:C
booking-commodity-blamed.beancount:17: Could not resolve units currency
   2026-01-06 * "all name their currency: the groups in the order first named"
     Assets:X  3 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:Y  1 <class 'beancount.core.number.MISSING'> {2 USD}
     Assets:S  1 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C                               -8 EUR
     Assets:C                               -2 USD
booking-commodity-blamed.beancount:19: Could not resolve units currency
   2026-01-06 * "all name their currency: the groups in the order first named"
     Assets:X  3 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:Y  1 <class 'beancount.core.number.MISSING'> {2 USD}
     Assets:S  1 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C                               -8 EUR
     Assets:C                               -2 USD
booking-commodity-blamed.beancount:18: Could not resolve units currency
   2026-01-06 * "all name their currency: the groups in the order first named"
     Assets:X  3 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:Y  1 <class 'beancount.core.number.MISSING'> {2 USD}
     Assets:S  1 <class 'beancount.core.number.MISSING'> {2 EUR}
     Assets:C                               -8 EUR
     Assets:C                               -2 USD
```

booking-whole-lot-digits:

```text
bean-check: (no output, exit 0)
ebc308,Assets:F,,2.00,AAA,1,USD,2026-01-02,,,,8
ebc308,Assets:F,,3.0,AAA,2,USD,2026-01-02,,,,9
ebc308,Assets:F,,4,AAA,3,USD,2026-01-02,,,,10
ebc308,Assets:H,,5.00,AAA,1,USD,2026-01-02,,,,11
ebc308,Assets:S,,-2,AAA,1,USD,2026-01-02,,,,12
ebc308,Assets:C,,-23.00,USD,,,,,,,13
e8fe16,Assets:F,,-2.00,AAA,1,USD,2026-01-02,,,,16
e8fe16,Assets:F,,-3.0,AAA,2,USD,2026-01-02,,,,16
e8fe16,Assets:C,,8.00,USD,,,,,,,17
2debc4,Assets:H,,-2.0,AAA,1,USD,2026-01-02,,,,20
2debc4,Assets:H,,-3.00,AAA,1,USD,2026-01-02,,,,21
2debc4,Assets:C,,5.00,USD,,,,,,,22
f4a7e7,Assets:S,,2,AAA,1,USD,2026-01-02,,,,25
f4a7e7,Assets:C,,-2,USD,,,,,,,26
2e0013,Assets:F,,-1.000,AAA,3,USD,2026-01-02,,,,29
2e0013,Assets:C,,3.000,USD,,,,,,,30
9946e5,Assets:M,,5.00,AAA,1,USD,2026-01-07,,,,33
9946e5,Assets:C,,-5.00,USD,,,,,,,35
9946e5,Assets:M,,-9,AAA,,,,,,,34
9946e5,Assets:C,,9.00,AAA,,,,,,,35
8317b1,Assets:M,,5.00,AAA,1,USD,2026-01-07,,,,38
8317b1,Assets:C,,-5.00,USD,,,,,,,39
e87c2c,Assets:M,,-10.00,AAA,1,USD,2026-01-07,,,,42
e87c2c,Assets:C,,10.00,USD,,,,,,,43
```

booking-lot-cost-digits:

```text
bean-check: (no output, exit 0)
52deb9,Assets:A,,5,AAA,7.00,EUR,2026-01-02,,,,16
52deb9,Assets:B,,5,AAA,7.00,EUR,2026-01-02,,,,17
52deb9,Assets:D,,5,AAA,7.00,EUR,2026-01-02,,,,18
52deb9,Assets:E,,5,AAA,7.00,EUR,2026-01-02,,,,19
52deb9,Assets:F,,5,AAA,7.00,EUR,2026-01-02,,,,20
52deb9,Assets:G,,5,AAA,7.00,EUR,2026-01-02,,,,21
52deb9,Assets:H,,5,AAA,7.00,EUR,2026-01-02,,,,22
52deb9,Assets:I,,-5,AAA,7.00,EUR,2026-01-02,,,,23
52deb9,Assets:Q,,2,AAA,7.00,EUR,2026-01-02,,,,24
52deb9,Assets:Q,,2,AAA,8.00,EUR,2026-01-02,,,,25
52deb9,Assets:N,,5,AAA,7.00,EUR,2026-01-02,,,,26
52deb9,Assets:C,,-275.00,EUR,,,,,,,27
49190a,Assets:A,,1,AAA,7.0000,EUR,2026-01-02,,,,30
49190a,Assets:C,,-7.0000,EUR,,,,,,,31
1e1dcf,Assets:B,,1,AAA,7.0000,EUR,2026-01-02,,,,34
1e1dcf,Assets:C,,-7.0000,EUR,,,,,,,35
ddf959,Assets:B,,1,AAA,7.000,EUR,2026-01-02,,,,37
ddf959,Assets:C,,-7.000,EUR,,,,,,,38
a329a4,Assets:B,,1,AAA,7.0,EUR,2026-01-02,,,,40
a329a4,Assets:C,,-7.0,EUR,,,,,,,41
912138,Assets:D,,-1,AAA,7.00,EUR,2026-01-02,,,,44
912138,Assets:C,,7.00,EUR,,,,,,,45
39e307,Assets:E,,1,AAA,7.0000,EUR,2026-01-02,,,,48
39e307,Assets:E,,-1,AAA,7.00,EUR,2026-01-02,,,,49
0d481e,Assets:F,,-1,AAA,7.00,EUR,2026-01-02,,,,53
0d481e,Assets:F,,1,AAA,7.0000,EUR,2026-01-02,,,,54
d53d86,Assets:G,,1,AAA,7.0000,EUR,2026-01-02,,,,58
d53d86,Assets:G,,-1,AAA,7.00,EUR,2026-01-02,,,,59
d53d86,Assets:G,,1,AAA,7.0,EUR,2026-01-02,,,,60
d53d86,Assets:C,,-7.0,EUR,,,,,,,61
7f9c8a,Assets:H,,2,AAA,7.0000,EUR,2026-01-02,,,,64
7f9c8a,Assets:H,,-5,AAA,7.00,EUR,2026-01-02,,,,65
7f9c8a,Assets:C,,21.0000,EUR,,,,,,,66
8836b3,Assets:I,,-1,AAA,7.0000,EUR,2026-01-02,,,,69
8836b3,Assets:C,,7.0000,EUR,,,,,,,70
225c5b,Assets:J,,1,AAA,7.00,EUR,2026-01-02,,,,73
225c5b,Assets:J,,1,AAA,7.0000,EUR,2026-01-02,,,,74
225c5b,Assets:C,,-14.0000,EUR,,,,,,,75
a10bc4,Assets:Q,,1,AAA,7.0000,EUR,2026-01-02,,,,78
a10bc4,Assets:Q,,1,AAA,8.0,EUR,2026-01-02,,,,79
a10bc4,Assets:C,,-15.0000,EUR,,,,,,,80
715075,Assets:N,,-1,AAA,7.0000,EUR,2026-01-02,,,,83
715075,Assets:C,,7.0000,EUR,,,,,,,84
d37ed5,Assets:N,,1,AAA,7.000,EUR,2026-01-02,,,,86
d37ed5,Assets:C,,-7.000,EUR,,,,,,,87
9def1e,Assets:W,,2,BBB,7.00000,EUR,2026-01-02,,,,90
9def1e,Assets:W,,1,BBB,7.00,EUR,2026-01-02,,,,91
9def1e,Assets:C,,-21.00000,EUR,,,,,,,92
7246c5,Assets:W,,1,CCC,7.00,EUR,2026-01-02,,,,95
7246c5,Assets:W,,2,CCC,7.00000,EUR,2026-01-02,,,,96
7246c5,Assets:C,,-21.00000,EUR,,,,,,,97
984c56,Assets:A,,-1,AAA,7.0000,EUR,2026-01-02,,,,100
984c56,Assets:B,,-1,AAA,7.0,EUR,2026-01-02,,,,101
984c56,Assets:D,,-1,AAA,7.00,EUR,2026-01-02,,,,102
984c56,Assets:E,,-1,AAA,7.00,EUR,2026-01-02,,,,103
984c56,Assets:F,,-1,AAA,7.0000,EUR,2026-01-02,,,,104
984c56,Assets:G,,-1,AAA,7.0,EUR,2026-01-02,,,,105
984c56,Assets:H,,-1,AAA,7.00,EUR,2026-01-02,,,,106
984c56,Assets:I,,1,AAA,7.0000,EUR,2026-01-02,,,,107
984c56,Assets:J,,-1,AAA,7.0000,EUR,2026-01-02,,,,108
984c56,Assets:Q,,-3,AAA,7.0000,EUR,2026-01-02,,,,109
984c56,Assets:Q,,-1,AAA,8.0,EUR,2026-01-02,,,,109
984c56,Assets:N,,-1,AAA,7,EUR,2026-01-02,,,,110
984c56,Assets:W,,-1,BBB,7.00,EUR,2026-01-02,,,,111
984c56,Assets:W,,-1,CCC,7.00000,EUR,2026-01-02,,,,112
984c56,Assets:C,,99.00000,EUR,,,,,,,113
```

booking-tolerance-without-currency:

```text
bean-check: booking-tolerance-without-currency.beancount:33: Transaction does not balance: (-0.0001 USD)
bean-check: booking-tolerance-without-currency.beancount:43: Transaction does not balance: (-0.02 CCC)
bean-check: booking-tolerance-without-currency.beancount:49: Transaction does not balance: (-0.02 CCC)
effa39,Assets:S,,100.00,USD,,,,,,,7
effa39,Assets:T,,2.00,AAA,1,USD,2026-01-02,,,,8
effa39,Assets:T,,9,AAA,2,USD,2026-01-02,,,,9
effa39,Assets:C,,-120.00,USD,,,,,,,10
b57672,Assets:S,,-20.55,USD,,,,,1,EUR,13
b57672,Assets:C,,20.55,EUR,,,,,,,14
b57672,Assets:X,,3,BBB,3.3333,USD,2026-01-04,,,,15
b57672,Assets:X,,-10,USD,,,,,,,16
68ebd5,Assets:X,,3,BBB,3.3333,USD,2026-01-05,,,,19
68ebd5,Assets:C,,-10.00,USD,,,,,,,20
8b6243,Assets:X,,3,BBB,3.3333,USD,2026-01-06,,,,23
8b6243,Assets:C,,-5.002,USD,,,,,,,24
8b6243,Assets:C,,-5.00,USD,,,,,,,25
f1ec40,Assets:T,,-2.00,AAA,1,USD,2026-01-02,,,,28
f1ec40,Assets:T,,-3.00,AAA,2,USD,2026-01-02,,,,28
f1ec40,Assets:C,,8,USD,,,,,,,29
f1ec40,Assets:X,,2,AAA,,,,,,,30
f1ec40,Assets:X,,-2.002,AAA,,,,,,,31
9f33b4,Assets:X,,3,BBB,3.3333,USD,2026-01-08,,,,34
9f33b4,Assets:C,,-10,USD,,,,,,,35
9e8a22,Assets:S,,-20.555,USD,,,,,1,EUR,38
9e8a22,Assets:C,,20.555,EUR,,,,,,,39
9e8a22,Assets:X,,3,BBB,3.3333,USD,2026-01-09,,,,40
9e8a22,Assets:X,,-9.9999,USD,,,,,,,41
40dc89,Assets:X,,2.5,CCC,2,USD,2026-01-10,,,,44
40dc89,Assets:C,,-5,USD,,,,,,,45
40dc89,Assets:X,,2,CCC,,,,,,,46
40dc89,Assets:X,,-2.02,CCC,,,,,,,47
e7a7e7,Assets:X,,2.5,CCC,,,,,2,USD,50
e7a7e7,Assets:C,,-5,USD,,,,,,,51
e7a7e7,Assets:X,,2,CCC,,,,,,,52
e7a7e7,Assets:X,,-2.02,CCC,,,,,,,53
booking-tolerance-without-currency.beancount:33: Transaction does not balance: (-0.0001 USD)
   2026-01-08 * "integers give no places"
     Assets:X    3 BBB {3.3333 USD,2026-01-08}
     Assets:C  -10 USD
booking-tolerance-without-currency.beancount:43: Transaction does not balance: (-0.02 CCC)
   2026-01-10 * "a posting with a number worked out does not count,whatever it writes"
     Assets:X    2.5 CCC {2 USD,2026-01-10}
     Assets:C     -5 USD
     Assets:X      2 CCC
     Assets:X  -2.02 CCC
booking-tolerance-without-currency.beancount:49: Transaction does not balance: (-0.02 CCC)
   2026-01-11 * "nor does one with its price worked out"
     Assets:X    2.5 CCC @ 2 USD
     Assets:C     -5 USD
     Assets:X      2 CCC
     Assets:X  -2.02 CCC
```

booking-lots-keep-their-places:

```text
bean-check: (no output, exit 0)
3a2da4,Assets:A,,3,AAA,1,USD,2026-01-02,,,,7
3a2da4,Assets:A,,2,AAA,2,USD,2026-01-02,,,,8
3a2da4,Assets:B,,3,AAA,1,USD,2026-01-02,,,,9
3a2da4,Assets:B,,2,AAA,2,USD,2026-01-02,,,,10
3a2da4,Assets:D,,-3,AAA,1,USD,2026-01-02,,,,11
3a2da4,Assets:D,,-2,AAA,2,USD,2026-01-02,,,,12
3a2da4,Assets:C,,-7,USD,,,,,,,13
c6bbed,Assets:A,,7,AAA,1,USD,2026-01-02,,,,16
c6bbed,Assets:A,,-3,AAA,1,USD,2026-01-02,,,,17
c6bbed,Assets:C,,-4,USD,,,,,,,18
20ef73,Assets:B,,-3,AAA,1,USD,2026-01-02,,,,21
20ef73,Assets:B,,7,AAA,1,USD,2026-01-02,,,,22
20ef73,Assets:C,,-4,USD,,,,,,,23
ef5cf7,Assets:D,,-7,AAA,1,USD,2026-01-02,,,,26
ef5cf7,Assets:D,,3,AAA,1,USD,2026-01-02,,,,27
ef5cf7,Assets:C,,4,USD,,,,,,,28
7b1a34,Assets:A,,-7,AAA,1,USD,2026-01-02,,,,31
7b1a34,Assets:A,,-2,AAA,2,USD,2026-01-02,,,,31
7b1a34,Assets:B,,-2,AAA,2,USD,2026-01-02,,,,32
7b1a34,Assets:B,,-7,AAA,1,USD,2026-01-02,,,,32
7b1a34,Assets:D,,7,AAA,1,USD,2026-01-02,,,,33
7b1a34,Assets:D,,2,AAA,2,USD,2026-01-02,,,,33
7b1a34,Assets:C,,11,USD,,,,,,,34
```
