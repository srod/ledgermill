# What bean-check reports besides balancing

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-10-22.

Status: **built**. every error below is a finding of `check()` (codes in spec/README.md), on the line given here, `document` excepted:
ledgermill cannot look at files, so a `document` gives an `ignored-syntax` warning on its line and the missing-file
error is not reported (the harness shows that one probe, `check-document-missing`, as a SKIP).

`bean-check` exits 1 when it prints any error, 0 otherwise. This note lists the errors a plausible
journal meets, apart from the ones in balancing.md, lots-and-booking.md and
inferred-cost-and-price.md, pad.md and balance-directive.md. Each entry gives the message, the line it
is reported on, and whether `bean-query` still lists the transaction. In which order several errors
come out, and so which one is first, is in check-order.md. The messages are for `details`; the engine
need not copy their wording.

Not errors (`check-accepted`): a `close` of an account that still holds money, a `note` after the
close, a `price`, `event`, `query` or `custom` that names an unknown account or currency, a
transaction with no posting, one posting with an elided amount. A repeated `option "title"` is not an
error either (`probes/option-title-twice.beancount`; the last one given counts, see
options-and-directives.md).

## Rule

**Account never opened.** `Invalid reference to unknown account 'A'`. The transaction's *header* line is
reported (not the posting's), once per unknown account of the transaction, so a transaction with two of
them has two errors on one line, in no fixed order. The directives that name an account are checked the
same way, each on its own line: `balance` (twice, balance-directive.md), `pad` (the directive and its
transaction, pad.md), `note`, and `document` (also when its file exists). bean-query lists the
transaction (`check-account-unknown`, `check-directive-accounts`).

**Account not active.** `Invalid reference to inactive account 'A'`, on the same lines as above, for a
date before the account's `open`, in any directive that names it (transaction, `pad` and its
transaction, `note`, `document`, `balance`), and for a date after its `close`, in a transaction or a
`pad` only: a `balance`, `note` or `document` dated after a `close` is accepted
(`check-directive-dates`). The day of the `open` and the day of the `close` are both fine, whatever
the order of the lines (`check-account-open-close-days`: a transaction written before the `open` of
its own day passes, and so does one written after the `close` of its own day). A `balance` before the
`open` is reported once, by the balance pass (check-order.md), unlike an unknown account. bean-query
lists the transaction (`check-account-dates`).

**Duplicate open.** `Duplicate open directive for A` on the later `open` in (date, line) order, for
each further one: three opens give two errors; an `open` after a `close` is one too
(`check-open-duplicate`).

**Close.** `Unopened account A is being closed` for a `close` of an account with no `open`, or whose
`open` is dated after the `close`; `Duplicate close directive for A` on the later of two closes (by
date, then line) (`check-close-errors`).

**Currency not allowed.** `Invalid currency C for account 'A'` when an account whose `open` lists
currencies gets a posting in another (units only: cost and price currencies are not checked,
`check-currency-constraint-ok`). It counts for an elided posting, whose currency is worked out, and for
a zero amount. One error per offending posting, all on the transaction's header line; for padding on
the `pad` line. bean-query lists the transaction (`check-currency-constraint`).

**Missing document.** `File does not exist: "PATH"` on the `document` line when the file is not there;
a relative path is read from the directory of the journal and shows absolute in the message. An existing
file is accepted, with tags, links and metadata (`check-document-missing`, `check-document-existing`).
ledgermill cannot look at files: it reads a `document` and reports `ignored-syntax` (warning).

**Duplicate commodity.** `Duplicate commodity directives for 'C'` on the later one (`check-commodity-duplicate`).

**Tags and metadata** (`check-tags-and-meta`), found while reading the file:
`poptag` of a tag not pushed, `Attempting to pop absent tag: 'T'`, on the `poptag` line; `popmeta` likewise
(`Attempting to pop absent metadata key: 'K'`); a `pushtag` or `pushmeta` still open at the end of the
file, `Unbalanced pushed tag: 'T'` / `Unbalanced metadata key 'K'; leftover metadata 'V'`, on **line 0**;
the same key twice in a transaction (`Duplicate metadata field on entry: ...`) or under a posting
(`Duplicate posting metadata field: ...`), both on the transaction's header line. The transaction is
still listed.

**Account names** (`check-account-names`). The root must be one of `Assets`, `Liabilities`, `Equity`,
`Income`, `Expenses`, else `Invalid account name: N` on the line of the name (the posting's own line
inside a transaction, so `balance`, `pad`, `note`, `close` each on their line); so is a component that
starts with a non-ASCII lowercase letter (`Assets:é`). A name the tokenizer cannot read at all gives
`Invalid token` instead: an ASCII lowercase component (`Assets:bank`), a lone root (`Assets`), a double
colon, an underscore. Non-ASCII uppercase letters (`Assets:Ünï`), digits (`Assets:1Fine`) and `-` inside
a component are fine. A transaction naming a bad account is still listed.

**Syntax** (`check-parse-errors`). One `Invalid token: 'X'` per unreadable word (a line of six words
gives six errors on its line), `syntax error, unexpected X, expecting ...` for a directive that stops
early (an incomplete line is reported on the *next* line when a newline follows, `unexpected EOL`; on
its own line at the end of a file without final newline, `unexpected end of file`; see "A directive cut short" below),
`ValueError: day is out of range for month` for an impossible date. What bean-query lists afterwards
depends on how the parser recovers: here the transaction right before the bad line is gone. ledgermill
returns no transaction for a file with a parse error (spec/README.md).

**A directive cut short** (`syntax-eol-*`, `syntax-eof-*`, `syntax-other-token-same-line`, 2026-12-02). When a
directive stops before something it needs (the string of a `note`, `event`, `query`, `custom`, `document`, `option`
or `plugin`; the account of an `open`, `close` or `pad`; the amount of a `balance` or a `price`; the currency of one
with a number; the tag of `pushtag`/`poptag`; the key of `pushmeta`/`popmeta`; the currency of a `commodity`; a
currency inside `{` in a posting), the newline is the unexpected token. `bean-check` puts that token on the line
*after* the one it ends, so the error is on the next line, even when that line is blank, a comment, the next
directive, or past the last line (a file whose last line is the short directive and ends in `\n` gets `N+1`; extra
blank lines after it change nothing). It does not matter what the line has after the last word: trailing blanks, a tab, a
`; comment`, or a CRLF end (`\r\n`) all give the line after. When the directive is at the very end of the file with no
newline (also with trailing blanks, a `; comment`, or a lone `\r`), the token is the end of the file and the error stays on
the directive's own line. Any other unexpected token (`note Assets:Bank 5`: `unexpected NUMBER`) is reported on
its own line. `balance Assets:Bank 1` with no currency is `unexpected EOL` on the next line too. A transaction header
with nothing after the flag is not an error. ledgermill's parser reports the same stop with a newline (or the end of the
input) as the unexpected token, and `check()` moves the line to the next one when a real `\n` follows the error; a bare `option`
or `plugin` is a `parse-error` too, not an unsupported option or plugin.

