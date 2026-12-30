# Syntax: what ledgermill reads, ignores, refuses

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-10-22.

Status: **built**. ledgermill does what each row says.

Every directive and construct of a Beancount file, with what ledgermill does and the probe that shows
what the reference does.

## Rule

Three classes.

- **supported**: read, and the result is what the reference gives, errors included (check-errors.md,
  check-order.md). Directives such as `event`, `query`, and `custom` do not change transactions or postings.
  Plugins can still report findings for them. For example, `leafonly` checks account arguments in `custom`.
- **ignored (warning)**: skipped on purpose with an `ignored-syntax` warning (`details.construct`
  names it), because ledgermill cannot reproduce what the reference does with it. The file is still
  read in full.
- **unsupported (error)**: `unsupported-syntax` (`details.construct`), the file gives no transaction
  (refused.md). This is for what could change which transactions or postings come out and is not
  reproduced.

| Construct | Class | Probe |
|---|---|---|
| `open` (currencies, booking method) | supported | `check-currency-constraint`, `booking-option` |
| `close` | supported | `check-close-errors`, `directives-ignored` |
| `commodity` | supported | `check-commodity-duplicate`, `options-harmless` |
| `price` | supported (listed, and the rates of `convert()`) | `options-harmless`, `price-table`, `convert-rate-dates` |
| `event`, `query`, `custom` | supported | `options-harmless`, `directives-ignored`, `check-accepted`, `leafonly-directives` |
| `note` | supported | `options-harmless`, `check-directive-accounts` |
| `balance` | supported | `balance-directive` and the `balance-directive-*` probes |
| `pad` | supported | `pad` and the `pad-*` probes |
| `document` | ignored (warning) | `check-document-existing`, `check-document-missing` |
| transaction: `*`, `!`, `txn`, other flag characters | supported | `header-flags` |
| payee and narration, escapes, tags, links | supported | `header-strings` |
| metadata on transactions and postings | supported | `source-lines`, `check-tags-and-meta` |
| posting flags | supported | `posting-flags` |
| elided amounts, several currencies | supported | `interpolation`, `interpolation-groups` |
| costs `{}`, `{{ }}`, with date and label | supported | `lots-costs`, `lots-inferred-cost-double-braces`, `lots-inferred-cost-date-and-label` |
| inferred cost or price (`{}`, `@ EUR`) | supported | `lots-inferred-cost`, `prices-inferred-currency` |
| prices `@`, `@@` | supported | `prices` |
| booking methods STRICT, STRICT_WITH_SIZE, NONE, FIFO, LIFO, HIFO | supported | `booking-strict-single-lot`, `booking-strict-with-size`, `booking-none`, `booking-fifo`, `booking-lifo`, `booking-hifo` |
| number forms (commas, `+`, trailing dot, small values) | supported | `number-forms` |
| dates written `YYYY-MM-DD` or `YYYY/MM/DD` | supported | `date-slashes` |
| comment lines starting with `;`, trailing comments | supported | `comment-lines` |
| comment lines starting with `*` or `#` at the margin | supported | `org-heading-lines`, `hash-line`, `margin-lines`, `margin-lines-errors` |
| `pushtag`/`poptag`, `pushmeta`/`popmeta` | supported | `directives-ignored`, `check-tags-and-meta` |
| `option` in the harmless list (options-and-directives.md), repeated or not | supported | `options-harmless`, `option-title-twice`, `option-repeated-last-wins` |
| `option "name_assets"`, `"name_liabilities"`, `"name_equity"`, `"name_income"`, `"name_expenses"` (the account roots are renamed, from the option on) | supported | `root-names-french`, `root-names-english`, `root-names-old-name`, `root-names-repeated`, `root-names-after-use`, `root-names-characters`, `root-names-invalid-values` (root-names.md) |
| a `name_*` option that gives a root a name another root still has at that point (even if a later option frees it), starts with a capital outside ASCII, or has a backslash | unsupported | `refused/root-names-same-name`, `-swap`, `-takes-default`, `-non-ascii-initial`, `-backslash` (root-names.md) |
| any other `option` | unsupported | `option-tolerance`, `option-unknown` |
| `plugin "beancount.plugins.auto_accounts"` (given once or more, anywhere in the file) | supported | `auto-accounts`, `auto-accounts-directives`, `auto-accounts-first-use`, `auto-accounts-mixed`, `auto-accounts-twice`, `auto-accounts-close-ok`, `auto-accounts-open-after-use`, `auto-accounts-use-after-close`, `auto-accounts-currencies`, `auto-accounts-booking-error`, `auto-accounts-errors-order` (auto-accounts.md) |
| `plugin "beancount.plugins.implicit_prices"` (once or more, anywhere in the file; each line runs it once more) | supported | `implicit-prices`, `implicit-prices-cost-and-price`, `implicit-prices-reductions`, `implicit-prices-reduction-lots`, `implicit-prices-booking-methods`, `implicit-prices-inferred`, `implicit-prices-negative-and-zero`, `implicit-prices-numbers`, `implicit-prices-cost-places`, `implicit-prices-duplicates`, `implicit-prices-dedupe`, `implicit-prices-twice`, `implicit-prices-order`, `implicit-prices-rejected`, `implicit-prices-convert`, `implicit-prices-both-ways`, `implicit-prices-auto-accounts`, `implicit-prices-auto-accounts-reversed` (implicit-prices.md) |
| `plugin "beancount.plugins.check_closing"` (once or more in the root file; runs in plugin declaration order) | supported (adds next-day zero balance assertions at `<check_closing>:0` for booked postings marked `closing`) | `check-closing-*`, `several-files/check-closing-root*` ([check-closing](check-closing.md)) |
| `plugin "beancount.plugins.check_commodity"` (once or more in the root file; each line runs it once more) | supported (`missing-commodity` on `<check_commodity>`:0, one per used currency that no `commodity` directive declares; nothing is dropped) | `check-commodity`, `check-commodity-uses`, `check-commodity-no-config`, `check-commodity-others`, `check-commodity-which`, `check-commodity-sort`, `check-commodity-roots`, `check-commodity-booked`, `check-commodity-accounts`, `check-commodity-pad`, `check-commodity-rejected`, `check-commodity-twice`, `check-commodity-parse`, `check-commodity-order`, `check-commodity-plugins-first`, `check-commodity-plugins-middle`, `check-commodity-plugins-last`, `check-commodity-implicit`, `check-commodity-implicit-reversed`, `several-files/check-commodity-*` (check-commodity.md) |
| `plugin "beancount.plugins.noduplicates"` (once or more in the root file; each line runs it once more) | supported (`duplicate-entry` on the later copy of an equal entry; nothing is dropped) | `noduplicates`, `noduplicates-header`, `noduplicates-metadata`, `noduplicates-postings`, `noduplicates-costs`, `noduplicates-directives`, `noduplicates-directive-fields`, `noduplicates-pushtag`, `noduplicates-payee`, `noduplicates-order`, `noduplicates-order-parse`, `noduplicates-rejected`, `noduplicates-twice`, `noduplicates-pad`, `noduplicates-plugins`, `noduplicates-plugins-reversed`, `several-files/noduplicates-*` (noduplicates.md) |
| `plugin "beancount.plugins.sellgains"` (once or more in the root file; each line runs it once more) | supported (`proceeds-mismatch` on a transaction whose cash differs from what the prices of its sales say; nothing is dropped) | `sellgains`, `sellgains-proceeds`, `sellgains-tolerance`, `sellgains-currencies`, `sellgains-currencies-order`, `sellgains-forms`, `sellgains-lots`, `sellgains-lots-none`, `sellgains-negative-price`, `sellgains-rejected`, `sellgains-order`, `sellgains-plugins`, `sellgains-plugins-reversed`, `sellgains-twice`, `sellgains-roots-income`, `sellgains-roots-others`, `sellgains-roots-after`, `sellgains-roots-unknown`, `several-files/sellgains-*` (sellgains.md) |
| `plugin "beancount.plugins.unique_prices"` (once or more in the root file; each line runs it once more, over the price entries as they stand at that line) | supported (`disagreeing-prices` on the last entry of a group that has the first entry's rate, one per pair and day whose rates differ in value; nothing is dropped) | `unique-prices`, `unique-prices-places-short`, `unique-prices-three`, `unique-prices-pairs`, `unique-prices-order-written`, `unique-prices-blamed`, `unique-prices-blamed-order`, `unique-prices-groups`, `unique-prices-metadata`, `unique-prices-implicit`, `unique-prices-implicit-reversed`, `unique-prices-implicit-off`, `unique-prices-implicit-sandwich`, `unique-prices-implicit-twice`, `unique-prices-twice`, `unique-prices-parse`, `unique-prices-order`, `unique-prices-plugins-first`, `unique-prices-plugins-middle`, `unique-prices-plugins-last`, `unique-prices-value`, `several-files/unique-prices-*` (unique-prices.md) |
| `plugin "beancount.plugins.leafonly"` (once or more in the root file; each line runs it again) | supported (`non-leaf-account` for each directly used account with a descendant; nothing is dropped) | `leafonly`, `leafonly-*.beancount`, `several-files/leafonly-*` ([leafonly](leafonly.md)) |
| `plugin "beancount.plugins.close_tree"` (once or more in the root file; runs in plugin declaration order) | supported (adds closes for opened descendants without a close of their own; does not drop transactions or postings) | `close-tree`, `close-tree-*.beancount`, `several-files/close-tree-root*` ([close-tree](close-tree.md)) |
| any other `plugin`, or a supported plugin with a configuration string | unsupported, `details.name` is the module | `refused/check-closing-config`, `refused/check-commodity-config-*`, `refused/unique-prices-config-*`, `refused/leafonly-config`, `refused/close-tree-config`, `refused/plugin-auto-accounts-config`, `refused/plugin-implicit-prices-config`, `refused/noduplicates-config`, `refused/sellgains-config`, `refused/plugin-unknown-module` |
| a `plugin` line the reference rejects, not indented (`plugin beancount.x`, a number or a third string after the module) | supported (error `parse-error`, as the reference) | `plugin-unquoted-name`, `plugin-number-argument`, `plugin-three-strings` (auto-accounts.md); an indented `plugin` line is a `parse-error` too, `refused/plugin-indented` (format.md, "What ends an entry") |
| `include` | supported within the supplied set; see [include rules](../includes.md#beancount-includes) | `probes/includes/` ([reference probes](includes.md)) |
| `!include` at the margin | ignored without a finding | `probes/includes/spellings/` |
| a `price` of zero in a pair priced both ways (valuation only) | unsupported | `price-both-ways-zero` |
| arithmetic in a number: `+ - * /`, parentheses, signs, in a posting, a price, a cost, a `balance` and its tolerance, a `price`, metadata | supported | `number-expression-operators`, `-division`, `-places`, `-zero`, `-tolerance`, `-tolerance-fails`, `-display`, `-positions`, `-balance`, `-price-directive`, `-metadata`, `-errors`, `-format` (number-expressions.md) |
| a division by zero in a number | supported (error `division-by-zero`, the entry is left out) | `refused/number-expression-division-by-zero`, `refused/number-expression-division-by-zero-first-operand` (the reference crashes or fails; not run) |
| arithmetic the parser cannot read: a sign in front of a sign without parentheses, a `~` tolerance that is a sum without parentheses | unsupported | `refused/number-expression-stacked-sign`, `refused/number-expression-tolerance-sum` |
| a number of more than 22 characters, an operand of arithmetic too | unsupported | `refused/number-expression-operands-too-large` (`number-too-large`) |
| a result of arithmetic past 96 bits | supported, rounded to 28 digits | `booking-large-figures` |
| partial costs `{2 # EUR}`, `{# 1 EUR}` | unsupported | `cost-partial-per-unit`, `cost-partial-total` |
| cost merge `{..., *}` | unsupported | `cost-merge` |
| booking method AVERAGE | unsupported | `average-booking` |
| price left to work out next to a cost | unsupported | `inferred-price-with-cost` |
| more than one Beancount file, or Beancount with hledger files | supported: the Beancount files are one ledger | `probes/several-files/` (several-files.md) |

The probes are under `probes/` or `probes/refused/`.

## Probe

The probes named in the table, all existing. Commands and outputs are in the note of each behaviour
(refused.md, options-and-directives.md, pad.md, balance-directive.md, check-errors.md and the others
of the index); `date-slashes`, `comment-lines` and the margin-line probes have no other note, so:

```sh
spec/beancount/show.sh spec/beancount/probes/date-slashes.beancount
spec/beancount/show.sh spec/beancount/probes/comment-lines.beancount
spec/beancount/show.sh spec/beancount/probes/org-heading-lines.beancount
spec/beancount/show.sh spec/beancount/probes/hash-line.beancount
spec/beancount/show.sh spec/beancount/probes/margin-lines.beancount
spec/beancount/show.sh spec/beancount/probes/margin-lines-errors.beancount
```

**Margin lines.** A line that starts in column 0 with `*` followed by any character (an org-mode heading, `*no-space`,
`** deeper`, `*;x`), or with `#` followed by anything that cannot start a tag name (`# x`, `#! x`, `##  x`), is a
comment and is skipped. A `*` or `#` alone on a line, and `#` followed by a tag character (`#tag`, `#_a`), is a
syntax error instead (`unexpected ASTERISK`, `unexpected HASH`, `unexpected TAG`); so is one of `!&?%` (`unexpected FLAG`)
or `:` (`unexpected COLON`) alone, while any character after it, a `\r` too, makes it a comment (format.md, "What ends an entry"). Inside a string that spans
lines, a line starting with `*` or `#` is part of the string (`margin-lines`). A `;` comment may follow either.

`show.sh` prints one row per posting: `id` (the first 6 characters of its transaction's id), account, posting flag, number, currency, cost number, cost currency, cost date, cost label, price number, price currency, line (here without the file name). A transaction row is `id,type,line,date,flag,payee,narration`.

## Output

date-slashes:

```text
bean-check: (no output, exit 0)
cd0dce,transaction,3,2026-01-02,*,,x
cd0dce,Assets:A,,1,EUR,,,,,,,4
cd0dce,Assets:B,,-1,EUR,,,,,,,5
```

comment-lines:

```text
bean-check: (no output, exit 0)
294382,transaction,6,2026-01-02,*,,comments around a transaction
294382,Assets:Bank,,1,EUR,,,,,,,8
294382,Equity:Opening,,-1,EUR,,,,,,,9
```

org-heading-lines:

```text
bean-check: (no output, exit 0)
4ba0d6,transaction,7,2026-01-02,*,,after org-mode headings
4ba0d6,Assets:A,,1,EUR,,,,,,,8
4ba0d6,Assets:B,,-1,EUR,,,,,,,9
```

hash-line:

```text
bean-check: (no output, exit 0)
ff7d1e,transaction,6,2026-01-02,*,,x
ff7d1e,Assets:A,,1,EUR,,,,,,,7
ff7d1e,Assets:B,,-1,EUR,,,,,,,8
```

margin-lines (the narration keeps its two inner lines):

```text
bean-check: (no output, exit 0)
eb9172,transaction,12,2026-01-02,*,,"a string that spans lines
* does not start a comment inside it
# nor does this one"
eb9172,Assets:A,,1,EUR,,,,,,,15
eb9172,Assets:B,,-1,EUR,,,,,,,16
```

margin-lines-errors (the first error is on line 3; the reference then goes on with `Invalid token` for each word):

```text
bean-check: margin-lines-errors.beancount:3: syntax error, unexpected TAG
bean-check: margin-lines-errors.beancount:3: Invalid token: 'at'
```
