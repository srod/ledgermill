# Spec notes

One note per behaviour of the reference tools. Code is written from these notes, not from the
reference tools' source (see [CONTRIBUTING.md](../CONTRIBUTING.md)).

Each note has:

- **Rule**: what the tool does, in our own words;
- **Probe**: the journal we wrote (under `probes/`), run unchanged;
- **Command**: exactly what was run;
- **Reference**: the tool and version;
- **Output**: the part of the output that shows the rule.

[Includes in a supplied file set](includes.md) separates the loader's behaviour from the
reference tools' results. The `probes/includes/` trees use a main file per case, not the flat
corpus runners. Run `spec/hledger/show-includes.sh` and `spec/beancount/show-includes.sh`.

## Layout

- `hledger/` – notes on hledger. The commands use `hledger/show.sh`, which runs
  `hledger -f FILE print -O json` and keeps the fields ledgermill compares, one transaction per
  line. An amount is `[commodity, decimalMantissa, decimalPlaces]`, then its price as
  `["@"|"@@", commodity, mantissa, places]` and its lot as `{cost, date, label}` when it has them.
  `hledger/show.sh` and the other helpers pass any argument that starts with `-` to `hledger print`
  (`show.sh --cost FILE`, `show.sh --value=2026-01-01,EUR FILE`). `hledger/show-amounts.sh` prints the same
  transactions in a short form, one line each, amounts as decimal numbers (the valuation notes use it), and
  `hledger/show-tags.sh` the tags hledger puts on postings (`_conversion-posting`, `_cost-posting`).
  `hledger/show-postings.sh` prints the rows of `print --location -O csv`, one line each (the flat postings note uses it).
  `hledger/show-prices.sh` prints the `P` lines `prices` lists, as Plainledger's two runs read them (the prices note uses it),
  and `hledger/show-holdings.sh` the exact amounts per account of `balance --real`, from `-O json` (the holdings note uses it).
- `hledger/probes/` – the probe journals.
- `hledger/show-assertions.sh` prints the assertions hledger reads (position, asserted amount, flags, the
  amounts an assignment got). `hledger/assertion-verdicts.sh` prints hledger's verdict on every journal with an
  assertion or assignment, and for a rejected one the file, line and kind of its first error.
- `hledger/probe-verdicts.sh` prints hledger's verdict and first error (file, line, column) on probe journals
  (by default the `rule-*` ones); `hledger/period-verdicts.sh` does the same for period expressions, and
  `hledger/period-forms.txt` is its output on a corpus of 474 of them. `hledger/directive-verdicts.sh` does
  it for directive lines (`hledger/directive-forms.txt`, 200 of them), and `hledger/check-vs-print.sh` compares
  `hledger check` with `print` on the whole corpus.
- `hledger/probes/refused/` holds the hledger probes ledgermill refuses (not run by the harness).
- `hledger/prototype-observations.md` – history: the notes of our earlier TypeScript prototype, which is retired and is
  no reference for anything. The reference tools are hledger and Beancount themselves; the Rust engine and the harness are what
  we build on and check against. The notes are our own text, written from running hledger, and are kept only to show where
  the work started. Where they differ from a note in this directory, this directory is right. Their valuation sections
  (`--cost`, `--value=DATE,COMM`) are superseded by value-prices, value-arithmetic and cost.

- `beancount/` – notes on Beancount. The commands use `beancount/show.sh`, which prints what
  `bean-check` says and, from `bean-query -f csv`, one row per transaction and one per posting
  (the two queries the harness uses). Postings are `id,account,posting_flag,number,currency,
  cost_number,cost_currency,cost_date,cost_label,price_number,price_currency,filename,lineno`;
  `id` is shortened to 6 characters and shared by the postings of a transaction. A price is the
  per-unit price, a cost the lot's cost per unit.
- `beancount/probes/` – the probe journals; `beancount/probes/refused/` those ledgermill refuses (not run by the harness).
  `beancount/show-implicit.sh` prints a journal's errors, prices table and the line of each price entry, a traceback hidden (the implicit-prices note uses it).
  `beancount/show-opens.sh` prints the errors and the `open` and `close` directives of a journal, those of a plugin included (the auto-accounts note uses it).
  `beancount/show-duplicates.sh` prints the errors of a journal, a duplicate's message as the kind and line of each of its two entries, and the transactions `bean-query` lists, one file or a set of several (the noduplicates note uses it).
  `beancount/show-tags.sh` prints the errors of a journal, one line each, and the transactions `bean-query` lists with their tags and links (the indented-tags note uses it).
  `beancount/show-sellgains.sh` prints the errors of a journal, one line each (the transaction a copy of it is cut), and with `-d` whether the postings `bean-query` lists changed when the `plugin` lines were blanked; `-r` reads several files as one ledger (the sellgains note uses it).
  `beancount/show-check-commodity.sh` prints the errors of a journal one line each, and with `-d` whether what `bean-query` lists changed when the `plugin` lines were blanked; `-r` reads several files as one ledger (the check-commodity note uses it).
  `beancount/show-unique-prices.sh` prints the errors of a journal, the entries each error of the loader holds, the prices table and the line of each price entry, and with `-d` whether what `bean-query` lists changed when the `unique_prices` lines were blanked; `-r` reads several files as one ledger (the unique-prices note uses it).
  `beancount/show-leafonly.sh` prints the leafonly probe verdicts and diagnostic headers, including the three leafonly include trees.
  `beancount/verdicts.sh` prints bean-check's verdict and first error for every journal of the corpus, as a table; `--write` puts it into the check-verdicts note, and `--check` (run by CI) fails when a journal has no row there.
  `beancount/show-format.sh` prints what `bean-format` changes (a ruler, then the changed lines with their numbers), `beancount/format-same.sh` says whether it
  only moved whitespace and kept the ledger, and `beancount/format-model.py` is our model of it, checked against it on random journals (the format note uses all three).