**Digits other than 0-9** (`check-digits-date`, `check-digits-time`, 2026-10-27). Only ASCII digits are digits. A
date written with other ones (`٢٠٢٦-01-02`, Arabic-Indic) is `Invalid token: '٢٠٢٦-01-02'` on its line; a
`time:` metadata value in them (`١:٢٣`) is `Invalid account name: ١:٢٣` on the metadata line, and bean-query
still lists the transaction. ledgermill gives a `parse-error` on the same line and returns the file unchanged from
`format()`. (Its parser used to panic on both.)

**A one-letter currency glued to the next character** (`check-one-letter-currency-cost`, `-cost-comma`, `-crlf`,
`-eof`, `-list`, `-first`, `-accepted`, 2026-10-28). A currency of one capital letter (`X`) is only read when a
space, a tab or the end of the line (`\n`) comes right after the letter. With anything else after it, and unless
that makes a longer currency, the word is `Invalid token: 'X}'` (the word as far as the next space) on the line
of the letter, and the transaction is gone from bean-query. "Anything else" is every printable ASCII character
except `A-Z`, `0-9` and `'._-`: `} , @ { ; " ~ ( ) * / : # ...` and the lowercase letters, but also `\r` (so a CRLF
file with `1 X` at the end of a line is an error, while `1 AB` there is fine), the end of the file when there is
no final newline, and any non-ASCII character. The characters `'._-` are not an error by themselves because
they grow a longer currency, but a currency has to end in a letter or a digit: after the letter take the run of
`[A-Z0-9'._-]`; if some prefix of the run ends in `[A-Z0-9]` the word is a (longer) currency and nothing is
wrong (`X1`, `XB`, `X.B`, `X'B`, `X_B`, `X-B`, `X-1`, `X..B`), otherwise it is an error (`X.}`, `X-}`, `X._}`,
`X..}`). It does not matter where the currency is: units, a cost (`{2 X}`, `{{2 X}}`, `{2X}`, `{2 X, 2026-01-01}`),
a price, a number glued to it (`1.5X}`), a minus sign before it (`-X}`), the currencies of an `open`
(`open Assets:A X,Y`), a metadata value (`k: X,`), a `custom` value, the header (`2026-01-02 P"x"`), a word at
the margin or an indented one. With two such lines the first is the first error.

Not an error: the letter inside a string (a string can span lines), after a `;`, on a margin comment line
(`* X}`), in an account name (`Assets:Foo-X`), in a tag or a link (`#X`, `^X`), after another capital or after a
`/` (`/X}` is a currency). The flag letters of a header (`2026-01-02 P "x"`) and of a posting (`  P Assets:A`)
are a letter followed by a space. ledgermill finds the lines by reading the text before the parser does (the
parser accepts `{2 X}` and `X;`), and gives a `parse-error` on the first of them, merged with the parser's own
errors in file order; `format()` returns the file unchanged. `/X` is not in the accepted probe because ledgermill
refuses a `/` in a posting as a number expression (`unsupported-syntax`) for a reason that has nothing to do with this.

**Open with a bad booking method.** `Invalid booking method: M` on the `open` line (ledgermill:
`unsupported-booking-method`, lots-and-booking.md).

**Cost and price in two currencies** (`cost-price-currency-*`, 2026-12-25). `Cost and price currencies must match: EUR
!= USD`, the cost's currency first, on the *posting*. It is for a posting whose cost **writes a currency** and whose
price (`@` or `@@`) **writes a currency**, the two being different. A total price on units left out is not one (below).

- **What counts as written.** Any cost that names a currency: `{2 EUR}`, `{{12 EUR}}`, `{2 # 1 EUR}`, `{# 12 EUR}`,
  `{EUR}`, `{{EUR}}`, with or without a date and a label. The price's currency may be a commodity (`@ 9 AAA`).
- **Nothing else matters**: a purchase or a sale, the price's number (zero; negative; left out, `@ USD`, see the crash
  below), the units (zero, or their number, commodity or both left out; see the total price below), the booking method (all seven, `AVERAGE`
  too), whether the account is open, whether booking then succeeds. One error per posting as written: a sale that
  takes two lots has one, two such postings in a transaction have two.
- **No error when one side writes none.** A price without a currency takes the cost's (`{2 EUR} @ 9`, `@@ 9`; a bare
  `@` too writes none). A cost without one (`{}`, `{2}`, `{2026-01-02}`, `{"lot"}`) takes the price's, not the
  held lot's: a sale of a EUR lot with a price in USD is then `No position matches` on the header, and a purchase paid
  in EUR does not balance.
- **No error for a total price on units left out** (`AAA {2 EUR} @@ 9 USD`): the reference rejects that price first
  (`Total price on a posting without units`) and reads the posting without it
  (`cost-price-currency-total-units-left-out`). So is one without a number (`@@ USD`, `@@ EUR`, with a cost or without,
  `cost-price-currency-total-units-left-out-bare`); a single `@ USD` there is kept, and is the error. ledgermill reports
  the rejection as `cannot-infer-units`.

It is found while the file is read, like a price written with a minus sign (check-order.md, step 1): it comes before
every booking error, and is reported even for a transaction that an unreadable line spoils. A negative price in
another currency than the cost gives both, `Negative prices are not allowed` first. The transaction is **kept**:
booking treats it as it would without the error, so bean-query lists its postings with cost and price, unless a
booking error drops it (`Not enough lots`, `Too many missing numbers`), and then both errors are reported.
`implicit_prices` still adds the price (`9 USD`), and `sellgains` still reports what it finds.

