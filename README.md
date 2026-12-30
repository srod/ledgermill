# ledgermill

Ledger engines for plain-text accounting: one for hledger journals, one for Beancount ledgers.
They are written in Rust, compile to WebAssembly for browsers, and are built to be embedded in
native apps later. They compute with exact decimals and answer through a typed interface.

**Status: version 0.4.0.** It gives the same answers as hledger 1.52.4 and Beancount 3.2.3 (beanquery 0.2.0)
for everything its first user, a personal finance app, reads from a journal; what it refuses is listed in
[spec/hledger/syntax.md](spec/hledger/syntax.md) and [spec/README.md](spec/README.md). See
[CHANGELOG.md](CHANGELOG.md).

```sh
npm install @ledgermill/wasm   # WebAssembly and its JS glue
cargo add ledgermill           # the Rust core
```

```js
import init, { load, format } from "@ledgermill/wasm";

await init(); // browsers; in Bun or Node pass the .wasm bytes: initSync({ module: bytes })

const ledger = load(JSON.stringify([{ name: "main.journal", content: journalText }]));
try {
  const findings = JSON.parse(ledger.check()); // [] when the journal is fine
  const postings = JSON.parse(ledger.postings());
  const holdings = JSON.parse(ledger.holdings(JSON.stringify({ commodity: "EUR", today: "2026-10-25" })));
} finally {
  ledger.free(); // the ledger lives in wasm memory
}

const tidy = format("main.journal", journalText); // whitespace only
```

Every answer is a JSON string. `atCost()`, `value(date, commodity)` and `holdings(query)` throw an `Error`
whose message is the finding as JSON when ledgermill cannot answer as the reference tool does.

## What it does

```text
load(files) → ledger
ledger.transactions()   booked transactions with their file and line (Beancount: padding included)
ledger.postings()       one row per posting and commodity, with its transaction's header fields
ledger.prices()         the `P` directives, as `hledger prices` lists them; the Beancount `price` directives, as its `prices` table does
ledger.check()          problems found, as structured findings
ledger.atCost()         the transactions as hledger's `print --cost` gives them; every cost as Beancount's `cost(position)`
ledger.value(date, commodity)   the transactions as `print --value=DATE,COMMODITY` gives them; every posting as Beancount's `convert(position, V, date)`
ledger.holdings(query)  per account and commodity, the units, cost, value and cost value (hledger: real postings only)
ledger.free()

format(file) → text   realigns posting lines, whitespace only: hledger journals (4-space indent, amounts ending in one column per transaction), Beancount ledgers (amounts of the whole file in one column, the file's usual indent)
```

`postings()` gives, for hledger, what `print --location -O csv` lists: one row per posting and commodity (an elided
posting gets a row for each commodity it was given), by date, with `flag` the transaction's status (`""`, `"*"` or
`"!"`), `account` without the `()` or `[]` of a virtual posting and its `kind`, `number` the exact quantity (never rounded, with a
point as decimal mark) and `line` the line the posting itself is written on, which hledger does not give. `prices()` gives
each `P` directive with its date, commodity, rate (the commodity and the exact quantity, with the places written), file and line,
sorted by date. A `P` line whose rate is followed by a price, a lot or a label is refused with an `unsupported-syntax` finding
(`price-annotation`).

In Rust these are `Ledger::at_cost()` and `Ledger::value(date, commodity)`; both return `Result<Vec<Transaction>, Finding>`.
`at_cost` replaces every cost by an amount in the cost's commodity and drops the conversion postings; `value` converts
every amount at the prices (`P` lines) known on `date` (`YYYY-MM-DD`), by the shortest path of prices, with the
arithmetic hledger uses. A question ledgermill cannot answer as hledger does is an `Err` with an `unsupported-syntax`
finding, not a guess: an `at_cost` on a transaction that has pairs of conversion postings together with several priced
postings or a balance assignment, or a `value` in no commodity. A Beancount ledger with a refused construct or failed
include returns that finding instead of valuing an incomplete ledger. A date
that is not `YYYY-MM-DD` is an `invalid-argument` finding. In the wasm binding the `Err` is thrown as an `Error` whose message is
the finding as JSON.

`holdings(query)` takes `{ commodity, end, today }` (JSON in the wasm binding, `HoldingsQuery` in Rust): the commodity V to value
in, `end` an optional exclusive `YYYY-MM-DD` like `-e`, and `today` the date today, because the core has no clock. It gives one
`Holding` per account and commodity held, ordered by account name then commodity: `units` and the lists `cost`, `value` and
`cost_value` (the same name in JSON), exact, every sum rounded to ten places once. Only real postings count; no account-prefix
filter and no symbol aliases (callers do those). It refuses like `at_cost` and `value` (`unsupported-syntax`) and answers an
`invalid-argument` finding for an `end` or `today` that is not a date; see `spec/hledger/holdings.md`.

