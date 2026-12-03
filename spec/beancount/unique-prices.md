# `plugin "beancount.plugins.unique_prices"`

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-03.

Status: built (`tests/beancount_unique_prices.rs`; the harness compares the probes and the sets, and the fuzzer switches the plugin on). This note settles which price
entries the plugin compares, when two of them disagree, how many errors it makes, which entry each points at, what it
changes (nothing), how `implicit_prices` lines written around it change what it sees, and where its errors stand among
the others. ledgermill's finding is `disagreeing-prices` (an error); a configuration string stays refused by name
(`unsupported-syntax`, `details.construct = "plugin"`, auto-accounts.md, refused.md).

One limit of ledgermill, not of the plugin: a number of more than 22 characters is refused whole (number-expressions.md),
so the 28- and 32-place pairs of `unique-prices-places.beancount` make ledgermill refuse that journal (`number-too-large`)
where the reference reports them.

## Rule

The plugin reports the days on which one pair of currencies has **two different rates**. It reports and changes nothing
else.

### The plugin line

`plugin "beancount.plugins.unique_prices"` at the margin switches the check on.

- **It runs once per line**, in place among the other plugin lines (see "Where it stands"). Three lines (one with a
  comment, one with a tab, one at the end of the file) report every disagreement three times, the same errors in the same
  order each time (`unique-prices-twice.beancount`).
- **In a set of several files only the root's line counts**, as for every plugin (several-files.md): the root with the
  line checks the price entries of every file of the set; a line in an included file runs nothing, so a root with no line
  reports nothing even when an included file has one (`several-files/unique-prices-a`, `-b`, `-c`).
- **A configuration string is refused.** Any string, an empty one included, makes the reference fail to apply the
  plugin: `<load>:0: Error applying plugin "beancount.plugins.unique_prices":` (a Python traceback follows it, which
  `run-ref.sh` replaces by a marker), no disagreement is reported, and the prices table is that of the journal. Tried
  with text (`"abc"`), `""`, `"{}"`, `"{'a': 1}"`, `"5"` and `"[]"` (`probes/refused/unique-prices-config-*`). So the
  module takes no configuration, as `noduplicates` and `sellgains` do (noduplicates.md), and ledgermill refuses it by name.

### Which entries it compares

The `price` entries of the ledger **at the point of its plugin line**: the `price` directives of every file, and the
entries that `implicit_prices` lines written **before** it have added (the next section). Nothing else is read: no
transaction, no posting price annotation or cost on its own, no other kind of directive. Metadata under a directive
changes nothing (`unique-prices-metadata.beancount`: a directive with `note:` under it is compared like one without).

The entries are taken **in the order of the walk of check-order.md**: by date, then by line, a line shared by two files in
file order (several-files.md). That order decides which entry an error points at and in which order the errors come.

### Two entries disagree

Entries are **grouped by date, priced commodity and quote currency**. Two entries are in one group when the date, the
commodity (`BTC` in `price BTC 100 EUR`) and the currency of the amount (`EUR`) are the same.

- A pair in **both directions** is two groups: `price AAA 2 BBB` and `price BBB 0.5 AAA` on one day make no error
  (`unique-prices-pairs.beancount`).
- A commodity **quoted in two currencies** is two groups (`CCC 5 EUR` and `CCC 6 USD`, no error), and two commodities in
  one currency are two groups (`DDD 5 EUR`, `EEE 6 EUR`, no error).
- **Different days** are different groups: `FFF` with one rate a day on three days, written out of date order, makes no
  error (`unique-prices-pairs.beancount`).

A group **disagrees** when it holds at least two entries whose rates are **not equal as numbers**. Then it makes one error;
otherwise nothing.

- **Equal means equal in value, not in the places written**: `100.0` and `100.00`, `100` and `100.000`, `0.1` and `0.10`,
  `0` and `0.00`, `0` and `-0`, `0.0000001` and `0.00000010`, `(50 + 50)` and `100`, `1,000` and `1000.0`, `-1` and `-1.0`
  are the same rate and make no error (`unique-prices-places.beancount`). A rate that differs only far out is different:
  `0.1` against `0.1000000000000000000000000001` (28 places) and `1` against `1.00000000000000000000000000000001`
  (32 places) disagree; `-1` against `1` disagree.
- **The same rate twice is not reported**: two or three entries at `50 EUR` on one day make no error
  (`unique-prices.beancount`, ETH; `unique-prices-three.beancount`, DDD).
- **A group is judged as a whole.** One different rate among any number of equal ones is enough, wherever it stands in the
  group: `1 1 2`, `1 2 1`, `1 2 2 2` and `1 1 2 2` all disagree, and so do `1 2 3` and `1 2 3 4`
  (`unique-prices-three.beancount`). Entries of other pairs written between the entries of a group do not matter
  (`unique-prices-groups.beancount`, 2026-01-02: an agreeing pair written between the two that disagree).