ledgermill reports `booking-error` with `details.reason: cost-and-price-currencies-differ` on the posting and keeps
the transaction where the reference keeps it. In a file that does not read it finds the error in the text, one line at
a time (`cost-price-currency-syntax-forms`), and misses a posting that a string spanning lines cuts in two. As for
negative prices there, it also reports a line the reference drops after a syntax error earlier in the same entry, and
not the `Total price on a posting without units` of such a file. A line which already has a parse error shows only
that one, where the reference gives both (`{2 EUR, 2026-01-02, 2026-01-03} @ 9 USD`: `Duplicate date` and the
currencies). The postings below a header or date line which cannot be read (`2026-13-04`) are reported, though the
reference drops them. A total-only cost (`{# 12 EUR}`) is refused before
the file is read, so nothing is said of its currencies; and when a file of a set does not read, the other files
are not looked at.

**Reference crashes**, left out of the rule: a purchase whose cost writes its number and whose price has none
(`6 BBB {2 EUR} @ USD`, and `@ EUR` too: `AttributeError: 'CostSpec' object has no attribute 'number'`), and zero
units at a cost with a total part (`0 BBB {2 # 0 EUR} @ 9 USD`: `decimal.InvalidOperation`, as `0 BTC {{10 EUR}}`
below). Do not put either in a probe.

**Which line a booking error is on.** Matching a reduction against the lots is reported on the
transaction's *header* (`Not enough lots to reduce`, `No position matches`, `Ambiguous matches`). The others
are on the *posting* the reference blames, never the header:

- `You may not have more than one auto-posting per currency`: the **last** posting without an amount (the
  second of two, the third of three; with an amount-bearing posting first, still the last elided one).
- `Could not resolve units currency` (a posting with a cost or a price whose units name no commodity, `7 {}`,
  or are left out, `{10 EUR}`, `@ 12.5 EUR`, in an account which holds no commodity or several): that posting.
- `Too many missing numbers for currency group` and `Failed to categorize posting N`: the first posting of
  the group that lacks a number (a cost to work out `4 BTC {}`, or `BTC {}` with no units, or an incomplete
  `EUR` amount), whichever of them is written first; `N` is not a line.
- `Negative prices are not allowed`: the posting (the reference then also prints `Transaction does not
  balance` on the header, later). **Next to a cost** (`-5 STOCK {10 EUR} @ -12 EUR`, `@@ -60 EUR`) it is the
  same error on each such posting, but the transaction is **kept**, bean-query lists it, and nothing says it does not balance, for the
  weight of the posting is its cost (`sellgains-negative-price`, sellgains.md). ledgermill reports `booking-error` with
  `details.reason: negative-price` on the posting and keeps the transaction there; without a cost it leaves it out. The price
  is listed **without its sign**, and so is the entry `implicit_prices` makes from it (`negative-price-beside-cost`). The error
  is a parsing-step error of check-order.md, in file order with the unreadable tokens and before the booking errors; ledgermill
  finds it in the text of a file that does not read, for a price that is one signed number (`@ -12 EUR`, `@@ -60 EUR`); a price that
  is an expression is not evaluated there, so `@ (1 - 3) EUR` and `@ -3 + 1 EUR` are missed, and `@ -1 + 3 EUR`, which is 2 EUR and
  no error in the reference, is not taken for one (`negative-price-expression`).
- `Cost is negative` (an inferred cost): the posting (`lots-inferred-cost-negative-result`).

**Zero units at a cost.** `Amount is zero: "0 BTC"` on the *posting* of zero units that has a written cost
(`0 BTC {10 EUR}`, also `-0` and `0.00`, in any position of the transaction). Zero units plain, or with a price
(`@ 10 EUR`), are accepted, and `0 BTC {}` is another case (inferred-cost-and-price.md). bean-query **still lists**
the transaction, with its cost (`10 EUR`, dated) on the zero posting, and the zero counts for nothing in balances.
It comes before the balance errors in the order of check-order.md (booking step). `0 BTC {{10 EUR}}` (zero units
with a total cost) makes bean-query crash with a Python error, so it is not probed and must not be run.
ledgermill reports `booking-error` with `details.reason: zero-amount-at-cost` on the posting and keeps the transaction.

ledgermill reports `booking-error` on those lines. Its reasons `cannot-infer-units`,
`cannot-infer-price` and `cannot-infer-price-currency` come from a case the probes above do not produce
(ordinary shapes end in one of the errors above, the rest make the reference crash), so their line is
**unprobed**: they stay on the header.

## Probe

`probes/check-account-unknown.beancount`, `probes/check-account-dates.beancount`,
`probes/check-account-open-close-days.beancount`, `probes/check-directive-dates.beancount`,
`probes/check-open-duplicate.beancount`,
`probes/check-close-errors.beancount`, `probes/check-currency-constraint.beancount`,
`probes/check-currency-constraint-ok.beancount`, `probes/check-directive-accounts.beancount`,
`probes/check-document-missing.beancount`, `probes/check-document-existing.beancount`,
`probes/check-commodity-duplicate.beancount`, `probes/check-tags-and-meta.beancount`,
`probes/check-account-names.beancount`, `probes/check-parse-errors.beancount`,
`probes/check-digits-date.beancount`, `probes/check-digits-time.beancount`,
`probes/check-one-letter-currency-{cost,cost-comma,crlf,eof,list,first,accepted}.beancount`,
`probes/syntax-eol-*.beancount`, `probes/syntax-eof-*.beancount`, `probes/syntax-other-token-same-line.beancount`,
`probes/check-accepted.beancount`, and for the booking lines `probes/booking-line-no-units-currency.beancount`,
`probes/booking-line-price-without-units.beancount`, `probes/booking-line-units-missing-number.beancount`,
`probes/booking-line-negative-price.beancount`, `probes/negative-price-expression.beancount`,
`probes/negative-price-beside-cost.beancount` (`show-implicit.sh`),
`probes/booking-line-second-posting.beancount`,
`probes/booking-line-missing-number-first.beancount`, `probes/booking-line-three-elided.beancount`,
`probes/booking-line-elided-after-amounts.beancount`, `probes/booking-line-not-enough-lots.beancount`,
`probes/booking-line-no-matching-lot.beancount`, `probes/booking-zero-amount-at-cost.beancount`,
`probes/booking-zero-amount-at-cost-places.beancount`, `probes/booking-zero-amount-at-cost-negative.beancount`,
`probes/booking-zero-amount-at-cost-second.beancount`, `probes/booking-zero-amount-plain.beancount`,
`probes/booking-zero-amount-with-price.beancount` (and the existing `lots-inferred-cost-negative-result`), and
`probes/cost-price-currency-forms.beancount`, `probes/cost-price-currency-accepted.beancount`,
`probes/cost-price-currency-no-cost-currency.beancount`, `probes/cost-price-currency-units.beancount`,
`probes/cost-price-currency-methods.beancount`, `probes/cost-price-currency-order.beancount`,
`probes/cost-price-currency-syntax.beancount`, `probes/cost-price-currency-implicit.beancount`,
`probes/cost-price-currency-sellgains.beancount`, `probes/cost-price-currency-total-units-left-out.beancount`,
`probes/cost-price-currency-total-units-left-out-bare.beancount`, `probes/cost-price-currency-syntax-forms.beancount`,
`probes/cost-price-currency-syntax-slashed.beancount`, and, for forms ledgermill refuses,
`probes/refused/cost-price-currency-{price-number,total-only,price-without-currency,average}.beancount`