For Beancount, `prices()` lists the `price` directives by date (the same date as written, nothing dropped), and the three reads
follow `convert()`, `cost()` and the sums of the queries Plainledger sends to `bean-query`
([price-table](spec/beancount/price-table.md), [convert-rates](spec/beancount/convert-rates.md),
[convert-positions](spec/beancount/convert-positions.md), [cost-of-position](spec/beancount/cost-of-position.md),
[holdings](spec/beancount/holdings.md)): rates come from `price` directives only, never from `@`, `@@` or a cost; the latest
price of a pair on or before the date, direct or inverse; no chain of pairs, except that a position with a cost goes through the
cost's currency when both rates exist. `holdings` takes `end` as exclusive here too (the postings dated before it) but values at
the latest prices there are, as `convert(position, V)` does, and does not use `today`. Beancount's numbers come with its own
arithmetic: 28 significant digits, `holdings` strings in plain digits, `value` strings as `number()` prints them (`1E-7`).

`load` takes any mix of files. All the Beancount files form one ledger, and all the hledger files form another.
Both resolve literal and wildcard includes relative to the referring file, from supplied files of the same format
only. A file counts once. Missing, outside and cyclic targets are findings on the referring line. Beancount expands
wildcards in manifest order and takes ledger-wide settings from the first file that no other file includes.
hledger expands wildcards in path order and [refuses some patterns](spec/includes.md#hledger-wildcards).
See [the include rules](spec/includes.md). With both formats, `transactions()`, `postings()` and `prices()` are merged by date, then by the
position of the item's file in the list; `check()` lists the findings by the position of their file; `atCost()` and
`value()` are answered per ledger and line up with `transactions()`; `holdings()` adds the rows of one account and commodity
([several-files](spec/beancount/several-files.md)).

For hledger, balance assertions (`=`, `==`, `=*`, `==*`) and assignments are read: `check()` reports a failed
assertion (`assertion-failed`, with the account, commodity and the exact expected and actual amounts) and the
transactions come with the amounts the assignments filled in. Its first error is the one hledger prints first
(file and line), not the first by line. The automated (`=`) and periodic (`~`) rules are read, with the
errors hledger gives for them, and left out: hledger only applies them with `--auto` and `--forecast`, so
each one gets an `ignored-syntax` warning and changes nothing. A few things are refused with an
`unsupported-syntax` error instead (some wildcard forms, timeclock, timedot and CSV files, dates with no year and no
`Y`, and a few more); [spec/hledger/syntax.md](spec/hledger/syntax.md) lists every construct and what
ledgermill does with it.

For Beancount, `check()` gives the verdict `bean-check` gives, with the same first error (file and line):
unknown or closed accounts, balance assertions and their tolerance, unused pads, currency
constraints, duplicates, unbalanced transactions and more (`spec/README.md` lists the codes).
Beancount `pad` is read and its padding transactions are built. The supported plugins are
`beancount.plugins.auto_accounts`, [`beancount.plugins.check_closing`](spec/beancount/check-closing.md),
`beancount.plugins.check_commodity`,
[`beancount.plugins.close_tree`](spec/beancount/close-tree.md), `beancount.plugins.implicit_prices`,
[`beancount.plugins.leafonly`](spec/beancount/leafonly.md), `beancount.plugins.noduplicates`,
`beancount.plugins.sellgains` and `beancount.plugins.unique_prices`. `check_closing` adds next-day zero balance
assertions for postings with a truthy `closing` marker. `close_tree` extends a parent close to opened
descendants that have no close of their own, including in other files. `leafonly` reports direct use of accounts
that have descendants. Neither plugin drops transactions or postings. Other plugins, configuration strings
and backslash escapes on plugin lines, unusual options, and AVERAGE booking are refused with a finding.

`format(file)` realigns the posting lines of an hledger journal and changes nothing but whitespace; if the result would not read as the same ledger, it returns the file as it was. A Beancount file is formatted like `bean-format` does (postings, `balance` and `price` lines: the amounts of the whole file in one column, the file's usual indent), also whitespace only. It returns a file unchanged if it has an `include`, cannot be parsed, or uses a refused construct.

ledgermill is not a command-line clone of hledger or Beancount. It does not print their
reports and does not copy their messages; it answers questions about a ledger.

## How we know it is right

The real `hledger` and Beancount tools are our **reference tools**. A comparison harness runs
them on journals we write ourselves, decodes their output, and compares it with ledgermill's
answers value by value. Every rule ledgermill follows is written down as a spec note with the
journal, command and output that show it (`spec/`).

## Clean room

ledgermill is an independent implementation. Nobody working on it reads the source code of
hledger, Beancount, rustledger or Ledger. Behaviour is learned by running those programs on
journals we wrote and recording what they do. Their manuals may be read to learn rules and
names, but no text, table or example is copied from them. The rules are in
[CONTRIBUTING.md](CONTRIBUTING.md); what each contributor has been exposed to is recorded in
[EXPOSURE.md](EXPOSURE.md); the remaining legal risk and our answer to a complaint are in
[RISK.md](RISK.md).

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion
in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above,
without any additional terms or conditions.