## Index (hledger 1.52.4)

| Note | Behaviour |
|---|---|
| [amount-forms](hledger/amount-forms.md) | where the commodity goes, signs, spaces, symbol characters |
| [numbers](hledger/numbers.md) | decimal marks, digit groups, exponents, exactness, big values |
| [decimal-places](hledger/decimal-places.md) | quantities keep their written places; ten-place output |
| [directives-numbers](hledger/directives-numbers.md) | `decimal-mark`, `commodity`, `D`: which mark a lone separator is |
| [directives-other](hledger/directives-other.md) | `account`, `P`, `comment` blocks and the directives read and ignored |
| [aliases-and-parents](hledger/aliases-and-parents.md) | `alias`, regex aliases, `apply account` |
| [dates](hledger/dates.md) | date forms, `Y`, secondary dates |
| [transaction-header](hledger/transaction-header.md) | status, code, description, comment on the header line |
| [comments](hledger/comments.md) | where comments attach, trimming, what ends a transaction |
| [comment-dates](hledger/comment-dates.md) | `date:` tags and bracketed dates in posting comments |
| [source-lines](hledger/source-lines.md) | the reported line, CRLF, BOM, tabs, missing final newline |
| [blank-lines](hledger/blank-lines.md) | which characters are blank, lines of blanks in directive blocks, the comment of `account` |
| [posting-lines](hledger/posting-lines.md) | account/amount separator, elided amounts, markers |
| [posting-star-line](hledger/posting-star-line.md) | a posting line of only `*` ends the transaction like a comment line |
| [postings](hledger/postings.md) | posting status, virtual and balanced virtual postings, account names |
| [prices-and-lots](hledger/prices-and-lots.md) | `@`, `@@`, `{}`, `{{}}`, `[date]`, `(label)` |
| [balancing](hledger/balancing.md) | groups, what must sum to zero, tolerance |
| [elided-amounts](hledger/elided-amounts.md) | what an amount-less posting gets, and its places |
| [inferred-prices](hledger/inferred-prices.md) | the price given when two commodities do not balance |
| [conversion](hledger/conversion.md) | conversion accounts, `type:` tags, pairs that balance by quantity |
| [ordering](hledger/ordering.md) | output order, several files |
| [includes](hledger/includes.md) | include order, scope, paths, spellings and findings on disk |
| [assertion-syntax](hledger/assertion-syntax.md) | `=`, `==`, `=*`, `==*`: spacing, the asserted amount, what is a parse error |
| [assertions](hledger/assertions.md) | what an assertion compares: commodities, sub-accounts, exactness, costs |
| [assertion-order](hledger/assertion-order.md) | the order of the running balances: dates, posting dates, files |
| [assignments](hledger/assignments.md) | the amount an assignment gets: places, `==`, `=*`, the balance afterwards |
| [assignment-lots-and-costs](hledger/assignment-lots-and-costs.md) | lots on the amounts `==` zeroes, a price in the asserted amount |
| [assignment-processing](hledger/assignment-processing.md) | balancing, elided amounts, plain vs assignment transactions, what is refused |
| [assertion-failures](hledger/assertion-failures.md) | the line blamed, which failure and which error comes first, `-I` |
| [assertion-verdicts](hledger/assertion-verdicts.md) | hledger's verdict and first error on every corpus journal with an assertion |
| [rules-ignored](hledger/rules-ignored.md) | `=` and `~` rules: what is read, what is an error, period expressions, no effect on the rest |
| [syntax](hledger/syntax.md) | every construct of the journal format: supported, ignored with a warning, or refused (the published list) |
| [check-vs-print](hledger/check-vs-print.md) | `hledger check` gives print's verdict and first error; which checks it runs by default |
| [value-prices](hledger/value-prices.md) | `--value=DATE,COMM`: which `P` lines exist on DATE, the path of prices, inverse rates |
| [value-arithmetic](hledger/value-arithmetic.md) | `--value=DATE,COMM`: products, rounding, cost and lot of an amount, merged amounts of a posting |
| [cost](hledger/cost.md) | `--cost`: unit and total costs, lots, inferred prices, a posting with several amounts, which conversion postings are dropped |
| [postings-flat](hledger/postings-flat.md) | `print --location -O csv`: one row per posting and commodity, row order, header line range, virtual postings, costs, elided amounts, the posting's own line |
| [prices-list](hledger/prices-list.md) | `prices`: only the `P` lines, sorted by date, the exact rate under the marks in force, names, the `-c` run |
| [holdings](hledger/holdings.md) | `balance --layout=tidy --real` with `-e`, `--cost`, `--value=end,COMM`, `cur:`: which postings count, the valuation date, cost then value, rounding |
| [format](hledger/format.md) | the whitespace of a posting line hledger ignores (indent, separator, trailing blanks, CRLF), and the rules `format()` follows |

