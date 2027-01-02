# Comparison harness

Runs `hledger` (1.52.4) or, for `.beancount` and `.bean` files, `bean-check` and `bean-query`
(Beancount 3.2.3, beanquery 0.2.0), and our wasm on the same journals, and diffs **typed values**:
the transactions each one produces, not printed text. These are reference tools here: we run them
and never read their source.

## Set up

You need [Bun](https://bun.sh), `hledger` 1.52.4 on `PATH`, Beancount (below), Rust (the
toolchain in `rust-toolchain.toml`) and `wasm-bindgen-cli` 0.2.130:

```sh
cargo install --locked wasm-bindgen-cli@0.2.130
crates/ledgermill-wasm/build.sh
```

The script builds the wasm, runs `wasm-bindgen` into `pkg/` and adds the npm `package.json`
(`@ledgermill/wasm`). Run it again after changing the Rust code: the harness loads `pkg/`. An app
can use the package before the first release with `cd pkg && bun link`.

Beancount: the harness runs `bean-check` and `bean-query` from `PATH`, and the versions matter
(the spec notes record what these ones print):

```sh
pipx install beancount==3.2.3
pipx inject beancount beanquery==0.2.0     # or: pip install beancount==3.2.3 beanquery==0.2.0
bean-query --version                       # beanquery 0.2.0, beancount 3.2.3
```

Every Beancount tool the harness starts (`bean-format` too) goes through `spec/beancount/run-ref.sh`, which drops the
frames of a Python traceback before the harness sees them: they quote upstream source. A tool that is missing stops the
harness with an error.

## Run

```sh
bun harness/compare.ts            # every corpus journal and pair, one line each
bun harness/compare.ts --quiet    # only the lines that are not PASS
bun harness/compare.ts --only bean-includes # only the Beancount include trees
bun harness/fuzz.ts [N] [SEED]    # N random journals (default 500); CI runs 1,000 with a new seed each run
                                  # (--save DIR writes the journals that fail to DIR, with their holdings questions)
bun harness/fuzz.ts --numbers [N] [SEED]   # N random hledger journals that declare how numbers are written again and again; CI runs 300
bun harness/fuzz.ts --lines [N] [SEED]   # N random hledger journals about blank lines, indentation, comments and last lines; CI runs 100
bun harness/fuzz.ts --graph [N] [SEED]   # N random networks of prices, valued at random dates; CI runs 300
bun harness/fuzz.ts --beancount [N] [SEED]   # N random Beancount journals with prices, lots and costs; CI runs 150
bun harness/fuzz.ts --multi [N] [SEED]   # N flat sets, N include trees of each format, N/5 mixed sets and 5N repeated includes; CI runs N = 60
bun harness/fuzz.ts --booking [N] [SEED]   # N random Beancount journals about lots and booking methods; CI runs 150
bun harness/real.ts FILE...       # your own journals (several files: each alone, then all together), or an hledger tree or mixed set `--multi --save` wrote
bun test harness/                 # the harness's own checks
bun harness/stress.ts [N]         # N (default 100,000) generated transactions per format through every call of the wasm
bun harness/bench.ts [--runs N] [--against DIR | --against-npm VERSION]   # desktop timing bench, see below
bun harness/device-bench/server.ts   # the phone bench, for the release gate: harness/device-bench/README.md
```

`harness/interface.test.ts` fails when the wasm exports a function or a `Ledger` method that the comparison never calls,
so every method of the interface is compared with the reference tools.

The release gate (`.github/workflows/release-gate.yml`, run by hand before a release, see `RELEASING.md`) runs 5,000 of
each kind of random journal (hledger, `--numbers`, `--lines`, `--graph`, `--beancount`, `--booking`, `--both-ways`, `--multi`) in shards of 500 with seeds of their own, the corpus, the
harness's own checks, the stress test, the desktop bench against the last published package, the similarity check
(`scripts/similarity/`) and what the packages would ship.

## Read the results

### Repeated loads

Before it compares a case (any mode, `compare.ts` and `real.ts` too), the harness loads the files 8 times in the same
process and asks `transactions()`, `postings()`, `prices()`, `check()`, `atCost()`, `value()` (in `EUR` on the last date of
the files) and `holdings()` each time (`unstableMethods` in `lib.ts`). All the answers, thrown errors included, must be the
same. Otherwise the case is `FAIL ... answers differ between loads: check(), ...`, and nothing else of it is compared. 8 is
enough to catch a journal whose answer is one of two at even odds more than 99 times in 100: all 8 loads agree with
probability 1 in 128. A rarer second answer can slip through one run.

### Verdicts

Each case ends in one verdict:

- **PASS**: both give the same transactions, or both fail with the same first error (see below).
- **SKIP**: we report an `unsupported-syntax` finding (the line after `SKIP` says which construct):
  not built. No SKIP is expected on the hledger corpus any more, apart from the `--cost` refusal below: the
  hledger journals ledgermill refuses are kept apart (see Corpus). For Beancount, a journal whose only error is a
  `document` file that does not exist is skipped: ledgermill does not look at files and warns instead. When the reference has other errors behind the
  missing file, ours is compared with the first of those. The probe `unique-prices-places` is only format-checked, like the journals of `probes/refused` (a number of more than 22
  characters is refused: `number-too-large`, which is not in `EXPECTED_SKIPS`, so any other such refusal is an `UNEXPECTED SKIP`); `unique-prices-places-short` is the same file without those pairs.
- **FAIL**: anything else. The line gives the first difference as a path, for example
  `[2].postings[0].amounts[0].quantity: hledger="3.51" ours="3.50"`, or says that hledger fails and
  we report no error, or that we report `unbalanced-transaction` while hledger accepts. A FAIL is a
  bug in the engine or in the harness; the exit code is 1.

