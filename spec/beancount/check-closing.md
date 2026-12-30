# `plugin "beancount.plugins.check_closing"`

Reference: Beancount 3.2.3 and beanquery 0.2.0, 2026-12-30. These observations use the default plugin pipeline.

## Rule

- The exact key `closing` on a **posting** is the marker. It is not read from transaction metadata; a
  transaction-level `closing: FALSE` also does not suppress a posting marker. A different key such as
  `closing-note` has no effect.
- The marker is tested by the truth of its parsed value, not by whether the key exists or whether its value is
  literally `TRUE`. `TRUE`, `2`, `"FALSE"` and a date trigger it. `FALSE`, `0.00`, `""`, a bare `closing:` and
  `0 USD` do not. On a match, only the posting's `closing` key is removed; other metadata and non-triggering
  keys stay. `PRINT` shows this difference. The `expressions` probe also confirms that expressions and
  amounts use their evaluated number, `NULL` is false, and a currency, tag or account is true. A link
  such as `^tag` is not a valid value: the parser rejects the metadata line before the plugin runs.
- Each matching **booked** posting adds one ordinary `balance` for its account, with integer `0` in the
  posting's **units currency** (not the cost or price currency) on the **next calendar day**. It has no explicit
  tolerance. Its source is `<check_closing>:0`, not the posting, transaction or plugin line. A zero-unit
  posting can trigger it. A FIFO reduction split across two lots gives two assertions in the same currency;
  one elided posting filled in for two currencies gives one assertion per booked currency. The rejected
  auto-postings in the booking probe give no assertions, but a booked transaction later found unbalanced
  still does.
- As with a written [balance assertion](balance-directive.md), it checks the account and its descendants at
  the start of the assertion day. Transactions later on the marked day count; transactions on the assertion
  day do not. Other currencies are not checked unless another posting triggers their own assertion. With
  default settings a residual of `0.01 USD` fails. Passing and failing generated assertions both appear in
  `bean-query PRINT`; the plugin itself adds no transaction, posting or `close`.

## Plugin and finding order

Only the root file enables the plugin, wherever the line appears there. The run sees booked postings from
both the root and its includes. Both `""` and `"settings"` as the second string fail to apply the plugin at
`<load>:0` in the reference. The marker stays and no assertion is added. Ledgermill refuses any configuration
string with `unsupported-syntax` (`details.construct: "plugin"`, `details.name: "beancount.plugins.check_closing"`).

- Within the same assertion day, generated assertions keep transaction order (date, then line in the
  single-file probe), then booked posting order. They precede written assertions of that day (line 0 before
  the written lines), but not written assertions from earlier days. They are **not deduplicated**: multiple
  marked postings can yield identical assertions, even within a transaction. A successful second plugin run
  over the same entries adds none because the first removed the triggering markers.
- `noduplicates` before `check_closing` does not see the generated assertions. After it, it reports identical
  generated assertions at `<check_closing>:0` before any balance failure. Ordinary duplicate-balance
  validation instead reports *different* expected amounts, on the later assertion (the written line in this
  case). A written zero matching a generated zero gives no such error.
- Generated assertions join the same balance pass as explicit ones, after booking and plugin findings and
  [padding](pad.md), before the later account, duplicate-balance and transaction validation passes. They
  also take part in normal balance-account checks: a disallowed currency reports a balance error at
  `<check_closing>:0` before any failure to meet that assertion. An unknown account reports once in the
  balance pass and again in later validation. `auto_accounts` opens the marked, otherwise unopened account
  on the posting day in both plugin orders tested. It removes the unknown-account findings, not the failed
  balance. If the account opens only after the assertion, the inactive-account finding comes in later
  validation, not in the balance pass.
- An active pad can act on a generated assertion. Padding uses the pad's date and transaction source as
  usual; both padding postings use the triggering assertion's source, here `<check_closing>:0`. The generated
  assertion can consume the pad's opportunity for its currency even if no adjustment is needed. When
  sorted by date, filename and line, padding postings at `<check_closing>:0` follow postings from real
  absolute paths on the same day.

### Last representable date

A triggering posting on `9999-12-31` aborts that plugin run with an error at `<load>:0`. **No generated assertion
from the failed run survives**, including those for earlier transactions. Marker removal is not rolled back:
`PRINT` shows the earlier marker and the overflowing marker gone, but a later marker on the same transaction
untouched. With two plugin lines the second hits that remaining marker and also fails; it is then gone too.
A posting on `9999-12-30` can still generate an assertion on `9999-12-31`, as the control without the last-day
transaction shows. The wrapper strips traceback text; only the loader diagnostic and the resulting entries
are used here.

