# `plugin "beancount.plugins.leafonly"`

Reference: Beancount 3.2.3 and beanquery 0.2.0, 2026-12-29.

Status: implemented in ledgermill. See [the public API tests](../../crates/ledgermill/tests/beancount_leafonly.rs).

## Rule

`leafonly` reports each account that is both used directly and has a descendant in the ledger at the time the plugin runs.
An `open` for the descendant is enough. An `open` for the parent alone is not direct use.

- A descendant starts with the parent's full name followed by `:`. `Assets:Deep:Middle:Leaf` makes `Assets:Deep`
  non-leaf even though `Assets:Deep:Middle` is never mentioned. `Assets:Prefixes:Child` does not make `Assets:Prefix`
  non-leaf.
- The plugin looks at the whole ledger, not the accounts active on the date of each use. A child opened after a parent
  posting still counts. Closing the child does not make the parent a leaf again. Neither account needs an `open` to
  take part in the check. A posting, `note`, or `balance` naming an unopened child also makes its parent non-leaf.
  The usual unknown-account errors are separate.

These references count as direct use when they name the parent itself:

| Direct use | Not direct use |
| --- | --- |
| Booked transaction posting | `open` |
| `close`, `note`, `document` | `balance` |
| `pad`, both target and source, even if it makes no padding transaction | An account value in metadata |
| Account argument in a `custom` directive | A quoted string that looks like an account in `custom` |

A parent used only in a transaction rejected by booking did not produce a leafonly error in the two-elided-postings
probe. A parent used in a transaction retained despite a later imbalance did produce one.

## Diagnostics and plugin order

Each run emits one error per offending account, regardless of how many postings, entries, or descendants it has. The
error says `Non-leaf account '<account>' has postings on it` even if the use is not a posting. Errors follow account
component order: compare the names split on `:`, with a parent before its subtree. The probe prints `Assets:Z`,
`Assets:Z:Below`, then `Assets:Z-Other`, not the order of the postings, open lines, or raw account strings.

The error points to the parent's first `open` in entry order, not to the use or the descendant. `bean-check` prints
that `open` below the message. With duplicate opens, the earliest date wins, then the lowest line number,
then include discovery order. If there is no `open`, the source is `<leafonly>:0` and no entry is printed.

The plugin runs once per `plugin` line in the root file. It sees entries from included files, but ignores their plugin
lines. The reported `open` can be in an included file. A configuration string, including `""`, makes that run fail with
`<load>:0: Error applying plugin "beancount.plugins.leafonly":` instead of checking accounts.

The errors follow booking and document checks and appear in plugin declaration order, before padding, balance checks,
and account and transaction validation. In `leafonly-order.beancount` the two leafonly runs report the same error with
`noduplicates` errors between them. `auto_accounts` changes the location, not the fact that the account is non-leaf:
`Assets:Generated` reports at `<leafonly>:0` before `auto_accounts` and at `<auto_accounts>:2` after it, with the
synthetic `open` printed. An explicit `open` keeps its own location in both runs.

The line in `<auto_accounts>` is the zero-based rank of the full account name in string order, not component
order. The ranking includes explicit opens, even unused ones, but not a name used only in `custom`.
In `leafonly-generated-lines`, `Assets:AAA` and `Assets:BBB` count and `Assets:CCC` does not. The sibling
`Assets:Z-Other` ranks before `Assets:Z:Below` but its error comes after it.

## Probes

The journals are in `probes/leafonly*`, `probes/several-files/leafonly*`, and `probes/refused/leafonly-config.beancount`.

## Command

From the repository root:

```sh
spec/beancount/show-leafonly.sh
```

The script uses `run-ref.sh` for both CLIs and prints the exit statuses and diagnostic headers with paths shortened.
For the full output including the entry attached to each error, run:

```sh
spec/beancount/run-ref.sh bean-check spec/beancount/probes/leafonly.beancount
```

## Output

The script prints these diagnostics for `leafonly.beancount`:

```text
leafonly.beancount:4: Non-leaf account 'Assets:Alpha' has postings on it
leafonly.beancount:8: Non-leaf account 'Assets:Deep' has postings on it
leafonly.beancount:48: Non-leaf account 'Assets:Z' has postings on it
leafonly.beancount:46: Non-leaf account 'Assets:Z:Below' has postings on it
leafonly.beancount:44: Non-leaf account 'Assets:Z-Other' has postings on it
leafonly.beancount:3: Non-leaf account 'Assets:Zulu' has postings on it
bean-check exit 1
```

The other probes, under `probes/`, give these results. Account lists are in diagnostic order; `@N` is the line of the
parent's `open` in the named journal, unless a different file is shown.

| Probe | Observed result |
| --- | --- |
| `leafonly-directives.beancount` | `Assets:Close@13`, `Assets:Custom@15`, `Assets:Document@11`, `Assets:Note@5`, `Assets:PadTarget@7`, `Assets:UnusedPad@20`, `Equity:PadSource@9`. Then `Unused Pad entry` at line 32. No leafonly error for `Assets:Balance` or `Assets:CustomMetadata`. |
| `leafonly-generated-lines.beancount` | All at `<auto_accounts>`: `Assets:A@0`, `Assets:Z@4`, `Assets:Z:Below@7`, `Assets:Z-Other@5`. |
| `leafonly-implicit.beancount` | `Assets:AbsentParent` at `<leafonly>:0`, then `Assets:ChildBalance@8`, `Assets:ChildNote@7`, `Assets:UndeclaredChild@6`. The unknown-account errors follow. `Assets:OnlyChild` is implicit and unused, so is not reported. |
| `leafonly-order.beancount` | Booking at line 30, missing document at 17, leafonly at 22, duplicates at 32 and 15, leafonly at 22, failed balance at 18, duplicate opens at 32, 5 and 20, and imbalance at 10. Only `Assets:Before` is reported by leafonly, not `Assets:Booking`. |
| `leafonly-auto-accounts.beancount` | `Assets:Declared@5`, `Assets:Generated` at `<leafonly>:0`, then `Assets:Declared@5`, `Assets:Generated` at `<auto_accounts>:2`. |
| `several-files/leafonly-root.beancount` | `Assets:Other` at `leafonly-included.beancount:3`, then `Assets:Root@4`. Both parents have descendants declared in the other file. Exit 1. |
| `several-files/leafonly-root-off.beancount` | Same ledger with the plugin line only in `leafonly-included.beancount`. No error. Exit 0. |
| `refused/leafonly-config.beancount` | Two `<load>:0` errors, one for each configuration string, and no leafonly account errors. Exit 1. |

`leafonly` does not remove transactions. On the main probe, `bean-query` exits 0 and prints the same six errors to
stderr. Blanking the plugin line makes `bean-check` accept the journal. Both versions give identical query rows for
entries (24) and postings (18), including the repeated `Assets:Zulu` postings. The directives probe still produces
the two `P` postings `Assets:PadTarget 8 USD` and `Equity:PadSource -8 USD`.

In `several-files/leafonly-tie-root.beancount`, the earlier date wins for `Assets:Date`, the lower line for
`Assets:Line`, and the first include for `Assets:Tie`. The plugin reports these errors before the duplicate opens:

```text
leafonly-tie-a-second.beancount:4: Non-leaf account 'Assets:Date' has postings on it
leafonly-tie-a-second.beancount:2: Non-leaf account 'Assets:Line' has postings on it
leafonly-tie-z-first.beancount:1: Non-leaf account 'Assets:Tie' has postings on it
```

Not probed: interactions with plugins other than `auto_accounts` and `noduplicates`.