Command:

```sh
spec/beancount/show.sh spec/beancount/probes/check-account-unknown.beancount
spec/beancount/show.sh spec/beancount/probes/check-account-dates.beancount
spec/beancount/show.sh spec/beancount/probes/check-account-open-close-days.beancount
spec/beancount/show.sh spec/beancount/probes/check-directive-dates.beancount
spec/beancount/show.sh spec/beancount/probes/check-open-duplicate.beancount
spec/beancount/show.sh spec/beancount/probes/check-close-errors.beancount
spec/beancount/show.sh spec/beancount/probes/check-currency-constraint.beancount
spec/beancount/show.sh spec/beancount/probes/check-currency-constraint-ok.beancount
spec/beancount/show.sh spec/beancount/probes/check-directive-accounts.beancount
spec/beancount/show.sh spec/beancount/probes/check-document-missing.beancount
spec/beancount/show.sh spec/beancount/probes/check-document-existing.beancount
spec/beancount/show.sh spec/beancount/probes/check-commodity-duplicate.beancount
spec/beancount/show.sh spec/beancount/probes/check-tags-and-meta.beancount
spec/beancount/show.sh spec/beancount/probes/check-account-names.beancount
spec/beancount/show.sh spec/beancount/probes/check-parse-errors.beancount
spec/beancount/show.sh spec/beancount/probes/check-digits-date.beancount
spec/beancount/show.sh spec/beancount/probes/check-digits-time.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-cost.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-cost-comma.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-crlf.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-eof.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-list.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-first.beancount
spec/beancount/show.sh spec/beancount/probes/check-one-letter-currency-accepted.beancount
spec/beancount/show.sh spec/beancount/probes/check-accepted.beancount
spec/beancount/verdicts.sh spec/beancount/probes/booking-line-*.beancount   # the first error of each
spec/beancount/run-ref.sh bean-check spec/beancount/probes/syntax-eol-note.beancount   # and the other syntax-* probes
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-forms.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-accepted.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-no-cost-currency.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-units.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-methods.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-order.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-syntax.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-implicit.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-sellgains.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-total-units-left-out.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-syntax-forms.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-total-units-left-out-bare.beancount
spec/beancount/show.sh spec/beancount/probes/cost-price-currency-syntax-slashed.beancount
spec/beancount/show.sh spec/beancount/probes/refused/cost-price-currency-price-number.beancount
spec/beancount/show.sh spec/beancount/probes/refused/cost-price-currency-total-only.beancount
spec/beancount/show.sh spec/beancount/probes/refused/cost-price-currency-price-without-currency.beancount
spec/beancount/show.sh spec/beancount/probes/refused/cost-price-currency-average.beancount
spec/beancount/show-implicit.sh spec/beancount/probes/cost-price-currency-implicit.beancount   # the prices added
```

`show.sh` prints one row per posting and one per transaction; here only the `bean-check:` lines and the transaction rows `id,type,line,date,flag,payee,narration` are kept. `bean-check:` lines are the errors it printed (the copy of the directive after each is left out), in its order; `(no output, exit 0)` means it accepts.

## Output

check-account-unknown:

```text
bean-check: check-account-unknown.beancount:3: Invalid reference to unknown account 'Expenses:Food'
bean-check: check-account-unknown.beancount:6: Invalid reference to unknown account 'Expenses:Food'
2e2d53,transaction,3,2026-01-02,*,,a posting to an account that was never opened
8ad856,transaction,6,2026-01-03,*,,"still listed after the error,with its other posting"
```

check-account-dates:

```text
bean-check: check-account-dates.beancount:6: Invalid reference to inactive account 'Expenses:Food'
bean-check: check-account-dates.beancount:9: Invalid reference to inactive account 'Expenses:Late'
8b5919,transaction,6,2026-01-02,*,,before the open date of Expenses:Food
d5b982,transaction,9,2026-01-03,*,,after the close of Expenses:Late
```

check-account-open-close-days:

```text
bean-check: (no output, exit 0)
bdc8ef,transaction,1,2026-01-01,*,,written before the open directives of its own date
9fdd1e,transaction,7,2026-01-02,*,,written after the close of its own date
```

check-directive-dates:

```text
bean-check: check-directive-dates.beancount:8: Invalid reference to inactive account 'Assets:Late'
bean-check: check-directive-dates.beancount:6: Invalid reference to inactive account 'Assets:Late'
bean-check: check-directive-dates.beancount:7: Invalid reference to inactive account 'Assets:Late'
bean-check: check-directive-dates.beancount:12: Invalid reference to inactive account 'Assets:Closed'
bean-check: check-directive-dates.beancount:12: Invalid reference to inactive account 'Assets:Closed'
c7f68b,transaction,12,2026-01-04,P,,(Padding inserted for Balance of 5 EUR for difference 5 EUR)
```

check-open-duplicate:

```text
bean-check: check-open-duplicate.beancount:6: Duplicate open directive for Assets:C
bean-check: check-open-duplicate.beancount:7: Duplicate open directive for Assets:C
bean-check: check-open-duplicate.beancount:2: Duplicate open directive for Assets:A
bean-check: check-open-duplicate.beancount:10: Duplicate open directive for Assets:D
bean-check: check-open-duplicate.beancount:3: Duplicate open directive for Assets:B
```