## Index (Beancount 3.2.3)

Reference: Beancount 3.2.3 and beanquery 0.2.0.

| Note | Behaviour |
|---|---|
| [header-and-flags](beancount/header-and-flags.md) | flags, payee and narration, escapes, posting flags |
| [numbers-and-interpolation](beancount/numbers-and-interpolation.md) | number forms, exponents, elided amounts, places, currency groups |
| [number-expressions](beancount/number-expressions.md) | `(1 + 2) * 3 EUR`: operators, precedence, division digits, tolerance, where an expression may stand, the errors, `bean-format` |
| [prices](beancount/prices.md) | `@`, `@@`, per-unit prices, the weight of a total price |
| [lots-and-booking](beancount/lots-and-booking.md) | `{}` costs, reductions, negative lots, booking methods |
| [inferred-cost-and-price](beancount/inferred-cost-and-price.md) | `{}` and `@ EUR`: the cost or price left to balancing |
| [balancing](beancount/balancing.md) | tolerance, unbalanced transactions, two elided postings |
| [source-lines-and-ordering](beancount/source-lines-and-ordering.md) | reported lines, output order |
| [pad](beancount/pad.md) | the transaction `pad` adds, when it pads, unused pads, sub-accounts, lots |
| [balance-directive](beancount/balance-directive.md) | `balance` assertions: when checked, what is summed, tolerance, the failure message |
| [check-errors](beancount/check-errors.md) | bean-check's other errors: accounts, open/close, currencies, document, tags, names, syntax |
| [check-order](beancount/check-order.md) | the order bean-check prints errors in, so which one is first |
| [check-verdicts](beancount/check-verdicts.md) | bean-check's verdict and first error on every journal of the corpus |
| [auto-accounts](beancount/auto-accounts.md) | `plugin "beancount.plugins.auto_accounts"`: which accounts it opens and when, what errors go away; every other plugin line refused by name |
| [implicit-prices](beancount/implicit-prices.md) | `plugin "beancount.plugins.implicit_prices"`: which annotations and costs make price entries, duplicates, order in the prices table, effect on `value()` and `holdings()` |
| [noduplicates](beancount/noduplicates.md) | `plugin "beancount.plugins.noduplicates"`: what counts as the same entry (metadata and posting order ignored, places not), which copy of a duplicate is blamed, where its error stands, that nothing is dropped |
| [indented-tags](beancount/indented-tags.md) | tags and links on an indented line of their own: read before the first posting (any mix with metadata and comments), an error after it, an error under any other directive, what `noduplicates` makes of them |
| [sellgains](beancount/sellgains.md) | `plugin "beancount.plugins.sellgains"`: which transactions are checked (a cost and a price), what is expected and what counts as proceeds, the limit (one unit of the last place of the coarsest amount), renamed roots, where its error stands, that nothing is dropped |
| [check-closing](beancount/check-closing.md) | `plugin "beancount.plugins.check_closing"`: posting markers, next-day zero balance assertions, pad sources, plugin order, and includes |
| [check-commodity](beancount/check-commodity.md) | `plugin "beancount.plugins.check_commodity"`: which uses of a currency count, one finding per currency naming one account (or `Price Directive Context`), their order, where the error stands, several files, the configuration string (refused, with the reason) |
| [close-tree](beancount/close-tree.md) | `plugin "beancount.plugins.close_tree"`: generated descendant closes, explicit close precedence, plugin order, and includes |
| [leafonly](beancount/leafonly.md) | `plugin "beancount.plugins.leafonly"`: what counts as direct use of a parent, diagnostic order and location, interaction with `auto_accounts`, and includes |
| [unique-prices](beancount/unique-prices.md) | `plugin "beancount.plugins.unique_prices"`: when two price entries of a pair on one day disagree (equal in value, not in places), one error per group and the entry it points at, what `implicit_prices` lines before and after it change, that nothing is dropped from `prices()` and `value()`, where the error stands, several files, the configuration string (refused) |
| [syntax](beancount/syntax.md) | every directive and construct: supported, ignored with a warning, or refused |
| [postings](beancount/postings.md) | the flat posting list: row order, lot rows, flags |
| [options-and-directives](beancount/options-and-directives.md) | options and directives that change nothing |
| [root-names](beancount/root-names.md) | `option "name_assets"` and the other four: which account names are roots, the option read in place, bad values, two roots with one name, several files; `Ledger::roots()` |
| [refused](beancount/refused.md) | what ledgermill refuses, and what the reference says |
| [several-files](beancount/several-files.md) | several Beancount files, or hledger and Beancount, in one `load`: the Beancount files are one ledger (root, options, order of the walk), the merge order, summed holdings |
| [includes](beancount/includes.md) | include order, root settings, paths, spellings and findings on disk |
| [price-table](beancount/price-table.md) | the `prices` table: the `price` directives by date, the numbers as parsed |
| [convert-rates](beancount/convert-rates.md) | `convert()`: the latest price of a pair on or before the date, inverse prices, zero, no chain |
| [convert-positions](beancount/convert-positions.md) | `convert()` of a position: the units' rate, else the cost currency as a bridge; `@` and a cost are no rates |
| [cost-of-position](beancount/cost-of-position.md) | `cost(position)`: the units times the booked cost per unit, 28 digits |
| [holdings](beancount/holdings.md) | the units and holdings queries: sums that drop a zero, the date filter, what ledgermill gives |
| [format](beancount/format.md) | the whitespace Beancount ignores, what `bean-format` aligns (the column, the indent, the line shapes), and the rules `format()` follows |

