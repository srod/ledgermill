# `plugin "beancount.plugins.close_tree"`

Reference: Beancount 3.2.3 and beanquery 0.2.0, 2026-12-29.

## Rule

- A `close` adds a close on the same day for each descendant with an `open` and no close of its own in the
  entries the plugin sees. A descendant starts with the account's full name followed by `:`; missing intermediate
  accounts do not matter. A posting on an unopened descendant is not enough.
- When several ancestors close, the earliest close sets the generated date. The descendant's `open` may be earlier,
  on the same day, or later. An explicit descendant close wins even if it is later than the ancestor's, or on the
  same day on either side of the ancestor's line. Explicit duplicate closes are not deduplicated.
- The triggering close is kept only if the account has an `open` somewhere, even one dated later. A close of an
  account with no open can therefore close its descendants without generating an error about the parent. A close of an
  unopened account with no opened descendants simply disappears.
- Generated closes have source `<beancount.plugins.close_tree>:0`. They affect ordinary validation, not booking or
  the transaction and posting lists. Postings on the close day are allowed; later postings to a closed account are inactive.
  A generated close before its account opens reports `Unopened account … is being closed`. That close does not stop
  the later open from taking effect.

## Plugin and finding order

`close_tree` uses the full entry list as it stands at its plugin line. Only the root file enables it, but it can
match a close in one file with an open in another. A second run without intervening changes adds no closes. A
configuration string, even `""`, fails to apply the plugin at `<load>:0` and leaves the entries unchanged.

- **`auto_accounts` first:** a parent opened by `auto_accounts` on its close day keeps its close. Descendants opened
  by `auto_accounts` take part, even if they first appear after the close. **`close_tree` first:** the unopened
  parent's close disappears. `auto_accounts` cannot use the removed close to open the parent; an additional
  `close_tree` run cannot use it to close newly opened descendants.
- **`leafonly` first:** the close of the unopened parent counts as direct use. **`close_tree` first:** the parent's
  close disappears and the generated close counts as direct use of the opened, non-leaf child instead.
- **`noduplicates`:** a run before `close_tree` reports a pair of identical closes on an unopened parent. A run
  after it no longer reports that pair. Both runs report identical closes on an opened parent. The generated closes
  do not add duplicate entries in this probe.

The invalid generated closes are reported in the ordinary open/close validation pass, after plugin and balance
findings and before inactive references. Generated closes sort before explicit closes of the same date (line 0
before the written lines). Across reference runs, generated closes on a tied date can appear in either order, as
can their unopened-account findings. Inactive-account findings for multiple accounts in one transaction can also
swap. When comparing all findings, compare these ties as groups; keep the order of the groups.

## Commands

Run from the repository root. Only the two `close-tree-root*` files are entry points for the include probe.

```sh
ref=spec/beancount/run-ref.sh
p=spec/beancount/probes
"$ref" bean-check --version
"$ref" bean-query --version
for f in "$p"/close-tree*.beancount "$p"/several-files/close-tree-root*.beancount \
         "$p"/refused/close-tree-config.beancount; do
  status=0
  "$ref" bean-check "$f" || status=$?
  printf 'bean-check exit %s\n' "$status"
  "$ref" bean-query "$f" PRINT
  printf 'bean-query exit %s\n' "$?"
done
"$ref" bean-query -f csv "$p/close-tree.beancount" \
  "SELECT date, filename, lineno FROM entries WHERE type = 'close'"
```

## Observed results

For `close-tree.beancount`, `bean-check` exits 0. `PRINT` shows closes on 2026-02-06 for `Assets:Workshop:Zulu`,
`Assets:Workshop:Bay:Drawer` and `Assets:Workshop:OnDay`, then the explicit `Assets:Workshop` close.
The query shows three rows at `<beancount.plugins.close_tree>:0` and the parent at `close-tree.beancount:10`.
There is no close for `Assets:Workshop:Bay` or `Assets:Workshops:Spare`.

The `close-tree-` prefix and `.beancount` suffix are omitted from single-file probe names below. `@N` means
line N in that probe unless a different file is shown. `generated@0` means `<beancount.plugins.close_tree>:0`.
Diagnostics are in print order except within braces, where both orders were observed. `bean-check` exits 1
for every row except `close-tree-root-off.beancount` (0). `bean-query PRINT` exits 0 for all probes.

