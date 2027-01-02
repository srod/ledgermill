# Renamed account roots

Reference: Beancount 3.2.3 / beanquery 0.2.0 (`bean-query --version`: `beanquery 0.2.0, beancount 3.2.3`), 2026-12-01.

Status: **built**. ledgermill reads the five options and checks account names against the names in force
(`root-names-*` probes, all run by the harness, including shared names and swaps).
`Ledger::roots()` gives the names the reference ends the root file with. This note replaces the `option-unknown` row
of refused.md, which refused these options.

## Rule

`option "name_assets" "X"` (and `name_liabilities`, `name_equity`, `name_income`, `name_expenses`) gives
the first part of the accounts of that kind another name. Nothing else changes: the transactions, their postings and the
figures are those of the same ledger with the default names.

**Which names are roots.** Below the option, an account must start with one of the five names in force. A
root that is renamed stops being one under its old name: `Assets:Banque` is an error once `name_assets` says `Actifs`
(`Invalid account name: Assets:Banque`, on the line of every use: `open`, a posting, a `balance`, a `pad`; as in
check-errors.md the transaction stays in bean-query's list; ledgermill reports the first bad account of an entry, as
check-errors.md says the parser stops there, and no transaction). The roots that are not renamed keep
their names (`root-names-english`, `root-names-old-name`). The error is the one of step 1 of check-order.md, found
while the file is read; there is no check of the names afterwards.

**A name is a capital letter, then letters, digits and hyphens.** The first character is a Unicode capital letter
(category `Lu`: `A`, `É`, `Ω`), each other one a letter (`L*`), a decimal digit (`Nd`) or `-`. A single capital is a
name (`A`), a trailing hyphen or digit is fine (`Capitaux-Propres-`, `Passifs2`), so is `REVENUS`. Not names: a
lowercase start (`actifs`), a digit start (`2Passifs`), `_`, a space, `:`, `.`, an apostrophe and every other symbol, the
empty string, and a start that is a letter with no case (`資産`). Checked on the code points of Unicode 15.0 (the one of the
reference's Python) one by one: the first character is a name's if and only if it is `Lu` there, a later one if and only if
it is a letter, an `Nd` digit or `-` (the other numbers, `²` or `Ⅻ`, and the combining marks are not). A value that is not a name
is `Error for option 'name_assets': Invalid root account name: 'actifs'`, on the option's line, one error per such line; the
root keeps the name it had (`root-names-invalid-values`).

In an account, the same bad root is an account-name error, not an option error. Beancount 3.2.3:

```sh
spec/beancount/run-ref.sh bean-python - <<'PY'
from beancount import loader
for account in ['Act²:Banque', 'ActⅫ:Banque']:
    _, errors, _ = loader.load_string('2026-01-01 open '+account+'\n')
    print(errors[0].message)
PY
```

```text
Invalid account name: Act²:Banque
Invalid account name: ActⅫ:Banque
```

In an account, the other parts are what check-errors.md says, whatever the root is called; the same capitals and letters
that make a root name make an account's first part (`Épargne:Banque`, `Dépenses:Courses`).

**The option is read in place, line by line.** An account is checked against the names in force on its own line, not
the names the file ends with:

- the new name written *above* its option is not a root yet: `2026-01-01 open Actifs:Banque` on line 2 and the option on line 4
  is `Invalid account name: Actifs:Banque` on line 2 (`root-names-before-option`);
- the old name written above the option stays valid, and so does the account: the ledger then holds `Assets:Banque` and
  `Actifs:Epargne` side by side (`root-names-after-use`);
- an option given twice, with two values, changes the name at the second: each use is valid under the name in force
  above it, and only that (`root-names-repeated`: both names are accepted, each on its side; `root-names-repeated-stale`:
  the first name written below the second option is an error). The last value is the one the ledger ends with.
  The same value twice is as good as once (`root-names-repeated-same`).

**Two roots with one name** is not an error. `name_assets "Biens"` and `name_liabilities "Biens"`, a root given the
default name of a root that is not renamed (`name_assets "Equity"`), and the names of two roots exchanged
(`name_assets "Liabilities"` then `name_liabilities "Assets"`) all load without a word. The first two end with two roots
of one name; the swap ends with two distinct names, but for the length of its first option `Liabilities` is the name of two roots
(`root-names-same-name`, `-takes-default`, `-swap`). The reference does not say which root an account of such a name
belongs to, and nothing in a transaction depends on it.

**Escapes are read before validation.** `"Act\ifs"` gives `Actifs` and `"A\x42"` gives `Ax42`, not `AB`.
A tab or a literal backslash is not a name character. Neither bad option changes the previous name (`root-names-invalid-escapes`).

Beancount 3.2.3 turns these escaped letters into control characters:

```sh
spec/beancount/run-ref.sh bean-python - <<'PY'
from beancount import loader
for c in 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1230É':
    _, errors, options = loader.load_string('option "name_assets" "A\\'+c+'bc"\n')
    if errors or options['name_assets'] != 'A'+c+'bc':
        print(c, end='')
PY
```

```text
bfnrt
```

**The `account_*` options** (`account_rounding`, `account_previous_earnings`, `account_unrealized_gains` and the
others) name an account under one of the roots, but their values are checked on their own, as account parts
(`Invalid leaf account name: 'arrondi'` for a lowercase one), whatever the roots are called, and they may name any
root or none (`"Equity:Anciens"` and `"Revenus:Latents"` are accepted with `name_equity "Capitaux-Propres"`, `Equity:Anciens`
is not an error). The renaming changes neither them nor what they are used for (`root-names-account-options`).

**`pad` and `balance`** work on the renamed roots like on any account: the padding transaction names the pad's account and
its source as written (`root-names-pad`: `Actifs:Banque` and `Capitaux-Propres:Ouverture`, the same lines and the same
amounts as with the default names). A source under an old name is `Invalid account name`.

**`check()`**: the errors of check-errors.md come in the order of check-order.md, with the account names as written
(`root-names-check-findings`: an unused pad, a failed balance, a duplicate `open`, an unopened account and a
currency the account does not take, in that order). Nothing in the order depends on the names.

**Several files** (several-files.md). An included file is read as a file of its own, with its own options: its
`name_assets` applies to its text and to nothing else, and the root's names do not reach it.

- a file with no option writes the default names, whatever the root says: a root that renames `Assets` to `Actifs` and an
  included file that uses `Assets:Bank` are fine, and the ledger holds both accounts (`root-actifs` + `uses-assets`);
- the included file that writes the root's new name is `Invalid account name` on its line (`root-actifs` + `uses-actifs`);
  the same for a root that renames nothing and a file that writes `Actifs:` (`root-plain` + `uses-actifs`);
- an included file that renames to another name than the root's is read under its own (`root-actifs` + `renames-biens`: the
  ledger holds `Actifs:Bank` and `Biens:Bank`, and no error);