## Commands

Run from the repository root. The `check-closing-root*` files are the entry points for the include probe.

```bash
ref=spec/beancount/run-ref.sh
p=spec/beancount/probes
"$ref" bean-check --version
"$ref" bean-query --version
for f in "$p"/check-closing*.beancount "$p"/refused/check-closing-config.beancount "$p"/several-files/check-closing-root*.beancount; do
  printf '\n== %s ==\n' "$f"
  status=0
  "$ref" bean-check "$f" || status=$?
  printf 'bean-check exit %s\n' "$status"
  "$ref" bean-query "$f" PRINT
  printf 'bean-query exit %s\n' "$?"
done
for f in "$p"/check-closing-{markers,day,late-open,link-metadata}.beancount; do
  "$ref" bean-query -f csv "$f" "SELECT date, filename, lineno FROM entries WHERE type = 'balance'"
done
```

Controls with the same `ref` and `p` (the posting comparison uses Bash process substitution):

```bash
f=$p/check-closing-markers.beancount
q='SELECT date, flag, narration, account, number, currency, lineno FROM postings'
diff -u \
  <(awk 'NR == 1 {$0 = ""} {print}' "$f" | "$ref" bean-query -f csv /dev/stdin "$q") \
  <("$ref" bean-query -f csv "$f" "$q")

f=$p/check-closing-order.beancount
awk 'NR == 3 || NR == 4 {$0 = ""} {print}' "$f" | "$ref" bean-check /dev/stdin

f=$p/check-closing-pad.beancount
q='SELECT date, flag, account, number, currency, filename, lineno FROM postings'
"$ref" bean-query -f csv "$f" "$q"
"$ref" bean-query -f csv "$f" "SELECT date, flag, narration, filename, lineno FROM entries WHERE type = 'transaction'"
awk 'NR == 1 {$0 = ""} {print}' "$f" | "$ref" bean-query -f csv /dev/stdin "$q"
awk 'NR == 1 {$0 = ""} {print}' "$f" | "$ref" bean-check /dev/stdin

f=$p/check-closing-auto-accounts.beancount
awk 'NR == 1 {first=$0; next} NR == 2 {print; print first; next} {print}' "$f" |
  "$ref" bean-query /dev/stdin PRINT
awk 'NR != 2' "$f" | "$ref" bean-check /dev/stdin

f=$p/check-closing-link-metadata.beancount
{ awk '{print}' "$f"; printf '\n2026-12-31 balance\n'; } | "$ref" bean-check /dev/stdin

f=$p/check-closing-max-date.beancount
awk 'NR < 13' "$f" | "$ref" bean-query /dev/stdin PRINT
awk 'NR == 2 {print "plugin \"beancount.plugins.check_closing\""; next} {print}' "$f" |
  "$ref" bean-query /dev/stdin PRINT
awk 'NR == 2 {print "plugin \"beancount.plugins.check_commodity\""; print "plugin \"beancount.plugins.check_closing\""; next} {print}' "$f" |
  "$ref" bean-check /dev/stdin

{ awk 'NR == 2 {$0 = ""} {print}' "$p/check-closing-auto-accounts.beancount"
  printf '\n2026-09-04 open Assets:Unlisted\n'
} | "$ref" bean-check /dev/stdin

{ awk '{print}' "$p/check-closing-pad.beancount"
  printf '\n2026-06-02 * "Unrelated cash"\n  Assets:Crate  7 EUR\n  Equity:Stockroom  -7 EUR\n'
} | "$ref" bean-query -f csv /dev/stdin 'SELECT date, flag, account, number, currency, filename, lineno FROM postings ORDER BY date, filename, lineno'
```

## Observed results

Probe names below omit `check-closing-` and `.beancount`; `@N` means line N of that probe. `bean-check` exits
1 except for `day` and `root-off` (0). Every `bean-query` exits 0, including on journals whose diagnostics
it also prints. Accounts are shortened in the results below.