check-close-errors:

```text
bean-check: check-close-errors.beancount:6: Unopened account Assets:B is being closed
bean-check: check-close-errors.beancount:3: Duplicate close directive for Assets:A
bean-check: check-close-errors.beancount:4: Unopened account Assets:Never is being closed
bean-check: check-close-errors.beancount:8: Duplicate close directive for Assets:C
```

check-currency-constraint:

```text
bean-check: check-currency-constraint.beancount:6: Invalid currency USD for account 'Expenses:Food'
bean-check: check-currency-constraint.beancount:9: Invalid currency EUR for account 'Assets:Usd'
bean-check: check-currency-constraint.beancount:12: Invalid currency GBP for account 'Assets:Bank'
5d73a1,transaction,6,2026-01-03,*,,posting in a currency the account does not allow
52b973,transaction,9,2026-01-04,*,,an elided posting gets the other currency
a1117d,transaction,12,2026-01-05,*,,a zero amount counts too
```

check-currency-constraint-ok:

```text
bean-check: (no output, exit 0)
055374,transaction,4,2026-01-02,*,,the cost currency is not checked
dcb2bb,transaction,7,2026-01-03,*,,nor the price currency
```

check-directive-accounts:

```text
bean-check: check-directive-accounts.beancount:4: Invalid reference to unknown account 'Assets:Never'
bean-check: check-directive-accounts.beancount:5: Invalid reference to unknown account 'Assets:Never'
```

check-document-missing:

```text
bean-check: check-document-missing.beancount:2: File does not exist: "/nonexistent/statement.pdf"
```

check-document-existing:

```text
bean-check: (no output, exit 0)
db7e89,transaction,7,2026-01-07,*,,a transaction after them
```

check-commodity-duplicate:

```text
bean-check: check-commodity-duplicate.beancount:2: Duplicate commodity directives for 'EUR'
bean-check: check-commodity-duplicate.beancount:5: Duplicate commodity directives for 'USD'
```

check-tags-and-meta:

```text
bean-check: check-tags-and-meta.beancount:1: Attempting to pop absent tag: 'never-pushed'
bean-check: check-tags-and-meta.beancount:4: Attempting to pop absent metadata key: 'other'
bean-check: check-tags-and-meta.beancount:8: Duplicate metadata field on entry: KeyValue(key='note', value='b')
bean-check: check-tags-and-meta.beancount:8: Duplicate posting metadata field: KeyValue(key='memo', value='b')
bean-check: check-tags-and-meta.beancount:0: Unbalanced pushed tag: 'left-open'
bean-check: check-tags-and-meta.beancount:0: Unbalanced metadata key 'trip'; leftover metadata 'x'
ffbe6a,transaction,8,2026-01-02,*,,the same metadata key twice
```

check-account-names:

```text
bean-check: check-account-names.beancount:5: Invalid account name: Asset:Typo
bean-check: check-account-names.beancount:6: Invalid account name: Assets:é
bean-check: check-account-names.beancount:7: Invalid token: 'Assets:bank'
bean-check: check-account-names.beancount:8: Invalid token: 'Assets'
bean-check: check-account-names.beancount:9: Invalid token: 'Assets::Double'
bean-check: check-account-names.beancount:11: Invalid account name: Asset:Typo
bean-check: check-account-names.beancount:13: Invalid account name: Asset:Typo
bean-check: check-account-names.beancount:13: Balance failed for 'Asset:Typo': expected 0 EUR != accumulated 1 EUR (1 too much)
c04503,transaction,10,2026-01-02,*,,the root is checked on every use
```

check-parse-errors:

```text
bean-check: check-parse-errors.beancount:7: Invalid token: 'this'
bean-check: check-parse-errors.beancount:7: Invalid token: 'line'
bean-check: check-parse-errors.beancount:7: Invalid token: 'is'
bean-check: check-parse-errors.beancount:7: Invalid token: 'not'
bean-check: check-parse-errors.beancount:7: Invalid token: 'a'
bean-check: check-parse-errors.beancount:7: Invalid token: 'directive'
bean-check: check-parse-errors.beancount:8: ValueError: day is out of range for month
bean-check: check-parse-errors.beancount:9: Invalid token: 'eur'
bean-check: check-parse-errors.beancount:14: syntax error, unexpected EOL
00df30,transaction,10,2026-01-04,*,,after the errors
```

syntax-eol-* and syntax-eof-* (`bean-check` run on each probe; the directive is on line 4, or 7 when it follows the
transaction; each probe has this one error):

```text
syntax-eol-note:               :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-event:              :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-balance:            :5: syntax error, unexpected EOL, expecting PLUS or MINUS or LPAREN or NUMBER
syntax-eol-open:               :5: syntax error, unexpected EOL, expecting ACCOUNT
syntax-eol-option-alone:       :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-plugin-alone:       :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-trailing-comment:   :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-comment-next:       :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-blank-next:         :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-crlf:               :5: syntax error, unexpected EOL, expecting STRING
syntax-eol-last-line:          :8: syntax error, unexpected EOL, expecting STRING
syntax-eol-last-blank-lines:   :8: syntax error, unexpected EOL, expecting STRING
syntax-eof-no-newline:         :7: syntax error, unexpected end of file, expecting STRING
syntax-eof-no-newline-spaces:  :7: syntax error, unexpected end of file, expecting STRING
syntax-eol-comment-at-eof:     :7: syntax error, unexpected end of file, expecting STRING
syntax-other-token-same-line:  :4: syntax error, unexpected NUMBER, expecting STRING
```

check-digits-date:

```text
bean-check: check-digits-date.beancount:3: Invalid token: '٢٠٢٦-01-02'
```

check-digits-time:

```text
bean-check: check-digits-time.beancount:5: Invalid account name: ١:٢٣
b6b532,transaction,4,2026-01-02,*,,a time in other digits
```

check-one-letter-currency-cost:

```text
bean-check: check-one-letter-currency-cost.beancount:5: Invalid token: 'X}'
```

check-one-letter-currency-cost-comma:

```text
bean-check: check-one-letter-currency-cost-comma.beancount:5: Invalid token: 'X,'
```

check-one-letter-currency-crlf (CRLF line endings):

