# Blank lines and blank characters

Reference: hledger 1.52.4 (`hledger --version`: `hledger 1.52.4, mac-aarch64`), 2027-01-01.

## Which characters are blank

The same set everywhere a line is judged blank or indented, and between the words of a line: space,
tab, vertical tab, form feed, carriage return, the no-break space (U+00A0) and the Unicode space
separators (U+1680, U+2000 to U+200A, U+202F, U+205F, U+3000). U+0085, U+2028 and the zero-width
space (U+200B) are ordinary characters. ledgermill refuses a carriage return that is not right
before a newline ([source lines](source-lines.md)).

- A posting, a comment line and a rule's posting may be indented with any of them.
- A line made only of them is a blank line, between transactions as inside one.
- A line indented by them is not a directive: an `include` indented at the top level is a parse
  error on its line, and includes nothing.
- `alias` may be followed by any of them: `alias<VT>= b` and an unclosed `alias<VT>/a` are errors
  on that line, as with a space ([aliases](aliases-and-parents.md)).

## Blank lines and directive blocks

Some directives take free indented lines: `account`, `payee`, `tag`, `commodity` with a symbol
(not a sample amount) and `python`.

- A line of only blanks (at least one) **continues** their block.
- An empty line ends it, except under `python`, which goes on. A line holding only the carriage
  return of a CRLF ending is empty; a space before it makes it a line of blanks.
- `commodity` with a sample amount, and every other directive, takes no indented lines: any blank
  line ends them, and indented text after it is an error on its line.
- Blank lines of either kind end a transaction or a rule.

A **last line of only blanks with no newline** is a parse error ("unexpected end of input"), except
inside such a block, where it is accepted.

A `format` line counts wherever it stands in its `commodity` block: after a `;` comment, a `#` or
`*` line, any other indented line, or a line of blanks.

## The comment of an `account` directive

The comment is the one on the directive's line and the `;` lines **directly** under it. The first
line under the directive that is not a `;` comment (a line of blanks, `note x`, `# c`, `* c`,
`format x`) ends it: a later `; type:` line in the same block declares nothing, and a bad type there
is not an error. Only the first `type:` of the comment counts, so a later one, good or bad, is not
read either ([conversion accounts](conversion.md)).

## Words and arguments

- `tag`: the name and what follows it are separated by any blank, so `tag t<NBSP>x` is two words.
- `apply account`: two blanks in a row end the account name, and hledger rejects what follows.
  It rejects one blank too when nothing follows it, so `apply account x` with a space at its end
  is an error. `apply account x ; c` declares the account `x ; c`.
- `end apply tag` takes any blanks between its words. `end apply year` and `end apply fixed` want
  single spaces.
- A single blank inside an account name is a space, in a posting, `account` and `apply account`:
  `apply account x<NBSP>y` names the parent `x y`, and `account x<TAB>y` declares `x y`. The names of
  an `alias` are kept as written (`account-name-blank`).
- A period expression (`~`) reads one blank of any kind like a space, and ends at two in a row.

## Assertion columns

A no-break space in the indentation counts as one column, like a space. hledger counts a wide
character (U+3000, or a CJK letter) as two columns; ledgermill counts it as one
(`blank-wide-column`: hledger blames column 9 for a `=` that is the eighth character of its line).

## Probe

In `probes/`: `blank-line-in-directive-block`, `blank-line-last-in-block`,
`blank-line-last-in-block-cr`, `blank-line-empty-crlf-ends-block`, `blank-line-last-after-block`,
`blank-line-after-sample`, `blank-line-last-after-sample`, `blank-line-format-after-other-lines`,
`account-comment-type`, `account-comment-ended-by-note`, `account-comment-ended-by-blank-line`,
`account-comment-ended-by-hash`, `account-comment-ended-by-star`, `account-comment-first-type`,
`blank-unicode-indent`, `blank-unicode-line-ends-transaction`, `blank-unicode-last-line`,
`blank-unicode-assertion-column`, `blank-unicode-words`, `blank-unicode-tag-two-words`,
`blank-unicode-tag-no-name`, `blank-unicode-apply-account`, `blank-unicode-period-single`,
`blank-unicode-end-apply-year`, `blank-indented-include`, `alias-blank`, `alias-blank-regex`,
`apply-account-blank`, `blank-wide-column`, `account-name-blank` (all `.journal`).

Command, for each:

```sh
hledger --no-conf -f spec/hledger/probes/NAME.journal print
```

## Output

hledger accepts these. The amounts of `blank-line-in-directive-block` and
`blank-line-format-after-other-lines` are `125 EUR` and `-125`, so their `format 1.000,00 EUR` line
took effect. `account-comment-type` balances, so `zz` is a conversion account.
`account-name-blank` balances, so `equity:x y` is one too; its accounts are `p q:a`,
`p q:equity:x y` and `p q:b`.

```text
blank-line-in-directive-block       exit 0
blank-line-last-in-block            exit 0
blank-line-last-in-block-cr         exit 0
blank-line-format-after-other-lines exit 0
account-comment-type                exit 0
blank-unicode-indent                exit 0, two transactions (lines 9 and 16)
blank-unicode-words                 exit 0
```

It rejects the others:

| Probe | Position | Message |
| --- | --- | --- |
| `blank-line-empty-crlf-ends-block` | 3:3 | `expecting newline` |
| `blank-line-after-sample` | 3:3 | `expecting newline` |
| `blank-line-last-after-block` | 3:9 | `unexpected end of input` |
| `blank-line-last-after-sample` | 2:9 | `unexpected end of input` |
| `account-comment-ended-by-note`, `-hash`, `-star` | 5-9 | unbalanced |
| `account-comment-ended-by-blank-line` | 6-10 | unbalanced |
| `account-comment-first-type` | 4-8 | unbalanced |
| `blank-unicode-line-ends-transaction` | 5:3 | `unexpected 'c'` |
| `blank-unicode-last-line` | 4:2 | `unexpected end of input` |
| `blank-unicode-assertion-column` | 2:8 | `Balance assertion failed in a` |
| `blank-unicode-tag-two-words` | 1:7 | `unexpected 'x'` |
| `blank-unicode-tag-no-name` | 1:5 | `unexpected newline` |
| `blank-unicode-apply-account` | 1:16 | `unexpected non-breaking space` |
| `blank-unicode-period-single` | 1:10 | `remainder of period expression cannot be parsed` |
| `blank-unicode-end-apply-year` | 1:11 | `unexpected "year<newline>"` |
| `blank-indented-include` | 1:3 | `unexpected 'i'` |
| `alias-blank` | 1:7 | `unexpected '='` |
| `alias-blank-regex` | 1:9 | `unexpected newline` |
| `apply-account-blank` | 1:16 | `unexpected space` |
| `blank-wide-column` | 2:9 | `Balance assertion failed in a` |