| Probe | Observable result |
| --- | --- |
| `markers` | Four `2026-02-04` zero USD balances at `<check_closing>:0`; failures in order: Brass (`0.01` held), Lead (`1`), Gold (`1`), Aluminum (`1`). Brass's `batch` stays. Only the marker values that triggered are removed; the two transaction-level values remain. The posting CSV is identical with the plugin line blanked (13 rows). |
| `expressions` | Five zero EUR assertions on March 3, with failures for NonzeroExpression, NegativeAmount, Currency, Tag and Account in that order. The negative amount marker is in USD; the posting is in EUR. The two expressions that evaluate to zero and the `NULL` marker do not produce assertions. |
| `rollover` | Generated balances land on February 29, March 1 and January 1. Only the later `noduplicates` reports the three equal written balances (@12, @18, @24); all six assertions fail in date order, with the generated assertion first each day (holdings `1`, `3`, then `7 USD`). |
| `day` | Two passing `2026-03-03 balance Assets:Kiosk 0 USD` entries, at `<check_closing>:0` then @26. The child's `4.25 USD` falls to `1.25 USD` later on March 2, offsetting the parent's `-1.25 USD`. March 3's `9 USD` and the parent's `7 CAD` do not enter the assertion. The only `close` is the written one. |
| `booking` | First diagnostic: `You may not have more than one auto-posting per currency` @32. Then six failures at `<check_closing>:0`: on May 3, Supplies `5 BOX`, Tickets `2 TIX`; on May 4, Supplies `1 BOX` twice, Slips `-6 EUR`, Slips `-7 CHF`. `PRINT` shows the `-4 BOX` reduction as two `-2 BOX` legs and the elided Slips posting as two currency legs. No assertion for Rejected. |
| `pad` | `Unused Pad entry` @8, then balance failure for Empty @18 (expected `2 USD`, held `0 USD`). `PRINT` shows the `P` transaction on June 2 (@7 in the entry query), with Crate `-5 USD` and Stockroom `5 USD`. The posting CSV gives both `<check_closing>:0`. Both generated June 4 assertions pass. With the plugin line blanked, the two written June 5 balances instead generate padding from @17 and @18; no errors. |
| `auto-accounts` | The Unlisted open is on September 2. On September 3: failed balance for Unlisted (`2 USD` held), invalid USD currency for the Limited balance, failed balance for Limited (`1 USD` held); all three at `<check_closing>:0`. Then invalid USD currency on the transaction @7. Reversing the plugins gives the same entries and diagnostics. Without `auto_accounts`, there are three extra unknown-account findings for Unlisted: at the generated assertion before its balance failure, at the marked transaction, and at the generated assertion again. |
| `late-open` | First, `<check_closing>:0` reports a failed zero EUR assertion for Box (`1 EUR` held). Then @5 reports Late as inactive: it opens after its written assertion. The balance query shows the written January 2 assertion and the generated January 4 assertion. |
| `link-metadata` | The first and only diagnostic is a syntax error at @6 (`unexpected LINK`). The balance query returns no rows. Appending a truncated balance gives another syntax error at @10, after the one at @6. |
| `config` (under `refused/`) | Two `<load>:0: Error applying plugin "beancount.plugins.check_closing":` diagnostics. `PRINT` shows the marker and no `balance`. |
| `max-date` | One loader diagnostic; no `balance` and only AfterMarker still carries `closing`. Dropping the last transaction shows a failed `9999-12-31` zero balance for Earlier (`3 USD` held). Adding a second plugin line instead gives two loader diagnostics, no balance, and no remaining markers. A `check_commodity` run between them gives its missing USD finding between the two loader diagnostics. |
| `root`, `root-off` | With the root plugin line, `PRINT` removes the included marker and shows one August 3 zero balance for Parcel. The failure at `<check_closing>:0` reports `5 USD` held, `2` from the included file and `3` from the root. Without the root line the included plugin line does nothing: no balance or failure, marker still visible. Both runs show the same two transactions and four postings. |

`order` prints the following sequence. Amounts in the balance failures are USD, shown as `expected → held`:

| Source | Diagnostic |
| --- | --- |
| `<check_closing>:0` | `Duplicate entry` for the April 3 South assertion, twice (`noduplicates` after `check_closing` only). |
| @10 | April 2 Drawer balance failure, `9 → 0`. |
| `<check_closing>:0` | April 3 balance failures: South `0 → 2`, South `0 → 2`, North `0 → 4`, South `0 → 2`. |
| @11 | April 3 South balance failure, `5 → 2`. |
| `<check_closing>:0` | April 4 North balance failure, `0 → 6`. |
| @12 | April 4 North balance failure, `8 → 6`. |
| @33 | Unknown account `Assets:Missing`. |
| @11, @12 | `Duplicate balance assertion with different amounts`, in that order. |
| @14 | `Transaction does not balance: (1 USD)`. |

Blanking lines 3 and 4 (the second `check_closing` and the later `noduplicates`) removes just the two
`Duplicate entry` diagnostics. The generated balance failures are unchanged, including all three for South.

The probes do not settle every metadata value type, custom plugin pipelines, or tie order for transactions
with identical dates and line numbers in different files.