- **the names of the ledger are the root's**: the loader's `name_assets` is the root's whatever an included file says
  (`Actifs` for `root-actifs` + `renames-biens`, `Biens` when `renames-biens` is the root, `Assets` for `root-plain` +
  `renames-biens`; and `include-rename` of several-files.md). There is no error for an account written under
  another file's root.

## Probe

`probes/root-names-french.beancount` (all five roots renamed, with a pad, a balance, a note and a close),
`root-names-english.beancount` (two renamed, the others not), `root-names-old-name`, `root-names-repeated`,
`root-names-repeated-stale`, `root-names-repeated-same`, `root-names-after-use`, `root-names-before-option`,
`root-names-invalid-values`, `root-names-characters`, `root-names-account-options`, `root-names-pad`,
`root-names-check-findings`; `probes/root-names-same-name`, `-swap`, `-takes-default`, `-non-ascii-initial`,
`-backslash`, `-invalid-escapes`; `probes/several-files/root-actifs`, `root-plain`,
`uses-actifs`, `uses-assets`, `renames-biens`.

Command:

```sh
spec/beancount/show-root-names.sh
spec/beancount/show-several-files.sh    # the part "renamed roots"
```

`show-root-names.sh` prints, for each probe, the lines `bean-check` prints for an error (the copy of the directive under it is
cut), the five names the loader ends with and the number of entries and errors, and the account of each posting
`bean-query` lists, by date. `show-several-files.sh` builds the root of each set as several-files.md says.

## Output