The last line is `N pass, N fail, N skip`, over everything compared (raw, postings, prices, format, `--cost`, `--value`, holdings,
Plainledger's reads, the Beancount reads and the sets of several ledgers; the lines before it count each of them: see "Postings and
prices", "Cost and value", "Holdings", "Beancount prices, cost, value and holdings" and "Several ledgers").

When hledger rejects a journal (exits non-zero), the harness takes the file and line of the **first error**
from the first line of its stderr and compares them with our **first error-severity finding**
(`check()` for hledger is in hledger's own order, so this is its first error):

- `hledger: Error: FILE:LINE:COL:` (a parse error, a failed assertion) and `FILE:FIRST-LAST:` (a
  transaction that does not balance; the line is the first one, the transaction's header). Same file
  (by basename) and same line: PASS, `both fail, same first error`. Another line or file: FAIL, with
  both. No error finding of ours: FAIL.
- Our first error is `unsupported-syntax`: SKIP (hledger fails, but we cannot say where).
- hledger names no position (the only one in the corpus is a posting date on an assignment, `Balance
  assignments and custom posting dates may not be combined.`, which shows the transaction and no file or
  line): `both fail`, the old rule, with no line compared.

A journal with `=` or `~` rules gets an `ignored-syntax` warning from us; hledger has nothing to say about
them, so the warning is not compared and the transactions are, as for any journal.

Every rejected journal of the corpus is compared by line today, except those three. The errors of hledger's
`check` command (undeclared accounts and the like) are not reported by `check()` yet and no journal of the
corpus depends on them; when they are built, their journals are compared by line too.

One corpus journal is compared by value only, with the places of the quantities ignored
(`placesMayDiffer` in `compare.ts`; the PASS note says so): `assign-inclusive-order-names-x123` is one of a
pair where hledger adds the sub-accounts of `a =* 4` in an order that follows no rule we know, which changes
the places of a sum that passes through zero (`spec/hledger/assignments.md`). We add them in name order.

How a case is compared: hledger's `print -O json` is projected onto our `Transaction` shape (date,
status, description, comment trimmed, source file and line, postings with account, kind, comment
trimmed and amounts, each with its price and lot). Quantities are exact decimal strings built
with `BigInt` from hledger's `decimalMantissa` and `decimalPlaces`, so places and big numbers
survive (very large mantissas come in floating notation and are read back exactly).
`source.file` is compared by basename.

### Postings and prices

Every hledger case that hledger accepts and that passes the comparison above is also compared on `postings()` and
`prices()` (`spec/hledger/postings-flat.md` and `prices-list.md`):

- **postings**: `hledger print --location -O csv` against `ledger.postings()`, row by row. The CSV is decoded with
  `decodeCsv` (fields with newlines are quoted); the file and the header lines are those of the **last line** of the
  `comment` field (`location: FILE:FIRST-LAST`), and the file is matched to the name we were given (the same string when
  absolute, else the one the resolved path ends with). Compared exactly: date, status ↔ `flag`, description ↔ `narration`,
  account (one pair of brackets stripped, the kind read from them), `amount` ↔ `number` (a comma of a decimal-comma style is
  read as the point) and its places, commodity ↔ `currency`, file, and no payee. hledger gives no line for a posting: it must
  lie inside `FIRST+1..=LAST` of its transaction and must not go back inside one (rows share a `txnidx`);
- **prices**: `hledger prices` run twice, the second time with `-c "1.000000000000000000 COMM"` for every commodity of the
  rate column of the first (as `spec/hledger/show-prices.sh` does), decoded as `P DATE FROM RATE TO` (quoted names, a rate with
  no commodity), against `ledger.prices()` in order: date, commodity, rate commodity and the rate text, **places included**
  (the second run keeps the places written, and pads a bare rate to `D`'s). The file must be one we were given and the line
  must hold a `P`.

A case is not asked these when hledger rejects it, when it fails the first comparison or when we refuse it (a `P` line
with a price, a lot or a label is refused, so the journals that have one live in `spec/hledger/probes/refused/`). A
difference is a FAIL: `postings: [3].number: hledger="1.50" ours="1.5"`, `prices: [0].rate.quantity: ...`. The summary
has a line each (`hledger postings: ...`, `hledger prices: ...`), and the fuzzer asks both of every valid journal.

### Format

Every case (any journal, also one the reference rejects or we refuse) is run through `format(name, content)` of the wasm
(`spec/hledger/format.md`, `spec/beancount/format.md`), file by file, and must satisfy (`compareFormat` in `lib.ts`):

- formatting again changes nothing (`format(format(x)) === format(x)`);
- the formatted text equals the original once all whitespace is removed (`sameWithoutWhitespace`);
- the reference reads the same: the original and the formatted files are written to a temp dir under the same basenames
  (one subdirectory per file, so the set and the order of a pair are kept) and read by the reference, compared with the
  same projection and `firstDiff` as above, source lines included (lines never move). For hledger it is
  `hledger print -O json`. For Beancount it is the transaction and posting rows of the Beancount comparison
  (`bean-query`); when the reference rejects the original it must reject the formatted files with the same first error
  (file and line; hledger with no position: the same message). A Beancount file the formatter returned as it was is not
  read again.

A difference is a FAIL (`format: ...`). The summary line `hledger format: N pass, N fail (N changed, N returned unchanged)`
counts the cases whose text the formatter changed and those it gave back as they were (already aligned, nothing to align, or
its own safety check refused): a formatter that silently does nothing shows as `0 changed`. The fuzzer asks the same of every
journal, `--graph` and `--beancount` included.

**Beancount against `bean-format`.** A Beancount file must also come out as `bean-format` prints it
wherever alignment is the only difference. The harness runs `bean-format FILE` on the original (its stderr is never
shown) and turns both texts into the shape `bean-format` prints (CRLF and CR to LF, a final newline added: ours keeps the
endings, `bean-format` does not). Then, in order:

1. **no reference**: the file starts with a byte order mark or is not UTF-8 (`bean-format` crashes on some), `bean-format`
   exits non-zero (a blank other than a space or tab next to a number), or its text differs from the original by more than
   whitespace. Nothing is compared;
2. **equal**: the two texts are the same;
3. **differ by design**: they differ, and `designDifference` gives a reason from the spec: ledgermill refuses the file or
   cannot parse it and returns it as it was (`unsupported-syntax`, or a parse-level error); a string runs over a line break
   (`bean-format` rewrites the lines inside it, which changes the narration; we do not); or the account lines have more than
   one indent (`bean-format` works the column out from the indents as written, we from the usual one, so the texts agree
   only when there is one);
4. otherwise a FAIL (`differs from bean-format (alignment only): line N: ...`).

The summary line `beancount format: N pass, N fail (N changed, N returned unchanged; bean-format: N equal, N differ by design,
N no reference)` counts them. `compare.ts` also formats the Beancount files of `spec/beancount/probes/refused/` (format only: they
are not compared otherwise, and are not in the pass/fail/skip totals of the raw comparison).

### Cost and value

Every hledger case that hledger accepts and that passes the comparison above is compared twice more,
with the same projection and the same diff (`ignorePlaces` too):

- **`--cost`**: `hledger print -O json --cost` against `ledger.atCost()` (`Ledger::at_cost()`).
- **`--value=DATE,COMM`**: `hledger print -O json --value=DATE,COMM` against `ledger.value(DATE, COMM)`, for a
  journal with `P` lines (any file of the case), at: one day before the first `P` date, each distinct `P` date
  (six at most, spread evenly over the sorted dates when there are more) and 30 days after the last; in `EUR`,
  `USD`, the commodity of the first price and the first commodity priced. Hence up to 32 questions per
  journal (`valueQueries` in `lib.ts`, read from the `P` lines of the files; `priceLines` is the reader).

A journal hledger rejects is not asked these: it is compared as above (first error), and so is a case that
fails or is skipped there. Verdicts:

- the two agree: PASS; they differ: FAIL, the note names the query (`cost: ...` or `value=DATE,COMM: ...`);
- we return an `unsupported-syntax` error: **SKIP**. The wasm throws an `Error` whose message is the finding as
  JSON; the harness reads it. The shapes `at_cost()` refuses are those of `spec/hledger/cost.md` (Gaps): a
  transaction with pairs of conversion postings and either several priced postings or a balance assignment.
  One corpus journal is skipped for that (`conversion-several.journal`);
- any other error of ours, or hledger failing a question after accepting the journal, is a FAIL.

The summary has a line per kind before the total: `hledger --cost: ...`, `hledger --value: ...` and `hledger holdings: ...`
(one count per question asked; see "Holdings"). A case's line shows the worst of its comparisons.

### Holdings

Every hledger case that passes the first comparison is also asked `ledger.holdings({ commodity: V, end, today })`
(`spec/hledger/holdings.md`), compared with `hledger balance --layout=tidy -O json --real` (the exact values, not the CSV).
The questions (`holdingQuestions`): `end` none and up to three end dates taken from the `--value` dates around the `P` lines
(the first, the middle one, the last), each valued in `EUR`, `USD` and the first commodity priced; a journal with no `P`
line: no `end` and the day after its middle transaction, in `EUR`. `today` is this machine's date (hledger's clock). For each
question:

- the units: one run with no query (never a `--` with no account pattern: that makes the run empty, see the note);
- for each commodity C that we or the units run hold: `--cost`, `--value=end,V` and `--cost --value=end,V`, each with
  `cur:^C$` (regex characters escaped, `currencyQuery`). The `--cost` runs do not depend on V and are kept per journal.

The JSON is decoded with `decodeBalance`: each account's amounts added up per commodity whatever their costs, by value,
zero sums left out. The rows are compared per (account, C): the units, and the cost, the value and the cost value as lists
of `COMMODITY QUANTITY` (as sets of exact quantities, places ignored). A holding hledger has no row for counts as zero, so
`holdings()` may list a zero one. The order of `holdings()` is checked too (account names by segment, commodity by code point).

`cur:` is a case-insensitive regex, so `cur:^X$` also finds `x`; such a C cannot be asked alone. Its rows are left out on both
sides, the others are compared, and the verdict is a **SKIP** if they agree (`cur: cannot tell x, X from another commodity`;
seven corpus journals). A refusal of ours (`unsupported-syntax`) is a SKIP, any other error a FAIL, as for `--cost`.

**Plainledger's reads.** The journals of `harness/journals/app` are Plainledger's own test journals. Each of them (and its
pairs) is also checked against the commands Plainledger runs today (`packages/ledger-domain/src/holdings/hledgerHoldings.ts`):
prefixes `assets` and `liabilities`, V = EUR, no end; the units run (`--real`, no query); for each held C that is not EUR or `€`,
the three runs `balance --layout=tidy -O csv [--real] --cost|--value=end,EUR|both -- assets liabilities cur:C`. From the CSV,
the cost basis and market value in EUR of each (account, C) are compared with ours from `holdings()` filtered the same way
(case-insensitive prefix, C not an alias of V, the missing-cost rule: a C left in `--cost` makes the cost basis null), within the CSV's
rounding. First with `--real` on the three runs (the owner's choice, "real postings everywhere"): any difference is a FAIL
(`plainledger: ...`). Then without `--real` there, as Plainledger runs them: the journals where the figures differ are
listed under the summary (`Plainledger's figures that change with real postings only`). That is a virtual posting on a tracked
account, and none of the app journals has one, so the list is empty. Accounts with a space in their name are left out of both
sides: Plainledger looks them up by their first word. The summary line is `Plainledger's reads: ...`.

The fuzzer asks `holdings()` too (two questions per journal: no end date, and one end date; a random valuation commodity).
Every hledger run of the holdings comparison has `-E`: without it `balance` hides an account whose amounts all look zero at
their display precision (an inferred `-0.01506 Y` when `Y` is written with one place), with or without `cur:`, and the
engine keeps the exact amount (`spec/hledger/holdings.md`, "balance hides an account whose amounts all look zero").

### Beancount

For a `.beancount` or `.bean` file on its own (several files, or a Beancount file next to a journal, are a set: see "Several ledgers"),
the harness:

1. runs `bean-check FILE`. `bean-query` exits 0 even for an invalid journal, so `bean-check`
   decides whether the reference accepts the file (a non-zero exit means it does not);
2. if it accepts, runs `bean-query -f csv FILE` three times:
   - the transactions: `SELECT id, type, filename, lineno, date, flag, payee, narration FROM
     entries WHERE type = 'transaction'`;
   - the postings: `SELECT id, account, posting_flag, number, currency, cost_number,
     cost_currency, cost_date, cost_label, number(price), currency(price), filename, lineno FROM
     postings`;
   - the flat postings: `SELECT date, flag, payee, narration, account, number, currency,
     filename, lineno ORDER BY date, filename, lineno`;
3. decodes the first two CSVs (`decodeCsv`: CRLF rows, quoted fields with commas, doubled quotes and
   newlines) and joins them on `id`. A transaction without postings stays; several postings may
   share an `id` and a line (a sale over several lots). Decoding starts at the header, because
   `bean-query` prints errors in front of the CSV. The padding `bean-query` puts around numbers is
   trimmed. The result is projected onto our `Transaction` shape (flag, payee, narration, each
   posting's flag and line, its price, and its lot from the cost columns). A transaction's
   comment is always empty;
4. diffs that with what the wasm returns, like for hledger;
5. decodes the flat postings the same way (starting at the header, numbers trimmed), projects each
   row onto our `FlatPosting` JSON shape (a missing payee is left out) and diffs the list with
   `postings()`, `file` by basename. The row order is part of the comparison. A case passes only if
   the transactions and the postings both match; a postings difference is reported as
   `postings: [3].line: ...`.

Verdicts are as above, with these Beancount cases:

- `bean-check` rejects the journal: the harness takes the file and line of the **first error** it
  printed (a line `FILE:LINE: MESSAGE`; the indented copy of the directive under it is skipped) and
  compares them with our **first error-severity finding** (`check()` for Beancount is in
  `bean-check`'s order, so this is the reference's first). Same file (by basename) and same line:
  PASS, `both fail, same first error`. Another line or file: FAIL, with both. No error finding of
  ours: FAIL. Warnings do not count. The exception is a missing `document` file (see SKIP).
  When the first error matches and the file was booked, the harness also runs the three
  `bean-query` queries (which still list the entries of a rejected journal, after its errors) and
  diffs transactions and flat postings as for an accepted journal, padding included; a
  difference is a FAIL (`both fail, same first error, same lists` is the PASS). Not diffed, because
  the lists cannot match by design: a file with a parse-level error (`parse-error`,
  `invalid-account-name`, `unbalanced-push`, `duplicate-metadata`: the parser gives up on the whole file,
  bean-query lists part of it) and a file with a `booking-error` whose transaction bean-query keeps, often without its
  postings, and ledgermill leaves out. Four booking errors do not stop the diff: two elided postings (both leave the
  transaction out), and a cost and a price in two currencies, a negative price next to a cost and no units at a cost (both
  keep it);
- `bean-check` accepts the journal and we report a warning (`ignored-syntax`): fine, the
  transactions and postings are compared as usual;
- we report `unsupported-syntax`: SKIP, whether or not the reference accepts.

The summary prints a line per format when both are run. A FAIL is also: we report an error where
`bean-check` accepts, or the transactions or the postings differ.

#### Beancount prices, cost, value and holdings

Every Beancount journal that `bean-check` accepts and whose transactions and postings pass the comparison above is asked
`prices()`, `at_cost()`, `value()` and `holdings()` too. Each is compared with `bean-query -f csv` run with the query texts
Plainledger sends (`apps/server/lib/beancountQueries.ts`, `packages/ledger-domain/src/holdings/beancountHoldingsQueries.ts`),
word for word, except where said. Numbers are compared as the exact strings the reference prints, places and exponents
included (`1E-7`, `-0.00`), never by value. A `bean-query` that exits non-zero, or whose output `run-ref.sh` had to cut
(a traceback, or the source line under a Python warning), is a FAIL whose message does not repeat that output
(`EXPOSURE.md`).

- **prices**: `SELECT date, currency, number(amount), currency(amount) FROM prices` against `ledger.prices()`, in order,
  row by row (date, commodity, rate commodity and number), and `SELECT date, lineno, filename FROM entries WHERE type =
  'price'` (not Plainledger's) for the line and file of each (`spec/beancount/price-table.md`).
- **cost**: the postings query with `number(cost(position)) AS amount, currency(cost(position)) AS commodity` against
  `ledger.atCost()`, posting by posting; the account, units and commodity columns must agree with the posting too, so that
  a row cannot be matched to another posting (`cost-of-position.md`).
- **value**: the same query with `convert(position, "V", date(Y, M, D))` against `ledger.value(date, V)`
  (`convert-rates.md`, `convert-positions.md`). The questions (`beanValueQueries`) are asked of the reference's own price
  table: one day before the first price date, each distinct price date (six at most, spread evenly), 30 days after the
  last; in `EUR`, `USD` and the two commodities of the first price. A journal with no price: the middle transaction's date,
  in `EUR` and `USD`.
- **holdings**: for no date and the first, middle and last date of the value questions, in the same commodities, the units
  query and the holdings query (`WHERE date <= D` when a date is given) against `ledger.holdings({ commodity, end, today })`,
  with `end` the day after `D` (`end` is exclusive, `date <= D` is not; `holdings.md`). Every cell exactly, in a cell the
  amounts as a set (their order is not settled), a `()` row as absent. The two queries must agree on the units too.

The summary has a line each (`beancount prices`, `beancount cost`, `beancount value`, `beancount holdings`). We refuse a
journal with an `unsupported-syntax` finding: SKIP, and none of this is asked. Plainledger's own Beancount test journals
(`journals/app/*.beancount`) go through the same comparisons, so its holdings, units, prices and cost queries are covered on
them. `fuzz.ts --beancount` writes random Beancount journals (prices among seven commodities, out of order, twice a day,
zero and negative, one in 2099 now and then; lots, price annotations and plain units of either sign) and asks all of the above.
Four in ten rename the account roots: a Unicode capital, a shared name, a swap, or an escaped letter, each equally likely.
One journal in five has one ASCII digit replaced by another kind of digit (Arabic-Indic, fullwidth, superscript...), which
both must refuse on the same line (the parser used to panic on such a date). Three journals in ten also have the
one-letter currency `X`, which bean-check reads only before a space or a line end: fine as units or a price, refused in a cost
(`{3 X}`), and both must agree. About one number in seven (units, `@`, `@@`, `{}`, `{{}}`, `price`) is written as
arithmetic of the same value (`(90.00 / 3)`, `4 + 1 * 2`), or, in a `price` directive, as an inexact quotient; one journal in
four ends with a `balance` on such an expression. One journal in five has a comment at the margin (`!`, `&`, `?`, `%` or `:`,
with or without a space after it, and text such as an odd `"`, an amount, a dated directive or an `include`) on its first line and three
in ten on their last line, half of those with no final newline; a quarter of the journals with such a comment have CRLF line ends. The
summary's `margin comments:` line counts each kind, and `--multi` does the same for the Beancount files of its flat sets; those in the mixed include trees get the comments too, but the summary does not count them. These are added to the
finished text from their own random stream.

Only `--beancount` generates a bare carriage return (`\r`) after the last entry. It does this for one in five journals
without margin comments. A quarter of those journals use CRLF for the earlier lines and the rest use LF.
This choice uses a separate random stream and leaves the margin comment cases unchanged.

One journal in four has the line `plugin "beancount.plugins.implicit_prices"` (one in
seven of those writes it twice, which repeats the entries) and one in four `plugin "beancount.plugins.auto_accounts"`, each at a random top-level line
(never inside a transaction), independently, and three in ten the line `plugin "beancount.plugins.noduplicates"` (one in seven of those twice, which repeats each error) and three in ten the line `plugin "beancount.plugins.sellgains"` (again one in seven twice, which repeats each report) and three in ten the line `plugin "beancount.plugins.check_commodity"` (one in seven of those twice, which repeats each finding) and four in ten the line `plugin "beancount.plugins.unique_prices"` (about one in eight of those twice). Six journals in ten also write one to three groups of two to four `price` entries for one pair on one day, at random lines: one rate written at several places (`100.0`, `100.00`: no error), or two rates (an error), some on the day and pair of a price annotation or a cost (so that the entries `implicit_prices` makes disagree with a directive, which the plugin sees only when its line is after the `implicit_prices` line) and, in a `--multi` set, some on a pair of the previous file. These use their own random stream and are added last, so the rest of a seed's journal stays. Every journal also writes `commodity` directives, at random top-level lines and dates, for all of the currencies it uses in one in five, for none in one in five and for each with a chance of six in ten in the rest, which is where `check_commodity` has findings and where it has none; in a `--multi` set a currency is declared in one file at most (a second directive is an error of its own), so a file can declare what another uses. Six journals in ten have one to two lots bought on the first day and one to three sales of them, or purchases, each written with a price next to the cost (`@`, `@@`, now and then a total that does not divide, a negative price now and then). The cash (a fee in front of it now and then) or the gain is written and the other left to work out, rounded to none to three places and moved by up to a few units of the last place, so that the proceeds match, miss within the `sellgains` limit or miss beyond it. Half of the journals also write one to three entries again at a random top-level line (a transaction, with its postings reversed now and then, a `price`, an `open` or the `balance`; in a `--multi` set, now and then an entry of the file before), which is where `noduplicates` matters; with `auto_accounts` on, seven journals in ten lose some or all of their `open` lines, which is where
that plugin matters. Without the plugin no `open` is dropped, so the journals stay as valid as before. The fuzzer never writes a configuration string
or another plugin (both are refused), and never a price with no number next to a cost (`@ EUR`: the reference crashes in the plugin). The summary has a `plugins:` line with the counts, which shows that a run exercised them. `--multi` does the same for
each of its Beancount files. `--both-ways` writes no plugin line (its journals come from their own generator) and prints no `plugins:` line. `--multi` keeps `XX` and `YY`, so that its sets do not mostly carry a refused ledger.

`--beancount` also adds `plugin "beancount.plugins.leafonly"` to about four journals in ten, at a random
top-level line. About 15% of those have two lines. In a flat `--multi` set only the first Beancount file gets
these lines, so its plugin can check parent accounts used in the other files. The account pools already include
parents and children. A separate random stream preserves the existing generated entries and query choices for
each seed. The `leafonly:` summary counts enabled roots, repeats, and enabled roots with other Beancount files.

`--beancount` and `--multi` also generate one focused `close_tree` case per five requested cases, rounded up.
Their own random stream leaves existing journals and queries for a seed unchanged. Each case closes a parent and
checks that a later posting to an opened descendant is inactive. Postings before or on the close date, under a
similar name, or before an explicit descendant close must remain valid. In `--multi` the parent close and descendant
activity are in separate files, with the plugin in the root. Some roots declare it twice. The fuzzer compares all
findings, transactions and postings and reports passes, failures, repeats and cross-file cases under `close_tree:`.
`--save DIR` saves a failing case as `DIR/close-tree-SEED-N/` with its manifest and reference files.

Both modes also generate one `check_closing` case per five requested cases, rounded up, from a separate
seeded stream. The marked account settles either on the posting day (the assertion passes) or on the
next day (the assertion fails). A false marker on a different, nonzero account must not add an assertion.
Disabled controls have no root plugin line. In `--multi`, the marker is in the included file, settlement is
in the root, and disabled controls declare the plugin only in the included file. Some cases declare the
plugin twice, followed by `noduplicates`, so an extra generated assertion would fail even if it balances.
The `check_closing:` summary counts verdicts, expected outcomes, repeats, and cross-file cases.
`--save DIR` saves a failing case as `DIR/check-closing-SEED-N/`.

The fuzzer (`fuzz.ts`) writes random, mostly valid hledger journals covering number forms and marks,
directives, prices, lots, elided amounts, inferred prices, conversion postings, virtual postings
and big numbers, and for hledger `=` and `~` rules, about a third of them invalid on purpose (they must
fail in both), and `P` lines (about 45%: dates, times of day, zero and negative prices). Each hledger
journal is compared raw, for its postings and prices, under `--cost`, and under one or two random `--value=DATE,COMM` (dates around the
`P` lines, the fuzzer's commodities). Same seed, same journals; a FAIL prints the journal.

`bun harness/fuzz.ts --numbers N SEED` (`number-declarations.ts`) declares how numbers are written again and again between
transactions. Its `commodity` blocks hold comment lines and lines of blanks, are indented by any blank, and now and then
are cut by an empty line, which makes hledger refuse what follows. About one sample in eight is written with no symbol,
often with no decimal mark either, which only a `D` in force accepts.

`bun harness/fuzz.ts --lines N SEED` (`line-forms.ts`) is about how lines are read (`spec/hledger/blank-lines.md`,
`source-lines.md`): lines of blanks and empty lines in and after directive blocks, any blank as indentation, the comment of
an `account` directive around a swap that needs its `type: V`, rules, `comment` blocks, and last lines with and without a
newline, blanks or a carriage return, `alias` followed by any blank, and `#` and `*` comments after a year, `end aliases`
and `end apply account`. About four in ten journals are refused, and the first error must be on hledger's line.
One form is not written: a bad `type:` on a comment line under an `account` directive, which hledger reports on the
directive's line and ledgermill on the tag's.

`bun harness/fuzz.ts --booking N SEED` (`booking.ts`) writes Beancount journals about booking. One or two accounts each hold
several of three commodities, each in several lots, at costs in `EUR` and `USD`, long, short and now and then both at once, under
every booking method the engine supports (from the option, the `open` directive or the default). Five to fifteen transactions buy,
sell part of a lot, several lots, everything or close to everything, sell more after selling out, sell short and buy back, buy and
sell out one lot at once, and, with lots of both signs, add to one side while reducing the other; several commodities and currency
groups at once (the third, `GBP`, is plain cash), with units of none to two decimals and costs written as `{COST CUR}`, `{COST}`,
`{}`, `{CUR}`, `{DATE}` or `{"label"}`, with and without a price, the cash written, left out, or the gain left out, the posting with
no amount first, between or last. Some costs and prices are far below 0.1, some are totals (`{{}}`, `@@`) that don't divide,
some prices leave out their currency, there is foreign cash at a small rate, and some accounts keep to one commodity, which
their postings then often leave out (`7 {2 EUR}`, `@ 5 EUR`, `-2 {}`). A `NONE` account now and then sells a commodity in full
before a price which names no currency. Now and then numbers are left out, one in each
currency group at most, which may or may not divide: the units of a new lot
(long or short), its cost, a price without a cost, or the cash (`Cash  USD`). About half the new lots with units left out
also omit the cost date. The summary counts those postings and reductions of undated lots. A model of what is held picks
postings that book, without treating an undated lot as older or newer than another lot.
About one journal in five has one or two invalid transactions on purpose (too many, no such lot, ambiguous, a price in another
currency than the cost, a cost whose currency nothing says, a negative cost, too many numbers left out, or two of these in two
currency groups). For an invalid sale, the generator tries another selector if the current one would make Beancount crash
while ordering undated lots instead of reporting a comparable booking error. Of the other journals, one in eight has a
transaction that does not balance, followed by a sale from what it sold, and some have no units at a cost. The reference still books those two, and a transaction with a price in another currency than
the cost, so the rows are compared when the first error agrees. bean-check
decides what is valid, not the model. The comparison is that of `--beancount`. A journal both reject whose lists are not
compared is a FAIL too when only one side lists no transaction at all; bean-query may list a single one which ledgermill leaves
out, and a file ledgermill's parser gives up on is not checked for this. The summary adds three lines:
`booking journals:` with how many are distinct and each shape as `times (journals)` (times: postings or
transactions written with it, of those the model expects to book, and for `invalid:` the transactions meant to fail; journals:
how many have it); `accepted by bean-check: N of M`, with how many of the journals meant to be valid it rejects and how many
rejected ones had their rows compared too; and `known differences, counted apart`. Only accepted journals have their prices,
cost, value and holdings compared.

Known differences are counted apart (`booking-known.ts`), outside the pass, fail and skip counts. A journal is counted only
when, with that difference allowed for, the first error still agrees. Such a journal is not
asked for its prices, cost, value or holdings. Its rows would not be compared either way, as the transaction is dropped. A
journal the reference ends in a traceback on is never read as accepted, and is counted apart too.

`bun harness/fuzz.ts --graph N SEED` writes dense networks of prices instead: 9 to 11 commodities out of
twelve (names that sort in different orders, `Z` before `a`), 1 to 16 `P` lines with random dates, targets and
rates (zero and negative ones too), a transaction with an amount in each commodity (some with a cost or a lot)
and now and then a posting with several amounts; each journal is compared raw, under `--cost` and under two
random `--value` runs. These exercise the choice of the path and the arithmetic of `spec/hledger/value-prices.md`
and `value-arithmetic.md`.

### Several ledgers

A set of several files (`spec/beancount/several-files.md`) is compared as a set: several Beancount files, or Beancount files
and hledger files in one `load`. **All the Beancount files together are one ledger, and all the hledger files together are one**, wherever
they sit in the list. Nothing here applies to one file, or to hledger files only: that is the case of the sections above, unchanged.
`compareAll` decides by `isMultiLedger`.

**The reference** is run per ledger, with the pipelines above: `hledger` on all the hledger files of the set together, in the order of the
list; `bean-check` and the `bean-query` queries on the Beancount ledger through a **root file** (`beancountRoot`): the text of the first
Beancount file, which is the root, and an `include` line for each of the others, in the order given, in a temporary directory with the
first file's name. That is how the reference reads several files, and only the root's options and plugins apply there, as ledgermill
takes the first Beancount file's. The reference lists a ledger of several files by line and by file name, ours by file position, so
the reference's rows are put in our order first (`inSetOrder`, `alignTo`). The harness then merges those results by the rule
of the note, with an implementation of its own (`mergeOrder`, `splitLists`, `sumHoldingRows`, `expectedFirstError` in `lib.ts`, each with
a self-test of hand-written values): it never calls the engine. What it compares them with is the wasm loaded with the whole set at once.

- **first error.** When some ledgers are rejected by the reference, the expected first error is that of the rejecting ledger whose error
  file comes first in the list (a file that is not in the list counts as its ledger's first file; a tie goes to the earlier ledger); it is
  compared with our first error-severity finding as for one ledger (`compareFirstError`, `compareRejection`), and nothing else is
  compared. When hledger rejects with no position and another ledger is rejected too, the rank cannot be told: only "both fail" is asked.
- **transactions.** Each ledger's transactions as the single-file cases project them, stable-sorted together by date and then by the
  position in the list of the transaction's file (the ledger's own order for the rest), against `transactions()`: the same projection and
  diff.
- **`postings()` and `prices()`.** The reference's rows are put in the merged order by the same key (the date, the position of the file).
  Our list is cut in that order into one list per ledger, and each part is compared as the format does alone: `diffPostings` against
  `print --location -O csv` for the hledger ledger, the `bean-query` rows for a Beancount file; `diffPrices` against `hledger prices`
  (two runs), `compareBeanPrices` for a Beancount file. Our order is therefore checked: a part cut in the wrong place differs. `hledger
  prices` does not name the file of a row; it is told from the `P` lines of the files (`attributePrices`: the rows of a date go to the
  files that have a `P` of that date, in file order).
- **`atCost()` and `value()`.** Ours is cut in the order of `transactions()` and each part compared with the answer of its own ledger:
  `hledger print --cost` or `--value=DATE,COMM` for the hledger ledger, the cost and `convert` queries for a Beancount file (ours as
  booked line up with the rows). Prices are those of each ledger. The questions are the union of each ledger's own (the hledger ones from
  its `P` lines, the Beancount ones from its price table, see "Cost and value" and "Beancount prices, cost, value and holdings"), cut down
  by `thinQueries` to at most four dates (the first, the last and the others spread evenly) and four commodities (EUR and USD first):
  at most 16 per set.
- **`holdings()`.** Per ledger, the reference rows that the single-file cases decode: `hledger balance --layout=tidy` runs for the
  hledger ledger (quantities by value), the units and holdings queries for a Beancount file (exact strings). The rows with the same account and
  commodity in more than one ledger are **added exactly** (`BigInt` decimals): units, and cost, value and cost value per commodity;
  a zero sum is left out of a list, a units sum of zero is `0` and a row with nothing left is dropped; the others pass unchanged. Our
  rows are compared **by value, places ignored**, where a row was summed, and for any hledger row (it gives values only). A row of one
  Beancount file that passed unchanged is compared **exactly** (places included), unless the text of another ledger mentions its account:
  that ledger may hold a zero row of it, which hledger does not list and which would change the places of the sum. For summed rows the
  shape the note promises is checked too (`summedShape`): no zero sum in a list, `0` and not `0.00` for a zero units sum, no row with
  nothing in it. The questions are the first, middle and last date of the value questions and none, in at most three commodities
  (`setHoldingQuestions`). A commodity hledger cannot ask for alone (`cur:`, see "Holdings") is left out of every ledger and of ours; the
  verdict is a SKIP if the rest agrees.
- **an `unsupported-syntax` finding anywhere in the set** (a Beancount file with a plugin not listed in [Beancount syntax](../spec/beancount/syntax.md), say): the whole set is a SKIP, as one such
  file always was. `plugin` is in `EXPECTED_SKIPS` for the probe that does this on purpose.

Not asked of a set: `format()` (every file is formatted in its single-file case) and Plainledger's reads (single files and pairs only).

The summary has a line for the sets: `multi-ledger: N pass, N fail, N skip` (the transactions and the first errors), and one each for
`postings`, `prices`, `--cost`, `--value` and `holdings`; they are in the total. `compare.ts` runs the sets of `severalSets` (the probes of
`spec/beancount/probes/several-files/` in several orders, with the hledger file first, in the middle and last; the rejected ones; the
refused one next to good ones) and `appSets` (Plainledger's own Beancount journals with each other and with its hledger ones, which
share accounts such as `Assets:Bank`, so that rows are added. Sets of several Beancount journals open the same accounts in each, so the
reference rejects them at a duplicate `open` and they compare the first error only. That goes for the sets of two or three Beancount
journals, and for all thirteen together, which have three hledger journals among them.)
`real.ts` with several files runs each alone and then all together, as a set, whatever the formats.

`bun harness/fuzz.ts --multi [N] [SEED]` writes sets of 2 to 4 files (one Beancount at least, then Beancount or hledger; a hledger
journal may bring its second file), in a shuffled list order, with the generators above: the hledger accounts take the Beancount
generator's names and the commodities EUR, USD, XX and YY are in both, the dates overlap, so days tie and rows are added. Each Beancount file
after the first leaves out its `open` lines four times in five (the first file's serve it), and keeps them otherwise: a duplicate `open`. About half of the
sets have a rejected ledger (the hledger generator writes invalid journals on purpose), which asks for the first error. Per set: one or
two `--value` questions and two holdings questions. Same seed, same sets. A FAIL prints the files in list order, and `--save DIR` writes
them as `multi-SEED-N-I.beancount|journal` (`I` is the position in the list) with `multi-SEED-N.txt` that holds the note and the
questions; `real.ts` loads them in that order.

## Include trees

### hledger include trees

An hledger journal's `include`s are read from the files supplied to `load` (`spec/includes.md`). A case can therefore be a
**tree** (`include-tree.ts`): files with relative paths in directories. Our wasm is given all of them under those paths, in
the manifest's order; hledger runs on the **start files** only, in a temporary directory that holds the same tree. A child is
never an extra `-f`. Everything of a flat hledger case is compared, and **paths are compared whole**: only the temporary
prefix is taken off the reference's paths (and `.` and `..` worked out, which hledger leaves in). A file stands where the
start of its tree is listed, which orders a tree among Beancount files.

`compare.ts` runs the trees of `spec/hledger/probes/includes/` (`includes.ts`), accepted and rejected, also with every child
listed before the starts, and sets of them with Beancount files (which include nothing), several starts, and two flat ones.

Where the result differs from hledger's by an approved rule (a file counted once, a literal include of itself, a target
outside the set), nothing is waived: `differences()` states hledger's raw result and ours exactly. A cycle without a start
needs no waiver: hledger is given the file we begin at. For a file counted once there is also a **control tree**, in which only
the later repeated directives are blank, or include a file of just the declarations the repeated file would make again
(commodity marks, conversion accounts). hledger on the control tree and our result on the set must agree in everything, and
our answers for the set and the control tree must be the same. A repeat is never dropped from rows after the balances are
worked out. These have a summary line of their own: `include differences: N pass, N fail`.

`fuzz.ts --multi` writes N trees after its N sets (`includes-fuzz.ts`), from a random stream of their own: the sets of a
seed are what they were. A tree has nested directories, `..` and `./`, `include` and `!include`, the wildcard forms,
transactions around each include on the same days, directives in parents and children (`Y`, `D`, `decimal-mark`,
`commodity`, `alias`, `apply account`, the `end` forms, a conversion account, `P`), assertions and assignments whose
balance spans files, files shared by several parents and starts, and a shuffled manifest; three in ten hold something wrong
(a missing target, an empty wildcard, a cycle, an escape, a parse error or a failed assertion in a child, a literal include
of itself), and four in ten sit next to Beancount files. The reference is the control tree, but for a tree hledger refuses on
a `commodity`, `format` or `D` line: a file read again reads its samples again, which the control tree cannot show, so only
the first error is compared, with hledger's on the tree as it is (`-I`: an assertion that counting twice breaks would hide it).
A tree with something wrong ahead of such a sample, where we report both, cannot be compared with its control tree either.
It passes only if its first error is hledger's and hledger refuses every sample we refuse, asked with what is wrong left
empty, then each confirmed line, to reach the next. The summary counts the
invalid trees by kind (made and rejected), the trees with each shape, and the share of valid trees hledger accepts.
`--save DIR` writes a failing tree as `DIR/tree-SEED-N/` (`set/`, `reference/`, `case.json`); `real.ts` takes that directory.

Last, `--multi` writes 5N trees of repeated includes (`repeat-fuzz.ts`): children with number samples and no transaction,
named again directly, by a file named twice and by sibling files. Some samples have no symbol, and a child may end with no
newline or with a carriage return. hledger reads the raw tree; the verdict, the first error's
file and line and, when accepted, the transactions must agree. A failing one is `DIR/repeat-SEED-N/`.

### Beancount include trees

Run `bun harness/compare.ts --only bean-includes`. The tree comparisons need `timeout` on `PATH`.
The reference runs on the main file in a copy of the original directory layout. Wasm receives the
supplied paths in manifest order, which can differ from the walk on disk. The comparison strips
only the temporary directory prefix and keeps each relative path and line, including duplicate
basenames.

The cases in `bean-include-cases.ts` check the raw reference walk before sorting the public
transactions and postings. They compare booked lots, prices in reference order, check findings,
and the EUR cost, value, and holdings of accepted trees. A FIFO sale distinguishes a sibling's
lot from a grandchild's lot on a tied date and line. Explicit include controls force both wildcard
orders without moving dated entries. Repeat and shared-target controls blank only redundant
includes.

`bun harness/compare.ts --only leafonly` runs the single-file probes and three include trees:
`several-files/leafonly-root*` and `several-files/leafonly-tie-root.beancount`. The tree cases check every diagnostic header and Wasm finding in
order, plus the surviving transactions and postings. They distinguish enabling the plugin in the root from
declaring it only in its included file.

`bun harness/compare.ts --only close-tree` runs the single-file probes, the refused configuration's
format check, and the trees `several-files/close-tree-root.beancount` and `close-tree-root-off.beancount`.
The enabled root closes descendants across the include in both directions. The included plugin line alone
has no effect. Both trees check the reference walk, the surviving postings and the exact findings.

`bun harness/compare.ts --only check-closing` runs the single-file probes, the refused configuration's
format check, and both `several-files/check-closing-root*` trees. The single-file probes include a
first error at `<load>:0` on date overflow and generated pad postings at `<check_closing>:0`.
The trees compare the reference walk, postings, and exact findings with the plugin enabled in the
root and with the plugin line only in the included file.

The `mixed-` cases hold an hledger include tree and a Beancount one in one set (`mixed-include-cases.ts`
and `mixed-order`). They check each format separately, then the merged Wasm result: the two ledgers' own
lists merged by date and manifest position and their shared holdings summed. Valid ones also compare the
whole set with the merged references. Broken ones have a missing target, an escape or a cycle on one side
and a valid tree on the other: the set gives the broken side's finding and no other, and is not compared
with the references as a whole. With the hledger side broken, hledger's answer and ledgermill's rows,
posting count and units are each checked against expected values written in the case. With the Beancount
side broken, the reference's diagnostics on that tree are checked, the Beancount ledger is empty and the
valuations of the set throw its finding.

The summary counts whole trees, not individual queries. An unexpected finding, row, order, value,
missing tool, timeout, malformed output, or wrapper report of stripped output fails the tree.
The checked differences and their reference evidence are in [the includes spec](../spec/includes.md#how-to-compare).

`--multi` also compares one generated Beancount tree per flat set. It cycles through nested
literal includes, component wildcards, and recursive wildcards. The generator shuffles full paths
and varies units, lots, dates, and tied prices. The tree stream is keyed by seed and zero-based
index, so it leaves the flat sets for that seed byte-identical. The summary counts each topology
separately. A failure prints the complete case. `--save DIR` saves failed trees in
`DIR/bean-tree-SEED-INDEX/` with files under `set/` and `reference/`, and metadata for each control.
`--keep` also saves passing trees in the temporary run directory.

Last, `--multi` compares sets that hold both kinds of include tree (`mixed-tree-fuzz.ts`), one per five
of N, rounded up (N = 60 gives 12; set K of a seed is the same whatever N is). Each holds an
hledger tree from `includes-fuzz.ts` and a Beancount tree from `bean-tree-fuzz.ts`, between each other in
one manifest. The hledger tree is generated as valid, and hledger still rejects some. One it rejects at a number
sample of a file read again is drawn again: the control tree names a file once and cannot refuse it there, and the
include trees check that refusal. The Beancount tree is
moved to early January 2026 and its cash account renamed `Assets:A`, so that days and holdings often, not
always, coincide with the hledger tree's. Each set is compared with the references per
ledger, merged ("Several ledgers"). They have random streams of their own, and the summary counts the sets
compared in full and the hledger trees drawn again. `--save DIR` writes a failing
set as `DIR/mixed-SEED-K/`, which `real.ts` takes.

`real.ts` replays saved hledger trees and mixed sets. It does not support saved Beancount trees: passing one gives a
false failure. For a Beancount tree, use the seed and index from
its directory name to regenerate the case and its control. For example, for `bean-tree-23-2`:

```sh
bun -e 'import { compareGeneratedBeanTree } from "./harness/bean-tree-fuzz.ts"; const { verdict } = await compareGeneratedBeanTree(23, 2); console.log(verdict); if (verdict.status !== "PASS") process.exitCode = 1'
```

## Stress test

`bun harness/stress.ts [N]` generates N transactions (default 100,000) per format with `bigjournal.ts` and runs
them through the wasm in `pkg/`: `load`, `transactions()`, `postings()`, `prices()`, `check()`, `atCost()`, `value()`,
`holdings()`, `format()` and `free()`. After each step it prints the time and the size of the wasm memory. It does not
use the reference tools and checks no values.

It fails (exit 1) only on a crash: a wasm trap (`RuntimeError`), an error whose message is not a finding as JSON,
running out of memory, or the process dying. A refusal (a finding thrown by a call) or a finding from `check()` is printed
and is fine. CI runs it after the fuzz steps.

`bigjournal.ts` writes the ledgers: `hledgerJournal(N, seed)` and `beancountLedger(N, seed)` give the same text for the
same seed. It is a personal-finance story (about thirty accounts, EUR, USD, GBP, VWCE and AAPL, prices, purchases at
`@`, `@@` and lots, sales, balance assertions, comments) written in either syntax. Both must be valid for the
reference tool; after changing it, check a journal by hand:

```sh
bun -e 'import { hledgerJournal, beancountLedger } from "./harness/bigjournal.ts"; await Bun.write("/tmp/big.journal", hledgerJournal(10000, 1)); await Bun.write("/tmp/big.beancount", beancountLedger(10000, 1))'
hledger -f /tmp/big.journal check && bean-check /tmp/big.beancount
```

## Desktop bench

`bun harness/bench.ts [--runs N] [--against DIR | --against-npm VERSION]` times the wasm in `pkg/` on 10,000
generated transactions per format (fixed seed): `start` (compile and instantiate from bytes), `load+transactions`,
`check`, `value`, `holdings`, `postings`, `prices` and `format`. Each metric is the median of N runs (default 7)
after one warm-up. It prints a Markdown table, and appends it to `$GITHUB_STEP_SUMMARY` when that is set.

With `--against DIR` (a `@ledgermill/wasm` package directory, such as another `pkg/`) or `--against-npm VERSION`
(`npm pack @ledgermill/wasm@VERSION`, for example `latest`, or a range like `<0.2.1` for the newest release before
0.2.1, which is what the Release gate uses), the previous build runs in the same process, as its own
module instance, alternating with the current one, so the speed of the machine affects both alike. A metric the previous
build lacks shows `n/a` and is not compared. With `--against-npm` and no published version (npm answers 404) there is no
previous release: the current timings are printed and the exit code is 0.

It fails (exit 1) when a metric of the current build is more than 20% slower than the previous one, or when a call of the
current build throws. A metric also has to be 0.1 ms slower to fail, since a timer cannot tell 0.01 ms from 0.02 ms.
Comparing a build with itself (`--against pkg`) passes, with ratios near 1.0. CI does not run it on every push.

## Corpus

All journals are written by us and safe to publish.

- `journals/prototype/`: probe journals written for our retired TypeScript prototype; they are test inputs
  like the others, and the prototype is no reference.
- `journals/app/`: test journals of our first user, a personal finance app, published with its
  author's approval.
- `../spec/hledger/probes/`: the probe journals behind each spec note.
- `../spec/hledger/probes/refused/`: the hledger journals ledgermill refuses (`unsupported-syntax`).
  `compare.ts` does not run them, since hledger accepts them; the Rust test
  `crates/ledgermill/tests/hledger_refused_probes.rs` reads the directory and checks that each gives an
  `unsupported-syntax` error.
- `journals/app/*.beancount`: the Beancount test journals of our first user (13).
- `../spec/beancount/probes/`: the Beancount probe journals behind each spec note
  (`probes/refused/` holds those ledgermill refuses; they are not run by `compare.ts`).
- Sets of several ledgers: the `severalSets` and `appSets` lists in `compare.ts` (see "Several ledgers").
- Include trees: `parityTrees()` and `differences()` in `includes.ts` (see "Include trees").
- Multi-file cases: the `pairs`, `fixturePairs` and `specPairs` lists in `compare.ts` (files are loaded
  in the order listed; `specPairs` are probes of `../spec/hledger/probes/`: assertions and assignments, and the
  `rule-file-*` pairs, where a file with a rule is read to its end before the next starts).

Never commit private journals: `real.ts` exists so you can check them locally.