### One error per group, and what it holds

For each group that disagrees there is **one** error, however many entries it has (three entries at three rates, or four
entries at two rates, are one error each):

```text
<file>:<line>: Disagreeing price entries
```

- **Where it points**: at the **last entry of the group that has the same rate as the group's first entry** (same value,
  not the same places), in the walk order above. With two entries that is the first one: `unique-prices.beancount` writes
  100 on line 5 and 101 on line 6, the error is on line 5. With more it can be a later one, which is not the first of the
  group and not the one that disagrees, and the rule is the same for every shape (`unique-prices-blamed.beancount` and
  `unique-prices-three.beancount`; the rates are in the order written):

  | rates written | error on |
  |---|---|
  | `1 2` | the first entry |
  | `1 2 3`, `1 2 3 4`, `1 2 2 2` | the first |
  | `1 1 2` (lines 8 to 10 of `unique-prices-three`) | the second |
  | `1 1 1 2` | the third |
  | `1 1 2 2` | the second |
  | `1 2 1` | the third |
  | `1 2 1 2` | the third |
  | `1 2 2 1` | the fourth |
  | `1 2 2 2 1 1` | the sixth |
  | `2 1 1 3` | the first (the first entry's rate is `2`, which no other entry has) |
  | `1.0 1.00 2` | the second (`1.00` is the same rate as `1.0`) |
  | `1 2 3 3` | the first |

  It is not always the first entry, and never an entry whose rate differs from the first entry's. The first entry's rate
  is what counts, not the smallest or the most frequent one. In a set of several files it is the same rule on the walk order, so
  the entry can be in an included file: the root writes the BTC price (100) on line 7, an included file writes the same
  day's price (101) on line 2, and the error is on the included file's line 2, the first entry (`several-files/unique-prices-a`
  + `-b`); with the same line in both files the walk puts the file loaded first before the other, the root
  (`-a` + `-d`: both on line 7, `unique-prices-a.beancount:7`).
- **What it holds**: the loader's error carries as its entry the **list of every entry of the group**, equal rates
  included, in the walk order, not sorted by rate (`unique-prices-order-written.beancount`: rates `3 1 2` are held as
  `3, 1, 2`; `unique-prices-three.beancount`, `1 1 2`: all three). `bean-check` prints each of them under the message,
  the date, the commodity and the amount, after a blank line each; its message is the same text for every error.
- **How many errors, and in what order**: one per group that disagrees, **in the order of the first entry of each group**
  in the walk, so by date and then by the line of the group's first entry, not by commodity, not by the last entry, and
  **not by the line the error points at** (`unique-prices-groups.beancount`: on a day `ZZZ` written before `AAA` comes
  first; `MMM` in USD before `MMM` in EUR when its first entry is written first; `ZZZ 1`, `AAA 1`, `AAA 2`, `ZZZ 2` gives
  `ZZZ`'s error before `AAA`'s although `ZZZ`'s last entry is after `AAA`'s. `unique-prices-blamed-order.beancount`: `XXX`
  written `1 1 2` around `YYY` written `1 2`, `XXX`'s first entry on line 6 and `YYY`'s on 7; the error of `XXX` points at
  line 9 and is **first**, `YYY`'s points at 7 and is second). Days written out of date order come out in date order.
- **It is an error**: `bean-check` exits 1, and `bean-query` repeats it on its standard error. The loader's error has the
  fields `source` (the file and line above), `message` and `entry` (the list).

### Nothing is dropped

The plugin **changes nothing**: both entries of a disagreement stay in the prices table and in what `bean-query` lists
(`show-unique-prices.sh -d` prints `same` for every probe, comparing postings, the type, date and line of every entry
and the prices table of the journal with and without its `unique_prices` lines). `prices()` lists them both, in the order
of price-table.md (by date, then by line), `value()` and `holdings()` take their rates from that table as without the
line: the last one listed for the day wins (convert-rates.md). `unique-prices-value.beancount` has `BTC` at 100 then 101
and `ETH` at 7 then 6 on one day and 2 BTC and 3 ETH held; with the plugin, `bean-query` values the lots at `202 EUR` and
`18 EUR`, the rates 101 and 6, the later entry of each pair. Entries are not merged or removed, and an exact duplicate is
not removed either (`ETH 50` twice stays twice in the table).

### With `implicit_prices`

`implicit_prices` adds price entries for the postings that carry a price annotation or open a lot (implicit-prices.md).
Whether `unique_prices` sees them **depends on which line comes first**, because each plugin line is a step of its own and
the steps run in the order of the lines:

- **`unique_prices` after `implicit_prices`**: the added entries are compared, with the directives and with each other. An
  entry from a transaction at `1 BTC @ 100 EUR` and a directive `price BTC 101 EUR` on the same day disagree
  (`unique-prices-implicit-reversed.beancount`); so do two postings of one transaction at `10 EUR` and `11 EUR`, two
  transactions the same day at `5 EUR` and `6 EUR`, and a cost `{7 EUR}` with a directive at `8 EUR`. Four errors, each on
  the line of its group's entry at the first rate (here the only one); for an entry `implicit_prices` added that is **the line of its transaction**, as in
  the prices table (implicit-prices.md), and for two entries of one transaction (two postings) both are on that line, in
  the order of the booked postings (`ETH 10 @23`, `ETH 11 @23`). Entries that agree with each other are no error: a
  purchase at `100` and a directive at `100.00` (same value), and the three transactions at `5`, `6`, `5` of one day make
  one group `5, 6`, since `implicit_prices` drops a rate it already made (implicit-prices.md), so the error holds two
  entries, not three.
- **`unique_prices` before `implicit_prices`**: it does not see them. The same journal in this order (the lines swapped)
  has no error at all (`unique-prices-implicit.beancount`); the prices table is the same list in both orders. Without
  any `implicit_prices` line the price annotations and costs are no price entries, so no error either
  (`unique-prices-implicit-off.beancount`).
- **A line either side** (`implicit_prices`, `unique_prices`, `implicit_prices`): the check sees the entries of the first
  `implicit_prices` run and not those of the second, which come after it. The second run makes the same entries again, so
  the error holds `100@10` and `101@14`, while the table lists `100` twice (`unique-prices-implicit-sandwich.beancount`).
- **`implicit_prices` twice, then `unique_prices`**: each run adds its entries, so a group holds the entries of both
  runs, equal ones twice: `100@9, 100@9, 101@13` for a purchase at 100 and a directive at 101
  (`unique-prices-implicit-twice.beancount`). A journal where each run alone makes two equal entries is no error.

`auto_accounts` has no effect: it adds `open` entries only.

### Where it stands among the other errors

After parsing, booking and `document`, **at the place of its `plugin` line among the other plugin lines**, before the pad
step (check-order.md step 3, with `noduplicates`, `sellgains` and `check_commodity`). With four plugins in the order
`unique_prices`, `check_commodity`, `noduplicates`, `sellgains` the errors come: the booking error, the missing `document`
file, the disagreement, the three missing commodities, the two duplicates, the sale 1 short, then steps 4 to 6 (the unused
pad, the failed balance, the duplicate `open`, and so on) (`unique-prices-order.beancount`, whose prices are written
at the top of the file: the error is not in line order). With `unique_prices`, `sellgains`, `noduplicates`, then
`noduplicates`, `unique_prices`, `sellgains`, then `sellgains`, `noduplicates`, `unique_prices`, the three groups of errors
come in the order of the lines (`unique-prices-plugins-first`, `-middle`, `-last`).

A **parse error** still comes before it, and the reference runs the plugin on what its parser kept: the journal of
`unique-prices-parse.beancount` has six `Invalid token` errors on one line, then the disagreement of the ETH pair (lines 8
and 9). The BTC pair has a bad line between its two entries: the parser's recovery kept only the second, so BTC has one
entry and no error. ledgermill stops at the parser's errors, as it does for `noduplicates` and `check_commodity`, so its
first error is the reference's first in that case; the later ones are not compared.

### Error limit and the first error

The harness reads the file and line of the **first** error `bean-check` prints (`firstBeancountError` in `harness/lib.ts`,
the first line of the shape `FILE:LINE: `), and ledgermill's first error must be on the same file and line
(`compareFirstError`). A disagreement is that error when nothing before it in the order above is: the file and line are the
blamed entry's, a real file of the journal. No limit on the number of errors showed in any probe (nine groups in
`unique-prices-groups.beancount`, all reported, one error each); ledgermill caps the lines (256) and the price entries the
findings hold (1,000,000), as "What ledgermill will do" says.

## Probe

`probes/unique-prices*.beancount` (all of them accepted by `bean-check` with exit 1, the errors above), the sets in
`probes/several-files/unique-prices-*.beancount`, the refused ones in `probes/refused/unique-prices-config-*.beancount`:

- `unique-prices.beancount`: the first: two rates (100, 101) on one day, the same rate twice, one rate a day on two days.
- `unique-prices-places.beancount`: equal and different rates by place (`100.0`/`100.00`, an expression, `0.0000001`/`0.00000010`, `0`/`-0`,
  `1,000`/`1000.0`, `-1`/`-1.0`; and 28 and 32 places, `-1`/`1`).
- `unique-prices-three.beancount`: groups of three and four entries in every mix of one or two rates.
- `unique-prices-pairs.beancount`: a pair in both directions, a commodity in two currencies, two commodities in one, different days.
- `unique-prices-order-written.beancount`: the entries an error holds come in the order written, not by rate.
- `unique-prices-blamed.beancount`: which entry the error points at, for rates written `1 2 1 2`, `1 1 1 2`, `1 2 2 1`, `2 1 1 3`, `1.0 1.00 2`, `1 2 2 2 1 1`, `1 2 3 3`.
- `unique-prices-blamed-order.beancount`: two groups whose errors point at lines in the opposite order of their first entries.
- `unique-prices-groups.beancount`: the order of the errors: groups written whole, interleaved, nested, in two quote currencies, with an agreeing pair between.
- `unique-prices-places-short.beancount`: the same file without the 28- and 32-place pairs, which ledgermill refuses; one error (`-1` against `1`).
- `unique-prices-metadata.beancount`: metadata under a directive.
- `unique-prices-implicit.beancount`, `-implicit-reversed.beancount`, `-implicit-off.beancount`: the same journal with
  `unique_prices` first and then `implicit_prices`, with the lines swapped, and with `unique_prices` alone;
  `-implicit-sandwich.beancount`, `-implicit-twice.beancount`: a run of `implicit_prices` on each side, two runs before.
- `unique-prices-twice.beancount`: three lines. `unique-prices-parse.beancount`: a line that is no directive.
- `unique-prices-order.beancount`, `-plugins-first.beancount`, `-plugins-middle.beancount`, `-plugins-last.beancount`: where it stands.
- `unique-prices-value.beancount`: two rates for two pairs, held lots, and the value the reference gives them.
- `several-files/unique-prices-a.beancount` (root, with the line), `-b`, `-c` (also with the line, in an included file), `-d` (a price on the root's line).

Refused (the harness only formats them): `refused/unique-prices-config-text`, `-empty-string`, `-empty-dict`, `-dict`, `-number`, `-list`.

Command (`show-unique-prices.sh` runs everything through `run-ref.sh`: a Python traceback is replaced by a marker; it also
reads the loader's list of errors, with the price entries each holds):

```sh
spec/beancount/show-unique-prices.sh -d spec/beancount/probes/unique-prices*.beancount
spec/beancount/show-unique-prices.sh -d spec/beancount/probes/refused/unique-prices-config-*.beancount
spec/beancount/show-unique-prices.sh -r spec/beancount/probes/several-files/unique-prices-a.beancount spec/beancount/probes/several-files/unique-prices-b.beancount spec/beancount/probes/several-files/unique-prices-c.beancount
spec/beancount/show-unique-prices.sh -r spec/beancount/probes/several-files/unique-prices-b.beancount spec/beancount/probes/several-files/unique-prices-a.beancount
spec/beancount/show-unique-prices.sh -r spec/beancount/probes/several-files/unique-prices-a.beancount spec/beancount/probes/several-files/unique-prices-d.beancount
spec/beancount/show-unique-prices.sh -r spec/beancount/probes/several-files/unique-prices-d.beancount spec/beancount/probes/several-files/unique-prices-a.beancount
spec/beancount/show-value.sh spec/beancount/probes/unique-prices-value.beancount EUR 2026 1 2
```

## Output

In each block `@N` is the line of an entry; the first line of an error is where it points. The errors the loader holds are
printed as `file:line: message [entries it holds]`.

unique-prices (one error, on the first of the two; the table lists all six entries, both rates of BTC and `ETH` twice):

```text
unique-prices.beancount:5: Disagreeing price entries [2026-01-02 BTC 100 EUR @5; 2026-01-02 BTC 101 EUR @6]
-- prices: 2026-01-02 BTC 100 EUR, 2026-01-02 BTC 101 EUR, 2026-01-03 ETH 50 EUR, 2026-01-03 ETH 50 EUR, 2026-01-04 LTC 10 EUR, 2026-01-05 LTC 11 EUR
-- postings, entries and prices with and without the unique_prices lines: same (15 rows)
```

What `bean-check` prints (the file name cut), one blank line and the entry, a blank line and the other entry, and two blank
lines after; with three entries all three are printed (`unique-prices-three.beancount`):

```text
unique-prices.beancount:5: Disagreeing price entries

   2026-01-02 price BTC                                   100 EUR

   2026-01-02 price BTC                                   101 EUR


```

unique-prices-places (these three only; the other pairs of the file are the same rate written with other places, and make no error):

```text
unique-prices-places.beancount:25: Disagreeing price entries [2026-01-09 JJJ 0.1 EUR @25; 2026-01-09 JJJ 0.1000000000000000000000000001 EUR @26]
unique-prices-places.beancount:28: Disagreeing price entries [2026-01-10 KKK 1 EUR @28; 2026-01-10 KKK 1.00000000000000000000000000000001 EUR @29]
unique-prices-places.beancount:31: Disagreeing price entries [2026-01-11 LLL -1 EUR @31; 2026-01-11 LLL 1 EUR @32]
```

unique-prices-three (`AAA 1 2 3`, `BBB 1 1 2`, `CCC 1 2 1`, `EEE 1 2 3 4`, `FFF 1 2 2 2`, `GGG 1 1 2 2`; `DDD 1 1 1` is no error):

```text
unique-prices-three.beancount:4: Disagreeing price entries [2026-01-02 AAA 1 EUR @4; 2026-01-02 AAA 2 EUR @5; 2026-01-02 AAA 3 EUR @6]
unique-prices-three.beancount:9: Disagreeing price entries [2026-01-03 BBB 1 EUR @8; 2026-01-03 BBB 1 EUR @9; 2026-01-03 BBB 2 EUR @10]
unique-prices-three.beancount:14: Disagreeing price entries [2026-01-04 CCC 1 EUR @12; 2026-01-04 CCC 2 EUR @13; 2026-01-04 CCC 1 EUR @14]
unique-prices-three.beancount:20: Disagreeing price entries [2026-01-06 EEE 1 EUR @20; 2026-01-06 EEE 2 EUR @21; 2026-01-06 EEE 3 EUR @22; 2026-01-06 EEE 4 EUR @23]
unique-prices-three.beancount:25: Disagreeing price entries [2026-01-07 FFF 1 EUR @25; 2026-01-07 FFF 2 EUR @26; 2026-01-07 FFF 2 EUR @27; 2026-01-07 FFF 2 EUR @28]
unique-prices-three.beancount:31: Disagreeing price entries [2026-01-08 GGG 1 EUR @30; 2026-01-08 GGG 1 EUR @31; 2026-01-08 GGG 2 EUR @32; 2026-01-08 GGG 2 EUR @33]
```

The line in front of the message is where the error points, the `@N` after each entry its own line: `BBB` points at 9 (the
second `1`), `CCC` at 14 (the second `1`, the third entry), `GGG` at 31, while `AAA`, `EEE` and `FFF` point at their
first entry (4, 20, 25). The rule is in "One error per group".

unique-prices-blamed (rates in the comment of the file; each error points at the last entry that has the first entry's rate):

```text
AAA 1 2 1 2        entries @5 @6 @7 @8        error on 7
BBB 1 1 1 2        @11 @12 @13 @14            error on 13
CCC 1 2 2 1        @17 @18 @19 @20            error on 20
DDD 2 1 1 3        @23 @24 @25 @26            error on 23
EEE 1.0 1.00 2     @29 @30 @31                error on 30
FFF 1 2 2 2 1 1    @34 to @39                 error on 39
GGG 1 2 3 3        @42 @43 @44 @45            error on 42
```

unique-prices-blamed-order (`XXX` 1 1 2 on lines 6, 9, 10 around `YYY` 1 2 on 7, 8; the next day `YYY` 1 2 on 12, 16 around `XXX` 1 1 2
on 13, 14, 15; the errors in this order):

```text
unique-prices-blamed-order.beancount:9:  XXX @6 @9 @10
unique-prices-blamed-order.beancount:7:  YYY @7 @8
unique-prices-blamed-order.beancount:12: YYY @12 @16
unique-prices-blamed-order.beancount:14: XXX @13 @14 @15
```

unique-prices-pairs (no error): both directions of a pair, two currencies, two commodities, other days:

```text
(no output)
2026-01-02,AAA,2,BBB   2026-01-02,BBB,0.5,AAA   2026-01-03,CCC,5,EUR   2026-01-03,CCC,6,USD   2026-01-04,DDD,5,EUR   2026-01-04,EEE,6,EUR
2026-01-05,FFF,2,EUR   2026-01-06,FFF,3,EUR   2026-01-07,FFF,1,EUR
```

unique-prices-order-written (the entries in the order written, `3 1 2`; the error on the first, whose rate no other entry has):

```text
unique-prices-order-written.beancount:5: Disagreeing price entries [2026-01-02 AAA 1 EUR @5; 2026-01-02 AAA 2 EUR @6]
unique-prices-order-written.beancount:8: Disagreeing price entries [2026-01-02 BBB 3 EUR @8; 2026-01-02 BBB 1 EUR @9; 2026-01-02 BBB 2 EUR @10]
unique-prices-order-written.beancount:12: Disagreeing price entries [2026-01-02 CCC 9 EUR @12; 2026-01-02 CCC 8 EUR @13]
```

unique-prices-groups (by the first entry of each group, in date order; 01-06 is `ZZZ 1`, `AAA 1`, `AAA 2`, `ZZZ 2`):

```text
unique-prices-groups.beancount:24: Disagreeing price entries [2026-01-02 NNN 1 EUR @24; 2026-01-02 NNN 2 EUR @27]
unique-prices-groups.beancount:18: Disagreeing price entries [2026-01-03 MMM 1 USD @18; 2026-01-03 MMM 2 USD @20]
unique-prices-groups.beancount:19: Disagreeing price entries [2026-01-03 MMM 1 EUR @19; 2026-01-03 MMM 2 EUR @21]
unique-prices-groups.beancount:12: Disagreeing price entries [2026-01-04 ZZZ 1 EUR @12; 2026-01-04 ZZZ 2 EUR @14]
unique-prices-groups.beancount:13: Disagreeing price entries [2026-01-04 AAA 1 EUR @13; 2026-01-04 AAA 2 EUR @15]
unique-prices-groups.beancount:6: Disagreeing price entries [2026-01-05 ZZZ 1 EUR @6; 2026-01-05 ZZZ 2 EUR @7]
unique-prices-groups.beancount:8: Disagreeing price entries [2026-01-05 AAA 1 EUR @8; 2026-01-05 AAA 2 EUR @9]
unique-prices-groups.beancount:30: Disagreeing price entries [2026-01-06 ZZZ 1 EUR @30; 2026-01-06 ZZZ 2 EUR @33]
unique-prices-groups.beancount:31: Disagreeing price entries [2026-01-06 AAA 1 EUR @31; 2026-01-06 AAA 2 EUR @32]
```

unique-prices-metadata (`AAA` 1 and 2 with a note each: an error on the first, at the directive's own line 4, the entry `@6`
being the second directive; `BBB` 1 and 1 with different notes: none):

```text
unique-prices-metadata.beancount:4: Disagreeing price entries [2026-01-02 AAA 1 EUR @4; 2026-01-02 AAA 2 EUR @6]
```

unique-prices-implicit-reversed (`implicit_prices` first, then `unique_prices`) and unique-prices-implicit (the other order, no
error; the prices table is the same ten entries in both):

```text
unique-prices-implicit-reversed.beancount:9: Disagreeing price entries [2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 101 EUR @13]
unique-prices-implicit-reversed.beancount:23: Disagreeing price entries [2026-01-04 ETH 10 EUR @23; 2026-01-04 ETH 11 EUR @23]
unique-prices-implicit-reversed.beancount:29: Disagreeing price entries [2026-01-05 LTC 5 EUR @29; 2026-01-05 LTC 6 EUR @33]
unique-prices-implicit-reversed.beancount:42: Disagreeing price entries [2026-01-06 XRP 7 EUR @42; 2026-01-06 XRP 8 EUR @46]
-- prices (both orders): 01-02 BTC 100 @9, BTC 101 @13 / 01-03 BTC 100 @16, BTC 100.00 @20 (agree) / 01-04 ETH 10, 11 @23 / 01-05 LTC 5 @29, 6 @33 / 01-06 XRP 7 @42, 8 @46
```

(The third transaction of the day at `5 EUR` is dropped by `implicit_prices` itself.) unique-prices-implicit-off (no `implicit_prices`
line): no error, and the table lists the three `price` directives only.

unique-prices-implicit-sandwich and unique-prices-implicit-twice:

```text
unique-prices-implicit-sandwich.beancount:10: Disagreeing price entries [2026-01-02 BTC 100 EUR @10; 2026-01-02 BTC 101 EUR @14]
-- prices: BTC 100 @10, BTC 100 @10, BTC 101 @14
unique-prices-implicit-twice.beancount:9: Disagreeing price entries [2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 100 EUR @9; 2026-01-02 BTC 101 EUR @13]
```

unique-prices-twice (three lines, three runs: line 5 and line 8 each three times, in run order):

```text
unique-prices-twice.beancount:5: Disagreeing price entries [2026-01-02 BTC 100 EUR @5; 2026-01-02 BTC 101 EUR @6]
unique-prices-twice.beancount:8: Disagreeing price entries [2026-01-03 ETH 50 EUR @8; 2026-01-03 ETH 51 EUR @9]
(the two again, twice)
```

unique-prices-parse (the six tokens, then the plugin on what the parser kept):

```text
unique-prices-parse.beancount:5: Invalid token: 'this'    (and 'line', 'is', 'not', 'a', 'directive', all on line 5)
unique-prices-parse.beancount:8: Disagreeing price entries [2026-01-03 ETH 50 EUR @8; 2026-01-03 ETH 51 EUR @9]
-- prices: 2026-01-02 BTC 101 EUR @6, 2026-01-03 ETH 50 @8, ETH 51 @9
```

(The BTC entry before the bad line, 100 EUR, is not in the list at all: the parser dropped it. That is the parser's recovery
of check-errors.md, not this plugin. Only the first error counts for ledgermill.)

unique-prices-order (the plugin lines `unique_prices`, `check_commodity`, `noduplicates`, `sellgains`; the prices are the
first lines of the file):

```text
unique-prices-order.beancount:62: You may not have more than one auto-posting per currency
unique-prices-order.beancount:58: File does not exist: "/nonexistent/statement.pdf"
unique-prices-order.beancount:11: Disagreeing price entries
<check_commodity>:0: Missing Commodity directive for 'USD' in 'Assets:Cur'
<check_commodity>:0: Missing Commodity directive for 'BTC' in 'Price Directive Context'
<check_commodity>:0: Missing Commodity directive for 'PDG' in 'Price Directive Context'
unique-prices-order.beancount:64: Duplicate entry: ...
unique-prices-order.beancount:69: Duplicate entry: ...
unique-prices-order.beancount:75: Invalid price vs. proceeds/gains: (60 EUR) vs. (59 EUR); difference: (1 EUR)
unique-prices-order.beancount:57: Unused Pad entry
unique-prices-order.beancount:56: Balance failed for 'Assets:Bf': expected 9 EUR != accumulated 0 EUR (9 too little)
unique-prices-order.beancount:55: Duplicate open directive for Assets:Other
unique-prices-order.beancount:52: Invalid reference to inactive account 'Assets:Late'
unique-prices-order.beancount:49: Invalid currency USD for account 'Assets:Cur'
unique-prices-order.beancount:48: Duplicate balance assertion with different amounts
unique-prices-order.beancount:43: Duplicate commodity directives for 'ZZZ'
unique-prices-order.beancount:39: Transaction does not balance: (-1 EUR)
```

unique-prices-plugins-first (`unique_prices`, `sellgains`, `noduplicates`), `-middle` (`noduplicates`, `unique_prices`,
`sellgains`), `-last` (`sellgains`, `noduplicates`, `unique_prices`); the same disagreement (line 30), sale 1 short (line 17) and
duplicate (line 26):

```text
first:   30 Disagreeing price entries / 17 Invalid price vs. proceeds/gains / 26 Duplicate entry
middle:  26 Duplicate entry / 30 Disagreeing price entries / 17 Invalid price vs. proceeds/gains
last:    17 Invalid price vs. proceeds/gains / 26 Duplicate entry / 30 Disagreeing price entries
```

unique-prices-value (`bean-query`, V=EUR on 2026-01-02 and 2026-01-03; the lots are valued at 101 and 6, the later entry):

```text
Assets:A,2,BTC,202,EUR,15
Assets:A,3,ETH,18,EUR,16
Equity:O,-5,EUR,-5,EUR,17
-- postings, entries and prices with and without the unique_prices lines: same (17 rows)
```

Several files, the root `unique-prices-a` (the line, BTC at 100 on line 7) with `-b` (BTC at 101 on line 2, ETH at 5 on line 4)
and `-c` (a line of its own, ETH at 6 on line 4); `b` as the root (no line); `a` with `-d` (BTC at 102 on line 7), and `d` as the root:

```text
== a (root) + b + c
unique-prices-b.beancount:2: Disagreeing price entries [2026-01-02 BTC 101 EUR @2; 2026-01-02 BTC 100 EUR @7]
unique-prices-b.beancount:4: Disagreeing price entries [2026-01-02 ETH 5 EUR @4; 2026-01-02 ETH 6 EUR @4]
== b (root) + a                       (the line of a is in an included file)
(no output)
== a (root) + d
unique-prices-a.beancount:7: Disagreeing price entries [2026-01-02 BTC 100 EUR @7; 2026-01-02 BTC 102 EUR @7]
== d (root) + a
(no output)
```

(`ETH @4` twice: one line shared by two files, `b` before `c`, the order they are included in. The prices table lists them
the same way, `b`'s BTC at 101, then ETH 5, ETH 6, then the root's BTC at 100: by date, then by line, then by file order.)

The configuration strings (`probes/refused/`), all six alike:

```text
<load>:0: Error applying plugin "beancount.plugins.unique_prices":
[traceback hidden]
```

and the prices table of the journal, both entries, with and without the line.

## What an engine does

From the rules above, in this order:

1. Take the `plugin` lines of the root, in the order written, as one sequence together with `implicit_prices` and the other
   plugins that run in place (check-order.md). A `unique_prices` line with a configuration string is refused by name.
2. Keep a list of price entries in the order of the walk (date, line, file order for a shared line). Start with the `price`
   directives of every file. Each `implicit_prices` line, when its turn comes in the sequence, adds its run's entries
   (implicit-prices.md) at their place in that order, after the equal-dated entries of the same line already there.
3. At a `unique_prices` line, group the list **as it is at that point** by (date, commodity, quote currency). For each group
   with two entries whose numbers differ as values (not as text: the places do not count), make one finding, in the order of
   the groups' first entries. It points at the **last entry of the group whose rate equals the rate of the group's first
   entry** (its file and line), and holds all the group's entries in list order. A group with one entry, or whose entries
   are all one value, is skipped.
4. Put these findings among those of the other plugins in the order of the plugin lines, after the booking errors and the
   `document` warnings and before the pad step.
5. Leave the price list as it is: nothing is removed or changed by a finding.

## What ledgermill will do

**Built.** A module name with a backslash stays refused (`unsupported-syntax`, `details.construct = "plugin"`, auto-accounts.md,
refused.md), and so does a configuration string on this module.

What the plugin does, from the rules above and nothing else:

- read the line (a configuration string is still refused), run the check **once per line**, only for the lines of the root
  file of a set, in place among the other plugin lines;
- the price list it reads at each run is the `price` directives plus the entries of the `implicit_prices` runs written
  **before** that line: with the engine's existing handling of the `implicit_prices` lines, that means the check must not
  read the final prices table but the list as built up to its own line;
- compare **values** of the rates (the numbers as decimals, not their text), by date, commodity and quote currency;
- report, per group that disagrees, **one finding on the file and line of the last entry that has the first entry's rate**, in
  the order of the groups' first entries (not of those lines). A proposed `check()` code: `disagreeing-prices` (error), with `details.commodity`,
  `details.currency` (the quote), `details.date` and `details.entries` (for each entry of the group in order: its file, line
  and rate as written). The message is ledgermill's own, naming the pair and the day ("The price entries of BTC in EUR on 2026-01-02 disagree."), not the reference's;
- change nothing else: `transactions()`, `postings()`, `prices()`, `value()`, `holdings()` and `format()` are those of the
  journal without the line;
- cap the lines and what the findings hold: more than 256 lines, or findings that hold more than 1,000,000 price entries
  between them (every line's findings list the entries of their groups, so this, not the count of findings, bounds the
  memory), are refused as `unique-prices-limit`;
- a parse error stops the checks, as for `noduplicates` and `check_commodity`: ledgermill reports the parser's errors only;
- the order of the entries of one transaction when `implicit_prices` runs twice before the line (`10, 11, 10, 11`, as the prices
  table lists them, rather than `10, 10, 11, 11`) is **unprobed**; it can only change which entry of such a group is pointed at.

The harness compares every probe here with `bean-check` and `bean-query`: the first error of each, and the prices, cost and value reads only of the journals the
reference accepts (a journal with a disagreement is rejected, so only its first error is compared; that `prices()`, `value()` and the entries stay as they are with
the line is covered by `tests/beancount_unique_prices.rs` and `show-unique-prices.sh -d`). It also compares
the sets above in `severalSets` of `harness/compare.ts`, and the fuzzer writes same-day price groups that agree, agree at other places or disagree, with the line
before or after an `implicit_prices` line. `unique-prices-places.beancount` is only format-checked there (ledgermill refuses it: `number-too-large`); its copy without the 28- and 32-place
pairs, `unique-prices-places-short.beancount`, is compared instead.

## Not settled

- **Why the rates compare by value**: only the observable is recorded (places, an expression, a thousands separator, `-0`, all
  equal). Whether the reference compares decimals or something coarser, such as a rounded value, cannot be told from outside
  beyond the 32 places tried.
- **Why the blamed entry is the last one with the first rate**: only the observable is recorded (the table of "One error per
  group" fits every probe: seven shapes in `unique-prices-blamed` and six in `unique-prices-three`). A shape not tried: the
  first rate repeated in two files of a set, where "last" is by the walk order.
- **A group's key across the quote currency's case or a commodity with the same name as its currency** (`price EUR 1 EUR`):
  not tried.
- **Tags and links on price entries**: a `price` line takes neither, so they were not tried; neither was `pushtag`, which
  gives a price no tag.
- **Padding**: the transactions a `pad` adds make no price entry and run after the plugins, so they cannot enter a group.
- **The reference's recovery after a parse error** (`unique-prices-parse.beancount`) is the parser's, not the plugin's.
- **A price directive on a day that disagrees with an entry of a rejected transaction**: the plugin never sees the rejected
  transaction's entry (implicit-prices.md, `implicit-prices-rejected`), but it was not tried together with this plugin.