```text
== root-names-account-options.beancount
names: Assets Liabilities Capitaux-Propres Revenus Expenses | entries: 3 | errors: 0
== root-names-after-use.beancount
names: Actifs Liabilities Equity Income Expenses | entries: 5 | errors: 0
  2026-01-02,Assets:Banque,10
  2026-01-02,Equity:Opening,-10
  2026-01-04,Actifs:Epargne,10
  2026-01-04,Equity:Opening,-10
== root-names-backslash.beancount
names: Actifs Liabilities Ax42 Income Expenses | entries: 3 | errors: 0
  2026-01-02,Actifs:Banque,12
  2026-01-02,Ax42:Opening,-12
== root-names-before-option.beancount
root-names-before-option.beancount:2: Invalid account name: Actifs:Banque
names: Actifs Liabilities Equity Income Expenses | entries: 1 | errors: 1
== root-names-characters.beancount
names: A Passifs2 Capitaux-Propres- REVENUS Dépenses | entries: 6 | errors: 0
  2026-01-02,A:Banque,10
  2026-01-02,Passifs2:Carte,5
  2026-01-02,Capitaux-Propres-:Ouverture,-5
  2026-01-02,REVENUS:Salaire,-5
  2026-01-02,Dépenses:Courses,-5
== root-names-check-findings.beancount
root-names-check-findings.beancount:10: Unused Pad entry
root-names-check-findings.beancount:19: Balance failed for 'Actifs:Banque': expected 7 EUR != accumulated 100 EUR (93 too much)
root-names-check-findings.beancount:6: Duplicate open directive for Actifs:Banque
root-names-check-findings.beancount:15: Invalid reference to unknown account 'Actifs:Caisse'
root-names-check-findings.beancount:15: Invalid currency EUR for account 'Depenses:Courses'
names: Actifs Liabilities Equity Income Depenses | entries: 11 | errors: 5
  2026-01-03,Actifs:Banque,100
  2026-01-03,Equity:Opening,-100
  2026-01-06,Depenses:Courses,5
  2026-01-06,Actifs:Caisse,-5
== root-names-english.beancount
names: Holdings Liabilities Equity Revenue Expenses | entries: 8 | errors: 0
  2026-01-02,Holdings:Bank,500
  2026-01-02,Revenue:Salary,-500
  2026-01-03,Expenses:Food,40
  2026-01-03,Liabilities:Card,-40
  2026-01-04,Holdings:Bank,10
  2026-01-04,Equity:Opening,-10
== root-names-french.beancount
names: Actifs Passifs Capitaux-Propres Revenus Depenses | entries: 12 | errors: 0
  2026-01-02,Actifs:Banque,1000
  2026-01-02,Capitaux-Propres:Ouverture,-1000
  2026-01-04,Actifs:Banque,500
  2026-01-04,Revenus:Salaire,-500
  2026-01-05,Depenses:Courses,40
  2026-01-05,Passifs:Carte,-40
== root-names-invalid-escapes.beancount
root-names-invalid-escapes.beancount:2: Error for option 'name_assets': Invalid root account name: 'Ac\tifs'
root-names-invalid-escapes.beancount:3: Error for option 'name_assets': Invalid root account name: 'Act\\ifs'
names: Actifs Liabilities Equity Income Expenses | entries: 1 | errors: 2
== root-names-invalid-values.beancount
root-names-invalid-values.beancount:2: Error for option 'name_assets': Invalid root account name: 'actifs'
root-names-invalid-values.beancount:3: Error for option 'name_liabilities': Invalid root account name: '2Passifs'
root-names-invalid-values.beancount:4: Error for option 'name_equity': Invalid root account name: 'Capitaux_Propres'
root-names-invalid-values.beancount:5: Error for option 'name_income': Invalid root account name: ''
root-names-invalid-values.beancount:6: Error for option 'name_expenses': Invalid root account name: 'Les Depenses'
names: Assets Liabilities Equity Income Expenses | entries: 0 | errors: 5
== root-names-non-ascii-initial.beancount
names: Épargne Liabilities Equity Income Ωmega | entries: 3 | errors: 0
  2026-01-02,Épargne:Banque,10
  2026-01-02,Ωmega:Courses,-10
== root-names-old-name.beancount
root-names-old-name.beancount:7: Invalid account name: Assets:Banque
root-names-old-name.beancount:9: Invalid account name: Income:Salaire
root-names-old-name.beancount:14: Invalid account name: Assets:Banque
root-names-old-name.beancount:16: Invalid account name: Income:Salaire
names: Actifs Liabilities Equity Revenus Expenses | entries: 6 | errors: 4
  2026-01-02,Actifs:Banque,10
  2026-01-02,Assets:Banque,5
  2026-01-02,Revenus:Salaire,-10
  2026-01-02,Income:Salaire,-5
  2026-01-02,Expenses:Courses,0
== root-names-pad.beancount
names: Actifs Liabilities Capitaux-Propres Income Expenses | entries: 11 | errors: 0
  2026-01-02,Actifs:Banque,95
  2026-01-02,Capitaux-Propres:Ouverture,-95
  2026-01-02,Actifs:Epargne,20
  2026-01-02,Capitaux-Propres:Autre,-20
  2026-01-03,Actifs:Banque,5
  2026-01-03,Capitaux-Propres:Autre,-5
== root-names-repeated-same.beancount
names: Actifs Liabilities Equity Income Expenses | entries: 1 | errors: 0
== root-names-repeated-stale.beancount
root-names-repeated-stale.beancount:4: Invalid account name: Actifs:Banque
names: Biens Liabilities Equity Income Expenses | entries: 2 | errors: 1
== root-names-repeated.beancount
names: Biens Liabilities Equity Income Expenses | entries: 4 | errors: 0
  2026-01-02,Biens:Banque,10
  2026-01-02,Equity:Opening,-10
== root-names-same-name.beancount
names: Biens Biens Equity Income Expenses | entries: 3 | errors: 0
  2026-01-02,Biens:Banque,10
  2026-01-02,Biens:Carte,-10
== root-names-swap.beancount
names: Liabilities Assets Equity Income Expenses | entries: 3 | errors: 0
  2026-01-02,Liabilities:Banque,10
  2026-01-02,Assets:Carte,-10
== root-names-takes-default.beancount
names: Equity Liabilities Equity Income Expenses | entries: 2 | errors: 0
== option-unknown.beancount
names: Assets Liabilities Equity Income Expenses | entries: 3 | errors: 0
  2026-01-02,Assets:A,1
  2026-01-02,Assets:B,-1
```