| Probe | Closes seen in `PRINT` | `bean-check` diagnostics |
| --- | --- | --- |
| `explicit` | Exactly the written closes: `Earlier` on 03-04, `SameBefore`, `Studio`, `SameAfter` on 03-06, `Later` on 03-08. | Inactive `Assets:Studio:Earlier` @16, then `Assets:Studio:SameAfter` @21. `Later` is still active on 03-07. |
| `nested` | Generated once each: `Store:Crate` on 04-07, `Room:Case`, `Room:Case:Tray`, `Room:Drawer`, `Room:Late` on 04-08, `Annex:Cabinet`, `LaterWing:Desk`, `West` on 04-11 (all under `Assets:Museum`). The explicit closes remain except `Store`; no close for `Assets:Museum-Depot`. | Unopened `Assets:Museum:Room:Late` at generated@0, duplicate close of `Assets:Museum` @18, duplicate close of `Assets:Museum:Room` @17. |
| `unopened` | Only generated `Assets:Market:Stall` on 05-03. | Inactive `Assets:Market:Stall` @7, then unknown `Assets:Market:Shelf` @11. No error about `Assets:Market`. |
| `parent-open` | On 08-03: generated `Bed`, `Upper`, `Lower` under `Assets:Garden`, then `Assets:Garden`. No close for `Assets:Unlisted`. | Unopened {`Assets:Garden:Upper`, `Assets:Garden:Lower`} at generated@0, then unopened `Assets:Garden` @5. |
| `auto-accounts` | On 05-03: generated `Stall`, `Shelf`, `Future` under `Assets:Market`, then `Assets:Market`. `auto_accounts` opens `Shelf` on 05-02, `Market` on 05-03 and `Future` on 05-04. | Unopened `Assets:Market:Future` at generated@0, then inactive {`Assets:Market:Stall`, `Assets:Market:Shelf`} @13. No error for the 05-04 posting to `Future`. |
| `auto-accounts-reversed`, `auto-accounts-repeat` | Only generated `Assets:Market:Stall` on 05-03. Same added opens except no open of `Assets:Market`. | Inactive `Assets:Market:Stall` @13 and @14 respectively. |
| `leafonly`, `leafonly-reversed` | Both generate closes of `Assets:Library:Wing` and `Assets:Library:Wing:Cart` on 07-03 and drop the `Assets:Library` close. | Non-leaf `Assets:Library:Wing` @4 with `close_tree` first; non-leaf `Assets:Library` at `<leafonly>:0` with `leafonly` first. |
| `noduplicates` | Generated `Assets:Orchard:Press` on 08-02; generated `Assets:Cellar:Rack` and `Assets:Cellar:Reserve` and two explicit `Assets:Cellar` closes on 08-03. | `Duplicate entry` for `Assets:Orchard` @11, for `Assets:Cellar` @13, and again for `Assets:Cellar` @13; failed balance @14; unopened `Assets:Cellar:Reserve` at generated@0; duplicate close of `Assets:Cellar` @13. |
| `refused/close-tree-config.beancount` | Only the explicit `Assets:Display` close on 06-03. | Two `<load>:0: Error applying plugin "beancount.plugins.close_tree":` headers. The wrapper strips the tracebacks. |
| `several-files/close-tree-root.beancount` | Generated `Assets:Gallery:Prints` on 09-02 and `Assets:Archive:Ledger` on 09-03, plus the two explicit closes. | Inactive `Assets:Gallery:Prints` at `close-tree-included.beancount:8`, then inactive `Assets:Archive:Ledger` at `close-tree-root.beancount:9`. |
| `several-files/close-tree-root-off.beancount` | Explicit `Assets:Gallery` on 09-02 and `Assets:Archive` on 09-03; the included plugin line does nothing. | None. Same two transactions and four postings as with the root plugin enabled. |

Two controls, using the same `ref` and `p` as above:

```sh
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
f=$p/close-tree.beancount
awk 'NR == 1 {$0 = ""} {print}' "$f" > "$tmp/close-tree.beancount"
q='SELECT date, flag, narration, account, number, currency, lineno FROM postings'
"$ref" bean-query -f csv "$f" "$q" > "$tmp/with.csv"
"$ref" bean-query -f csv "$tmp/close-tree.beancount" "$q" > "$tmp/without.csv"
diff -u "$tmp/without.csv" "$tmp/with.csv"
for line in 1 3; do
  f=$p/close-tree-noduplicates.beancount
  awk -v line="$line" 'NR == line {$0 = ""} {print}' "$f" > "$tmp/close-tree-noduplicates.beancount"
  "$ref" bean-check "$tmp/close-tree-noduplicates.beancount"
done
```

The first control has identical posting output (six rows). In the second, blanking line 1 leaves only the
`Duplicate entry` at line 13; blanking line 3 leaves those at 11 and 13. The balance and validation errors remain
in both runs.