```text
bean-check: check-one-letter-currency-crlf.beancount:5: Invalid token: 'X'
bean-check: check-one-letter-currency-crlf.beancount:6: Invalid token: 'X'
```

check-one-letter-currency-eof (no final newline):

```text
bean-check: check-one-letter-currency-eof.beancount:6: Invalid token: 'X'
```

check-one-letter-currency-list:

```text
bean-check: check-one-letter-currency-list.beancount:1: Invalid token: 'X,Y'
bean-check: check-one-letter-currency-list.beancount:2: Invalid token: 'P"x"'
```

check-one-letter-currency-first:

```text
bean-check: check-one-letter-currency-first.beancount:6: Invalid token: 'X}'
bean-check: check-one-letter-currency-first.beancount:10: Invalid token: 'Q,'
```

check-one-letter-currency-accepted:

```text
bean-check: (no output, exit 0)
0c4473,transaction,9,2026-01-02,*,,"a string with X} in it
and a second line with X} too"
64adde,transaction,13,2026-01-03,P,,flags are not currencies
960e25,transaction,16,2026-01-04,*,,
c34612,transaction,19,2026-01-05,*,,
5f41c2,transaction,22,2026-01-06,*,,
```

check-accepted:

```text
bean-check: (no output, exit 0)
d239d7,transaction,4,2026-01-02,*,,"one posting,amount elided"
434e42,transaction,6,2026-01-03,*,,no posting at all
8e6682,transaction,11,2026-01-05,*,,money before the close
```

booking-line-* (the first error `bean-check` printed; the header of each is two lines above the first posting, the
probes have one or two transactions):

```text
bean-check: booking-line-no-units-currency.beancount:7: Could not resolve units currency
bean-check: booking-line-price-without-units.beancount:7: Could not resolve units currency
bean-check: booking-line-units-missing-number.beancount:7: Too many missing numbers for currency group 'EUR'
bean-check: booking-line-negative-price.beancount:7: Negative prices are not allowed: -12.5 EUR (see ...)
bean-check: negative-price-expression.beancount:12: Invalid token: '¤' (then the negative prices at 16, 20, 24 and 28; not line 8)
bean-check: negative-price-beside-cost.beancount:12: Negative prices are not allowed: -9.50 EUR (see ...)
bean-check: negative-price-beside-cost.beancount:16: Negative prices are not allowed: -9 EUR (see ...)
bean-check: negative-price-beside-cost.beancount:24: Negative prices are not allowed: -4 EUR (see ...)
(the entries it makes: 2026-01-04 AAA 9.50 EUR, 2026-01-05 AAA 4.5 EUR, 2026-01-06 AAA 0.00 EUR, 2026-01-07 BBB 4 EUR)
bean-check: booking-line-second-posting.beancount:8: Failed to categorize posting 2
bean-check: booking-line-missing-number-first.beancount:6: Too many missing numbers for currency group 'EUR'
bean-check: booking-line-three-elided.beancount:9: You may not have more than one auto-posting per currency
bean-check: booking-line-elided-after-amounts.beancount:8: You may not have more than one auto-posting per currency
bean-check: booking-line-not-enough-lots.beancount:10: Not enough lots to reduce "-2 BTC {}": 1 BTC {10 EUR, 2026-01-02}
bean-check: booking-line-no-matching-lot.beancount:10: No position matches "Posting(account='Assets:Stock', units=-1 BTC, ...
```

booking-zero-amount-at-cost (bean-query still lists both postings; the plain and price probes print no error):

```text
bean-check: booking-zero-amount-at-cost.beancount:5: Amount is zero: "0 BTC"
5,Assets:Stock,0,10,EUR,2026-01-02
6,Assets:Bank,0,,,
```

The `-0`, `0.00` and second-position variants give the same error on the zero posting's line
(`0.00 BTC` in the message for the second).

`cost-price-currency-*`. A transaction row is a header in bean-query's `entries`: one which booking dropped is still
there, with no postings.

cost-price-currency-forms:

```text
bean-check: cost-price-currency-forms.beancount:11: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:15: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:19: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:23: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:27: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:31: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:35: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:40: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:44: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:48: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:52: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:56: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:60: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:64: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:68: Cost and price currencies must match: EUR != AAA
bean-check: cost-price-currency-forms.beancount:77: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:81: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-forms.beancount:82: Cost and price currencies must match: GBP != CHF
bean-check: cost-price-currency-forms.beancount:40: Too many missing numbers for currency group 'EUR'
bb4488,transaction,6,2026-01-02,*,,
75c101,transaction,10,2026-01-03,*,,per unit
d18630,transaction,14,2026-01-04,*,,total price
ac6857,transaction,18,2026-01-05,*,,total cost
fc9ff1,transaction,22,2026-01-06,*,,per unit and total
81bb82,transaction,26,2026-01-08,*,,cost currency only
b3cd01,transaction,30,2026-01-09,*,,"cost currency only,total"
507a9a,transaction,34,2026-01-10,*,,"date and label beside the cost,metadata under the posting"
99df8a,transaction,39,2026-01-11,*,,"cost currency only,nothing to work the cost out from"
4c0c7c,transaction,43,2026-01-12,*,,sale
74a3f2,transaction,47,2026-01-13,*,,"sale,total price"
b08aad,transaction,51,2026-01-14,*,,"sale,total cost"
18644b,transaction,55,2026-01-15,*,,"sale,per unit and total"
f1b611,transaction,59,2026-01-16,*,,"sale,cost currency only"
ea7f4f,transaction,63,2026-01-17,*,,sale at a price of zero
4441cd,transaction,67,2026-01-18,*,,a price in a commodity
768206,transaction,71,2026-01-19,*,,a second lot
e6fc12,transaction,76,2026-01-20,*,,one posting over two lots: one error
76228b,transaction,80,2026-01-21,*,,"two postings,two errors"
```

cost-price-currency-accepted:

```text
f1b007,transaction,5,2026-01-02,*,,
d8f2b3,transaction,9,2026-01-03,*,,same currency
fa8ce5,transaction,13,2026-01-06,*,,cost without a currency: it is the price's
a16741,transaction,17,2026-01-07,*,,"cost left out,paid in the price's currency"
```

cost-price-currency-no-cost-currency:

```text
bean-check: cost-price-currency-no-cost-currency.beancount:10: No position matches ...
bean-check: cost-price-currency-no-cost-currency.beancount:14: No position matches ...
bean-check: cost-price-currency-no-cost-currency.beancount:18: No position matches ...
bean-check: cost-price-currency-no-cost-currency.beancount:22: No position matches ...
bean-check: cost-price-currency-no-cost-currency.beancount:26: Transaction does not balance: (-12 EUR)
bean-check: cost-price-currency-no-cost-currency.beancount:30: Transaction does not balance: (12 USD, -12 EUR)
bean-check: cost-price-currency-no-cost-currency.beancount:34: Transaction does not balance: (-12 EUR)
bean-check: cost-price-currency-no-cost-currency.beancount:38: Transaction does not balance: (-12 EUR)
c2f9a2,transaction,6,2026-01-02,*,,
d8a313,transaction,10,2026-01-03,*,,"sale,empty cost"
abb018,transaction,14,2026-01-04,*,,"sale,a number"
81d7c9,transaction,18,2026-01-05,*,,"sale,a date"
973dc5,transaction,22,2026-01-06,*,,"sale,a label"
a8d397,transaction,26,2026-01-07,*,,"purchase,empty cost"
eea3bd,transaction,30,2026-01-08,*,,"purchase,a number"
24fc09,transaction,34,2026-01-09,*,,"purchase,a date"
2183b9,transaction,38,2026-01-10,*,,"purchase,a label"
```

cost-price-currency-units:

```text
bean-check: cost-price-currency-units.beancount:16: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:20: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:24: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:28: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:32: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:36: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-units.beancount:28: Amount is zero: "0 AAA"
bean-check: cost-price-currency-units.beancount:32: Amount is zero: "0 BBB"
bean-check: cost-price-currency-units.beancount:36: Too many missing numbers for currency group 'EUR'
4008f7,transaction,8,2026-01-02,*,,
a21ac2,transaction,15,2026-01-03,*,,no number
8ea808,transaction,19,2026-01-04,*,,no commodity
a03ab5,transaction,23,2026-01-05,*,,no units at all
f2f708,transaction,27,2026-01-06,*,,zero units
8b4fb0,transaction,31,2026-01-07,*,,"zero units,total price"
997daf,transaction,35,2026-01-08,*,,"zero units,cost currency only"
```

cost-price-currency-methods:

```text
bean-check: cost-price-currency-methods.beancount:16: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-methods.beancount:24: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-methods.beancount:32: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-methods.beancount:40: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-methods.beancount:48: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-methods.beancount:56: Cost and price currencies must match: EUR != USD
13a14c,transaction,11,2026-01-02,*,,
be0ee6,transaction,19,2026-01-02,*,,
02f9bb,transaction,27,2026-01-02,*,,
094eea,transaction,35,2026-01-02,*,,
7e5e4f,transaction,43,2026-01-02,*,,
f1d187,transaction,51,2026-01-02,*,,
666c04,transaction,15,2026-01-03,*,,Strict sale
48d06b,transaction,23,2026-01-03,*,,Size sale
6e21a9,transaction,31,2026-01-03,*,,None sale
85d3fe,transaction,39,2026-01-03,*,,Fifo sale
bd5851,transaction,47,2026-01-03,*,,Lifo sale
9416f8,transaction,55,2026-01-03,*,,Hifo sale
```

cost-price-currency-total-only (in `probes/refused/`):

```text
bean-check: cost-price-currency-total-only.beancount:6: Cost and price currencies must match: EUR != USD
063a4d,transaction,5,2026-01-07,*,,
```

cost-price-currency-price-without-currency (in `probes/refused/`):

```text
01271a,transaction,6,2026-01-02,*,,
9df045,transaction,10,2026-01-04,*,,
b2cb43,transaction,14,2026-01-05,*,,
526a50,transaction,18,2026-01-08,*,,neither has a currency
```

cost-price-currency-average (in `probes/refused/`):

```text
bean-check: cost-price-currency-average.beancount:10: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-average.beancount:9: AVERAGE method is not supported
80308a,transaction,5,2026-01-02,*,,
7a2192,transaction,9,2026-01-03,*,,
```

cost-price-currency-order:

```text
bean-check: cost-price-currency-order.beancount:15: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:19: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:23: Negative prices are not allowed: -9 USD (see ...)
bean-check: cost-price-currency-order.beancount:23: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:27: Negative prices are not allowed: -9 USD (see ...)
bean-check: cost-price-currency-order.beancount:27: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:31: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:32: Negative prices are not allowed: -9 EUR (see ...)
bean-check: cost-price-currency-order.beancount:36: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:40: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:44: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:45: Invalid account name: Asset:Bad
bean-check: cost-price-currency-order.beancount:47: Attempting to pop absent tag: 'never-pushed'
bean-check: cost-price-currency-order.beancount:52: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-order.beancount:0: Unbalanced pushed tag: 'left-open'
bean-check: cost-price-currency-order.beancount:36: Cost is negative: ...
bean-check: cost-price-currency-order.beancount:14: Not enough lots to reduce "-99 AAA {2 EUR}": 2 AAA {2 EUR, 2026-01-02}
bean-check: cost-price-currency-order.beancount:10: Not enough lots to reduce "-99 AAA {2 EUR}": 2 AAA {2 EUR, 2026-01-02}
bean-check: cost-price-currency-order.beancount:43: Invalid reference to unknown account 'Asset:Bad'
bean-check: cost-price-currency-order.beancount:39: Invalid reference to unknown account 'Assets:Nope'
bean-check: cost-price-currency-order.beancount:18: Transaction does not balance: (5 EUR)
c06222,transaction,6,2026-01-02,*,,
32349d,transaction,51,2026-01-11,*,,after a tag push which stays open
d4186a,transaction,43,2026-01-12,*,,a bad account name on the next line
e465cf,transaction,39,2026-01-13,*,,an account never opened
1fbe08,transaction,35,2026-01-14,*,,negative cost
c3dd28,transaction,30,2026-01-15,*,,negative price on a later posting than the currency error
64abc9,transaction,26,2026-01-16,*,,the same with a total price
280c7c,transaction,22,2026-01-17,*,,negative price and another currency on one posting
f4a6d3,transaction,18,2026-01-18,*,,does not balance
0dc42a,transaction,14,2026-01-19,*,,one posting with both errors: sells too many
8d81b7,transaction,10,2026-01-20,*,,"sells too many,dated later,written first"
```