The sets of several files (`show-several-files.sh`):

```text
== root-actifs.beancount uses-assets.beancount (names)
bean-check: (no output)
names: Actifs Liabilities Equity Income Expenses | entries: 5 | errors: 0
2026-01-02,root-actifs.beancount,7,Actifs:Bank
2026-01-02,root-actifs.beancount,8,Equity:Opening
2026-01-03,uses-assets.beancount,4,Assets:Bank
2026-01-03,uses-assets.beancount,5,Equity:Opening
== root-actifs.beancount renames-biens.beancount (names)
bean-check: (no output)
names: Actifs Liabilities Equity Income Expenses | entries: 5 | errors: 0
2026-01-02,root-actifs.beancount,7,Actifs:Bank
2026-01-02,root-actifs.beancount,8,Equity:Opening
2026-01-03,renames-biens.beancount,6,Biens:Bank
2026-01-03,renames-biens.beancount,7,Equity:Opening
== renames-biens.beancount root-actifs.beancount (names)
bean-check: (no output)
names: Biens Liabilities Equity Income Expenses | entries: 5 | errors: 0
2026-01-02,root-actifs.beancount,7,Actifs:Bank
2026-01-02,root-actifs.beancount,8,Equity:Opening
2026-01-03,renames-biens.beancount,6,Biens:Bank
2026-01-03,renames-biens.beancount,7,Equity:Opening
== root-plain.beancount renames-biens.beancount (names)
bean-check: (no output)
names: Assets Liabilities Equity Income Expenses | entries: 5 | errors: 0
2026-01-02,root-plain.beancount,5,Assets:Bank
2026-01-02,root-plain.beancount,6,Equity:Opening
2026-01-03,renames-biens.beancount,6,Biens:Bank
2026-01-03,renames-biens.beancount,7,Equity:Opening
== root-actifs.beancount uses-actifs.beancount (names)
bean-check: uses-actifs.beancount:2: Invalid account name: Actifs:Bank
names: Actifs Liabilities Equity Income Expenses | entries: 4 | errors: 1
2026-01-02,root-actifs.beancount,7,Actifs:Bank
2026-01-02,root-actifs.beancount,8,Equity:Opening
2026-01-03,uses-actifs.beancount,2,Actifs:Bank
2026-01-03,uses-actifs.beancount,3,Equity:Opening
== root-plain.beancount uses-actifs.beancount (names)
bean-check: uses-actifs.beancount:2: Invalid account name: Actifs:Bank
uses-actifs.beancount:1: Invalid reference to unknown account 'Actifs:Bank'
names: Assets Liabilities Equity Income Expenses | entries: 4 | errors: 2
2026-01-02,root-plain.beancount,5,Assets:Bank
2026-01-02,root-plain.beancount,6,Equity:Opening
2026-01-03,uses-actifs.beancount,2,Actifs:Bank
2026-01-03,uses-actifs.beancount,3,Equity:Opening
```

## What ledgermill does

- The five options are read, in place: each account is checked against the names in force on its line. The names of a
  file are tracked as the text goes, from the file's own text only.
- A value that is not a name (the rule above) is a `parse-error` on the option's line, as `bean-check` has an error there.
- `Ledger::roots()` is the five names the root file ends with; `None` for hledger. A root file that ledgermill refuses or that
  has a parse error still has them: they are read from the text, and an option with a bad value is skipped, as in the reference.
- The `invalid-account-name` finding names the roots in force on its line.
- Several roots can have the same name. The ledger keeps each option and the account spelling, without inferring a unique root from a posting.

## Not settled

- The reference's Unicode tables are those of its Python (15.0); a letter added later may be a name here and not there, or the
  other way round. No probe depends on a recent letter.