## ledgermill findings

`parse-error` (error): ledgermill cannot parse the line and drops the transaction it belongs
to. hledger rejects it too.

`unsupported-syntax` (error): the line uses something ledgermill does not read yet.
`details.construct` names it: `include` (an hledger wildcard of a form that is
[refused](includes.md#hledger-wildcards)),
`include-limit` (naming files that were already read has applied their declarations more often than a budget of
256 KiB plus 16 bytes per input byte allows, or matching the wildcards of the load has looked at more than a budget
of 4 MiB plus 16 bytes per input byte of paths and pattern steps), `date-without-year`, `control-character`,
`number-too-large`, `conversion-postings`, `price-annotation` (a `P` line whose rate is followed by a price, a
lot or a label), `period-expression` (a period expression in a `~` rule
that the notes cannot settle), `alias-too-large` (a regex alias whose compiled pattern needs more than 64 KiB,
a 257th regex alias in force, an account name that aliases make longer than 64 KiB, or aliases that have
looked at more text in one load than 256 KiB plus 16 bytes per input byte; applying an alias to a name counts for the
name's length, times 1, 4, 16 or 64 by the pattern's size class for a regex, but
a name already worked out in the same file under the same aliases is not worked out again, so a journal pays for its
distinct account names, not its postings; hledger has no such limit and a small journal must not take seconds of CPU
per posting), `account-too-large` (an `apply account` that would make a prefix longer than 64 KiB, or account names
that add up to more than the same budget of 256 KiB plus 16 bytes per input byte, aliases or not: every posting and
`account` directive counts for the length of its finished name, so a deep or long `apply account` prefix repeated on
many postings is refused; hledger has no such limit and a small journal must not hold gigabytes of names), and `timeclock`,
`timedot`, `csv` (a file of that kind, by its extension, on line 1). A transaction with a refused line is not returned.
`value()` and `holdings()` return `number-too-large` as their error when a chain of prices gives a rate of more
than 65,536 bits, and `value-without-commodity` when asked in the empty commodity. `at_cost()` and `holdings()`
return `cost-conversion-postings` as their error, on the transaction's line, when a transaction with conversion
postings has several priced postings or an assignment, so that which postings `--cost` drops is not known
([cost](hledger/cost.md)). [hledger/syntax.md](hledger/syntax.md) is the published list of
every construct and its class.

`include-not-found`, `include-outside-set`, `include-cycle` (error): an `include` (or hledger `!include`)
that names no supplied file of its format; that names an absolute path, `~`, or a path climbing above the set root; or that
closes a cycle. Each sits on the directive's file and line, and `details.path` is the target as written
([includes](includes.md#findings)). A target in a format ledgermill does not read is `unsupported-syntax`
(`csv`, `timeclock`, `timedot`) on the directive.

When a posting line, of a transaction or of a rule, cannot be read as a posting, its `parse-error` or
`unsupported-syntax` finding also has `details.text`: the line without its indentation. The other findings of
these two codes have no `text`, those about a carriage return in the line, a posting's comment, or what aliases and
`apply account` make of its account name included.

`ignored-syntax` (warning), for hledger: an automated (`=`) or periodic (`~`) rule, read in full and
left out. `details.construct` is `automated-rule` or `periodic-rule`; one finding per rule, on its
header line. It never changes the verdict ([rules-ignored](hledger/rules-ignored.md)).

`unbalanced-transaction` (error): a group does not sum to zero (`details.group`,
`details.residual`), two postings of a group leave out their amount (`details.reason:
two-elided-amounts`, with `details.group`), or a conversion pair carries a price (`conversion-posting-with-cost`).
`details.group` is `real` (the postings with no brackets) or `balanced-virtual` (those in `[ ]`).
hledger fails the whole command here; ledgermill reports the finding and still returns the
transaction.

`invalid-argument` (error): an argument of a read cannot be read. `details.argument` names it: `date` (of
`value()`), `end` or `today` (of `holdings()`), each when it is not a `YYYY-MM-DD` date, or `query`, when the JSON
given to `HoldingsQuery::from_json` (which the wasm binding uses) is not valid or lacks a field. `details.value`
is the argument as given. The finding has no file (`""`) and line 0.

#### Balance assertions and assignments

Built. Backed by the notes [assertion-syntax](hledger/assertion-syntax.md),
[assertions](hledger/assertions.md), [assertion-order](hledger/assertion-order.md),
[assignments](hledger/assignments.md), [assignment-lots-and-costs](hledger/assignment-lots-and-costs.md),
[assignment-processing](hledger/assignment-processing.md) and
[assertion-failures](hledger/assertion-failures.md). hledger fails the whole command on any of
these; like `unbalanced-transaction`, ledgermill reports the finding and still returns the
transactions, with the amounts of the assignments filled in (an empty amount list when the difference is zero).

`assertion-failed` (error), on the **line of the posting that carries the assertion**, with `column` at the first `=`
(a tab counts to the next multiple of eight). `details`:
`account` (after aliases), `commodity` (`""` for a number with no commodity; for `==` the commodity
hledger names: the asserted one if its balance is wrong, else the first other commodity of the
account whose balance is not zero), `expected` (the asserted quantity, a decimal string as
written), `actual` (the running balance in that commodity, an exact decimal string; `"0"` when the
account holds none), `total` (true for `==`, `==*`) and `inclusive` (true for `=*`, `==*`).
One finding per failing assertion, in the order given below (not
file order); the first is the one hledger prints. A failed assertion changes no balance.

`unbalanced-transaction` (existing) also covers a group that does not sum to zero once the assigned amounts
are in, and two amount-less postings (`reason: two-elided-amounts`), on the transaction's header
line, as hledger's `FILE:FIRST-LAST`. An assignment is not an amount-less posting.

`assignment-with-posting-date` (error): an assignment posting with a `date:` tag or a bracketed
date in its comment. `details.account`. hledger names no line (it prints the transaction); the finding is on the
posting's line. `date2:` is fine.

`parse-error` (existing): a malformed assertion ([assertion-syntax](hledger/assertion-syntax.md)), on the posting's line.

Order of findings, which is the order of hledger's errors within a file: parse errors; the problems of
plain transactions (those without an assignment) in file order; then, in date order (ties by file position), the
failing assertions of plain postings and, for a transaction with an assignment taken as a block at its
date, its posting-date error, its failing assertions, and its balancing problems. With several files, a file
is finished before the next, so `check()`'s first error is hledger's first error. A file with a line that was
not read (a `parse-error` or `unsupported-syntax` finding) is not walked: its balances would be wrong, so it has
no `assertion-failed` finding.

Decisions the notes leave open: a price in the asserted amount of an assignment is read, as the note says
(no `unsupported-syntax`); the sub-accounts of an `=*` assignment are summed in name order, so the places of the result
can differ from hledger's when a partial sum is exactly zero ([assignments](hledger/assignments.md), "Not settled").

### Beancount

All the `.beancount` and `.bean` files of a `load` are one ledger, and so are all the hledger files; a `load` with
both merges their lists ([several-files](beancount/several-files.md)). Beancount `include` is resolved
within the [supplied set](includes.md#beancount-includes). A failed include prevents a Beancount valuation.

`include-conflict` (error): a Beancount set with includes supplies different contents for
one normalised path. The finding is on the later copy (the first that differs), at line 0. `details.path`
is the first supplied spelling. The Beancount ledger is refused.

`unsupported-syntax` (error): `details.construct` is one of

- `include-limit`: include resolution exceeds the [work budget](includes.md#beancount-includes);
- `plugin` (`details.name`: the module as written): any plugin not listed as supported in
  [Beancount syntax](beancount/syntax.md), or a supported plugin given a configuration string; refused before the parser runs;
- `option` (`details.name`): any option outside the harmless list (options-and-directives), and the three shapes of the
  `name_*` options that rename the account roots which ledgermill cannot read: a name two roots hold at once, a name that
  starts with a capital outside ASCII, a value with a backslash ([root-names](beancount/root-names.md));
- `number-expression` (arithmetic the parser cannot read: a sign in front of a sign, or a `~` tolerance that is a sum, without parentheses; the rest of arithmetic is read, [number-expressions](beancount/number-expressions.md)) and `number-too-large` (more than 22 characters);
- `inferred-price` (a price to work out next to a cost, or with zero units),
  `cost-partial` (`{# 5 EUR}`, `{2 # EUR}`), `cost-merge` (`{..., *}`), `number-too-precise`;
- `implicit-prices-limit`: more than 256 `implicit_prices` plugin lines, or more than 1,000,000 price entries
  from them;
- `check-closing-limit`: more than 1,000,000 `check_closing` runs fail because a marked posting is on the last representable date;
- `check-commodity-limit`: more than 256 `check_commodity` plugin lines, or more than 1,000,000 errors from them;
- `leafonly-limit`: more than 256 `leafonly` plugin lines in one file, or more than 1,000,000 findings from the root's runs;
- `noduplicates-limit`: more than 256 `noduplicates` plugin lines, or more than 1,000,000 errors from them;
- `sellgains-limit`: more than 256 `sellgains` plugin lines, or more than 1,000,000 errors from them;
- `unique-prices-limit`: more than 256 `unique_prices` plugin lines, or errors that hold more than 1,000,000 price entries in all (each line copies the entries of its errors);
- `average-booking` (`details.account`): an account booked with AVERAGE;
- `holdings-sum` (`holdings()` of several ledgers only; not expected): a quantity two ledgers print
  for one holding could not be read back to be added.

Any of them leaves the Beancount ledger (all its files) with no transaction at all.

`plugin "beancount.plugins.auto_accounts"` is read, not refused: the accounts a file uses and never opens are open from their first
use, so `account-not-open` (`never-opened`) and `close-without-open` do not occur for them; every other check is as without
the plugin ([auto-accounts](beancount/auto-accounts.md)).

`plugin "beancount.plugins.check_closing"` adds a next-day zero balance assertion at `<check_closing>:0`
for each booked posting with a truthy `closing` marker. Configuration strings are refused
([check-closing](beancount/check-closing.md)).

`plugin "beancount.plugins.check_commodity"` is read and adds `missing-commodity` findings only ([check-commodity](beancount/check-commodity.md)); with a configuration string it is refused
(`refused/check-commodity-config-*`: the reference accepts one, but it is a Python literal of regular expressions, which cannot be settled by probes).

`plugin "beancount.plugins.close_tree"` adds descendant closes for validation without dropping transactions or
postings. A finding on a generated close uses `<beancount.plugins.close_tree>:0`. Configuration strings are
refused ([close-tree](beancount/close-tree.md)).

`plugin "beancount.plugins.leafonly"` adds `non-leaf-account` findings only. With a configuration string, even
`""`, the plugin is refused ([leafonly](beancount/leafonly.md)).

`plugin "beancount.plugins.unique_prices"` is read and adds `disagreeing-prices` findings only ([unique-prices](beancount/unique-prices.md)); with a configuration string it is refused
(`refused/unique-prices-config-*`: the reference fails to apply the plugin).

`plugin "beancount.plugins.noduplicates"` is read and adds `duplicate-entry` findings only ([noduplicates](beancount/noduplicates.md)); with a configuration string it is refused
like the other built-in plugins (`refused/noduplicates-config`: the reference fails to apply it).

`plugin "beancount.plugins.sellgains"` is read and adds `proceeds-mismatch` findings only ([sellgains](beancount/sellgains.md)); with a configuration string it is refused
like the others (`refused/sellgains-config`: the reference fails to apply it). So are the tolerance options it would move, two roots with one name, and a cost with
a price left to work out (`refused/sellgains-*`).

`plugin "beancount.plugins.implicit_prices"` is read too and adds no finding: the price annotations and the lots a posting opens become
`price` entries, which `prices()`, `value()` and `holdings()` use ([implicit-prices](beancount/implicit-prices.md)).

`duplicate-entry` (error): `plugin "beancount.plugins.noduplicates"` is read and an entry (any kind but `price`) is equal to one
before it in the walk; the finding is on the later copy, `details.type` is its kind (`Transaction`, `Note`, `Open`, ...), `details.previous`
the line of the copy just before it and `details.previous_file` its file. One finding per copy after the first and per plugin line. It stands after
the booking and `document` findings and before the pad step ([noduplicates](beancount/noduplicates.md), [check-order](beancount/check-order.md)).

`missing-commodity` (error): `plugin "beancount.plugins.check_commodity"` is read and a currency is used (units, price, cost, `balance`, the currencies an `open` allows, both sides of a `price`)
that no `commodity` directive declares. One finding per currency and per plugin line, naming the smallest account name that uses it, by code point (`details.account`, null for a currency only
`price` directives use); `details.commodity` is the currency. The finding is on `<check_commodity>`, line 0, as in the reference, whichever file the use is in. With several plugins the
findings come out in the order of the `plugin` lines, after the booking and `document` findings and before the pad step ([check-commodity](beancount/check-commodity.md),
[check-order](beancount/check-order.md)).

`plugin-error` (error): `check_closing` cannot add a next-day balance for a marked posting on `9999-12-31`.
The run adds no balances and reports one error at `<load>:0` with `details.name` set to
`beancount.plugins.check_closing` and `details.reason` set to `date-overflow`.

`non-leaf-account` (error): one finding per directly used account with a descendant and per
`leafonly` plugin line in the root file. `details.account` names the parent. Findings within each run follow
account component order and point to each parent's first `open`, including a synthetic `open` added by an earlier
`auto_accounts` run, or to `<leafonly>:0` if there is none. No transactions or postings are dropped
([leafonly](beancount/leafonly.md), [check-order](beancount/check-order.md)).

`disagreeing-prices` (error): `plugin "beancount.plugins.unique_prices"` is read and the `price` entries of one day, commodity and quote currency do not all have one rate (equal in value, not in places).
One finding per such group and per plugin line, on the last entry of the group that has the group's first entry's rate; `details` holds `commodity`, `currency` (the quote), `date` and `entries`
(each entry of the group in order: `file`, `line`, `rate` as written). The entries are the `price` directives of every file and those of the `implicit_prices` lines written before the plugin line.
The findings come in the order of each group's first entry, and with several plugins in the order of the `plugin` lines, after the booking and `document` findings and before the pad step
([unique-prices](beancount/unique-prices.md), [check-order](beancount/check-order.md)).

`proceeds-mismatch` (error): `plugin "beancount.plugins.sellgains"` is read and a transaction with a posting that has a cost and a price brings in
or pays out more or less than the prices say, by more than one unit of the last place of the coarsest amount written in a currency (the limit is zero when no amount in it has a decimal place, so any difference is reported). The finding is on the
transaction's header line, in its file; `details.expected`, `details.proceeds` and `details.difference` are each a list of `{commodity, quantity}`
(expected minus proceeds for the difference; a zero is left out). One finding per transaction and per plugin line. With several plugins the findings come out in the
order of the `plugin` lines, after the booking and `document` findings and before the pad step ([sellgains](beancount/sellgains.md),
[check-order](beancount/check-order.md)).

`parse-error` (error): the parser rejects a line (`details.reason` is its message); the
transactions are not returned. An arithmetic expression that is not one (`(1 + )`) is one too. Some
parse errors come from ledgermill's own scans of the text, for lines the parser would read but the reference
rejects (an indented line after a blank line, a margin comment or an `option`, `plugin`, `include`, `pushtag`,
`poptag`, `pushmeta` or `popmeta` line, or at the start of the file, [format](beancount/format.md)); then
`details.reason` is ledgermill's own wording, not a parser message.

`division-by-zero` (error): a number divided by zero in an expression. Unlike `parse-error`, only the entry
that holds it is left out; the others are returned. The line is that of the posting, the metadata, the
`balance` or the `price`. (The reference crashes or fails with an internal error on this; the finding is ledgermill's own,
[number-expressions](beancount/number-expressions.md).)

`booking-error` (error): bean-check rejects the transaction while booking it. For two elided
postings bean-query leaves it out and ledgermill does the same; for the other reasons bean-query
keeps it (often with no posting rows, or with an inferred cost that is negative), and ledgermill
leaves it out: the transactions of such a journal are for diagnostics only (the harness does not diff
them). `details.reason` is one of `ambiguous-lot-match`,
`ambiguous-auto-posting`, `not-enough-lots`, `no-matching-lot`, `too-many-missing-numbers`,
`cannot-determine-currency`, `cannot-infer-units`, `cannot-infer-currency`,
`cannot-infer-price`, `cannot-infer-price-currency`, `cost-and-price-currencies-differ`,
`several-cost-currencies-match`, `negative-cost`, `negative-price`, `unbalanced`,
`unsupported-booking-method`, `zero-amount-at-cost` (zero units with a cost per unit; on the
posting, and the transaction stays listed) or `auto-posting-with-several-currencies`.
`negative-price` is on the posting; with a cost next to the price (`-5 STOCK {10 EUR} @ -12 EUR`, `@@ -60 EUR`) the transaction stays listed
like the reference's, the price without its sign (`12`), and without one it is left out ([check-errors](beancount/check-errors.md), [sellgains](beancount/sellgains.md)).
`cost-and-price-currencies-differ` is on the posting, for a cost and a price (`@`, `@@`) that write two different currencies
(`{2 EUR} @ 9 USD`). It comes before every booking error, after `negative-price` on the same posting, and the transaction
stays listed with its lot and price unless another booking error leaves it out ([check-errors](beancount/check-errors.md)).

`unbalanced-transaction` (error): a currency group is outside the tolerance
(`details.residual`: a `{commodity, quantity}` per group). bean-check reports it but bean-query
still lists the transaction; ledgermill returns it too.

#### What `check()` reports

The rest of what `bean-check` rejects (check-errors.md, check-order.md, balance-directive.md, pad.md).
`check()` gives the same verdict as `bean-check` and, as its first finding, the one on the same file and
line as the first error `bean-check` prints. That order is not line order: it is the steps of
check-order.md, and the Beancount findings come in that order. An unknown account on a written `balance`
is reported once. For a balance generated by [`check_closing`](beancount/check-closing.md), both tools
report the unknown account at `<check_closing>:0` in the balance pass and again in account validation.
`details` names the account or currency, not the reference's message.

All are errors, on the line check-errors.md gives for each:

- `account-not-open`: `details.account`, `details.reason`: `never-opened`, `not-yet-open` or `closed`.
  The line of a transaction's header, or of the directive.
- `duplicate-open`, `duplicate-close`, `close-without-open`: `details.account`.
- `currency-not-allowed`: `details.account`, `details.currency`, `details.directive`: `transaction`
  (including the padding transaction, on the pad's line) or `balance`.
- `assertion-failed`: a `balance` that does not hold: `details.account`, `details.currency`,
  `details.expected` and `details.accumulated` (decimal strings, as written or summed), `details.difference`
  (`accumulated - expected`).
- `duplicate-assertion`: `details.account`, `details.currency`, `details.expected`, `details.first`
  (the first assertion's amount of that day).
- `unused-pad`: `details.account`, `details.source`; on the pad's line.
- `pad-with-cost`: `details.account`, `details.currency`; on the balance's line. The padding is still made.
- `duplicate-commodity`: `details.currency`.
- `invalid-account-name`: `details.account`. A root is `Assets`, `Liabilities`, `Equity`, `Income` or `Expenses` unless the
  file renames it with `name_assets` and the like; the message names the roots in force on the line
  ([root-names](beancount/root-names.md)). A value of those options that is not a name (see root-names) is a `parse-error` on its line.
- `unbalanced-push`: `details.kind` (`tag` or `metadata`), `details.name`, `details.reason`
  (`pop-without-push`, or `push-not-popped` on line 0).
- `duplicate-metadata`: `details.key`, `details.scope` (`entry` or `posting`), on the transaction's header line.
- `parse-error` (existing) also covers tokens, syntax errors, impossible dates, a lone `*`, `#`, `!`, `&`, `?`, `%` or `:` or a
  tag at the margin, and an indented line after a blank line, a margin comment or an `option`, `plugin`,
  `include`, `pushtag`, `poptag`, `pushmeta` or `popmeta` line, or at the start of the file (it belongs to no
  entry; one error for a run of them, on its first line), a tag or link line under any other directive
  (on that line), and a tag or link line after the first posting of a transaction (on its header, one per line, unless a
  syntax error elsewhere in the entry keeps them quiet; this one
  does not end the read: the transaction stays, as in [indented-tags](beancount/indented-tags.md)); `booking-error` and `unbalanced-transaction` stay
  as they are, except that a `booking-error` sits on the line of the posting the reference blames for what it cannot categorize or work
  out, and on the transaction's header for lot matching.

Warning: `ignored-syntax` (`details.construct`: `document`). The directive is read and skipped:
ledgermill does not look at files, so it cannot give the `File does not exist` error `bean-check` gives.
syntax.md lists what is supported, ignored with this warning, or refused.

Padding transactions are in `transactions()` and `postings()` (pad.md): flag `P`, on the pad's line, their
postings on the balance's line. `transactions()` on a journal with errors is for diagnostics only. It still lists
what bean-query lists for the errors of the checks (accounts, currencies, duplicates, assertions, unused pads,
unbalanced transactions); a transaction rejected by booking is left out, as there. A file with a parse-level error
(syntax, a bad account root, a tag or metadata mistake) has no transaction at all, although bean-query lists some of
them: the parser we build on gives up on the whole file. Any `unsupported-syntax` leaves the list empty.

#### Account roots

`Ledger::roots()` gives the five root names of a Beancount ledger, those the root file ends with ([root-names](beancount/root-names.md)):
`{assets, liabilities, equity, income, expenses}`, whether or not the file renames any, and `None` (`null` in the wasm binding) for an
hledger ledger. A set of both ledgers gives the Beancount ledger's.

#### Prices and valuation

`Ledger::prices()`, `value(date, commodity)`, `at_cost()` and `holdings(query)` answer for Beancount from
[price-table](beancount/price-table.md), [convert-rates](beancount/convert-rates.md),
[convert-positions](beancount/convert-positions.md), [cost-of-position](beancount/cost-of-position.md) and
[holdings](beancount/holdings.md). A Beancount file with an `unsupported-syntax` finding lists no transaction and no
price, and these reads then return that finding as their error instead of an empty answer. `invalid-argument`
and `value-without-commodity` are as for hledger. `price-both-ways` (`unsupported-syntax`): `value()` or `holdings()` of a Beancount ledger with a price of zero in a pair priced both ways (convert-rates.md).