cost-price-currency-syntax:

```text
bean-check: cost-price-currency-syntax.beancount:11: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax.beancount:12: Invalid token: '¤'
bean-check: cost-price-currency-syntax.beancount:15: Cost and price currencies must match: EUR != USD
9ef785,transaction,6,2026-01-02,*,,
1be496,transaction,14,2026-01-04,*,,
```

cost-price-currency-implicit:

```text
bean-check: cost-price-currency-implicit.beancount:11: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-implicit.beancount:15: Cost and price currencies must match: EUR != USD
d4f581,transaction,6,2026-01-02,*,,
848e1e,transaction,10,2026-01-03,*,,
6b43f1,transaction,14,2026-01-04,*,,
```

cost-price-currency-sellgains:

```text
bean-check: cost-price-currency-sellgains.beancount:12: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-sellgains.beancount:17: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-sellgains.beancount:11: Invalid price vs. proceeds/gains: (27 USD) vs. (6 EUR); difference: (27 USD, -6 EUR)
8379da,transaction,7,2026-01-02,*,,
5eb633,transaction,11,2026-01-03,*,,cash in the cost's currency
ff1905,transaction,16,2026-01-04,*,,cash in the price's currency
```

cost-price-currency-price-number:

```text
bean-check: cost-price-currency-price-number.beancount:11: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-price-number.beancount:15: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-price-number.beancount:19: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-price-number.beancount:11: Too many missing numbers for currency group 'EUR'
bean-check: cost-price-currency-price-number.beancount:15: Too many missing numbers for currency group 'EUR'
bean-check: cost-price-currency-price-number.beancount:19: Too many missing numbers for currency group 'EUR'
bean-check: cost-price-currency-price-number.beancount:23: Too many missing numbers for currency group 'EUR'
216fde,transaction,6,2026-01-02,*,,
763841,transaction,10,2026-01-03,*,,
ff4c96,transaction,14,2026-01-04,*,,
23779e,transaction,18,2026-01-05,*,,
44df09,transaction,22,2026-01-06,*,,"no price at all: no currency,no currency error"
```

cost-price-currency-total-units-left-out:

```text
bean-check: cost-price-currency-total-units-left-out.beancount:15: Total price on a posting without units: 9 USD.
bean-check: cost-price-currency-total-units-left-out.beancount:19: Negative prices are not allowed: -9 USD (see ...)
bean-check: cost-price-currency-total-units-left-out.beancount:19: Total price on a posting without units: 9 USD.
bean-check: cost-price-currency-total-units-left-out.beancount:23: Negative prices are not allowed: -9 USD (see ...)
bean-check: cost-price-currency-total-units-left-out.beancount:23: Cost and price currencies must match: EUR != USD
53f9b8,transaction,8,2026-01-02,*,,
22effd,transaction,14,2026-01-03,*,,"total price,units left out"
4e3b29,transaction,18,2026-01-05,*,,"negative total price,units left out"
7f3c09,transaction,22,2026-01-06,*,,"negative price in another currency,units written"
```

cost-price-currency-total-units-left-out-bare (the reference's message has two spaces where the number is not):

```text
bean-check: cost-price-currency-total-units-left-out-bare.beancount:16: Total price on a posting without units:  USD.
bean-check: cost-price-currency-total-units-left-out-bare.beancount:20: Total price on a posting without units:  EUR.
bean-check: cost-price-currency-total-units-left-out-bare.beancount:24: Total price on a posting without units:  USD.
bean-check: cost-price-currency-total-units-left-out-bare.beancount:28: Total price on a posting without units:  USD.
bean-check: cost-price-currency-total-units-left-out-bare.beancount:27: Transaction does not balance: (6 EUR)
410a52,transaction,9,2026-01-02,*,,
2803fc,transaction,15,2026-01-03,*,,a currency other than the cost's
9cf486,transaction,19,2026-01-04,*,,the cost's currency
3106fc,transaction,23,2026-01-05,*,,"glued,on a flagged posting"
59b07b,transaction,27,2026-01-06,*,,no cost
```

cost-price-currency-syntax-slashed:

```text
bean-check: cost-price-currency-syntax-slashed.beancount:7: Cost and price currencies must match: /6J != /7J
bean-check: cost-price-currency-syntax-slashed.beancount:10: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-slashed.beancount:11: Cost and price currencies must match: EUR != /7J
bean-check: cost-price-currency-syntax-slashed.beancount:12: Cost and price currencies must match: /2EUR != EUR
bean-check: cost-price-currency-syntax-slashed.beancount:13: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-slashed.beancount:14: Total price on a posting without units: 9 USD.
bean-check: cost-price-currency-syntax-slashed.beancount:18: Invalid token: '¤'
bean-check: cost-price-currency-syntax-slashed.beancount:14: Too many missing numbers for currency group 'EUR'
4c21b4,transaction,6,2026-01-02,*,,
```

cost-price-currency-syntax-forms:

```text
bean-check: cost-price-currency-syntax-forms.beancount:13: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-forms.beancount:14: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-forms.beancount:15: Cost and price currencies must match: EUR != /AB
bean-check: cost-price-currency-syntax-forms.beancount:16: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-forms.beancount:19: Cost and price currencies must match: EUR != B2B
bean-check: cost-price-currency-syntax-forms.beancount:20: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-forms.beancount:21: Total price on a posting without units: 9 USD.
bean-check: cost-price-currency-syntax-forms.beancount:22: Total price on a posting without units: 9 USD.
bean-check: cost-price-currency-syntax-forms.beancount:23: Cost and price currencies must match: EUR != USD
bean-check: cost-price-currency-syntax-forms.beancount:27: Invalid token: '¤'
bean-check: cost-price-currency-syntax-forms.beancount:16: Too many missing numbers for currency group 'EUR'
a9d273,transaction,6,2026-01-02,*,,in a header: {2 EUR} @ 9 USD
9b3a37,transaction,11,2026-01-03,*,,
```

The prices `implicit_prices` adds in `cost-price-currency-implicit` (date, currency, number, quote currency):

```text
2026-01-02,AAA,2,EUR
2026-01-03,AAA,9,USD
2026-01-04,BBB,1.5,USD
```
