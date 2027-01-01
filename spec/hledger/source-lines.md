# Source lines and file layout

Reference: hledger 1.52.4 (`hledger --version`: `hledger 1.52.4, mac-aarch64`), 2026-10-19.

## Rule

- A transaction's source line is `tsourcepos[0].sourceLine`: the **header line**, counted from 1
  over the whole file, blank and comment lines included. (`tsourcepos[1]` is the end, one past
  the last line.)
- Lines end with `\n`. `\r\n` is accepted and changes nothing, including line numbers. The last
  line needs no newline, except as [below](#a-last-line-with-no-newline). A byte order mark at the start of a file is ignored.
- Postings may be indented with spaces (even one), a tab, any other blank, or a mix
  ([blank lines and blank characters](blank-lines.md)).
- `sourceName` is the path as hledger resolved it (absolute); ledgermill reports the name it
  was given.
- An empty file, or one with only comments, gives no transactions and no error.

A carriage return inside a line (not before its newline) is refused by ledgermill
(`control-character`).

## A last line with no newline

Most last lines read the same with and without the newline. hledger refuses these ("unexpected
end of input" or the like, at the end of that line), and ledgermill reports `parse-error` on that
line. Each holds for an included file's own last line too.

- A line of only blanks, even after a complete transaction or in a file of one such line, but not
  inside the block of a directive that takes free lines ([blank lines](blank-lines.md)).
- Any line of a `comment` block: the `comment` line itself, text, blanks or `end comment`. Text
  after `end comment` is its own error with or without the newline.
- `apply account NAME` and `end tag`, whatever follows them on the line. A `;` comment does not
  help `apply account`: one blank and `;` is accepted before a newline only.
- `Y`, `year`, `apply year`, `end aliases` and `end apply account`, only when a blank or a
  carriage return is the last character and no comment (`;`, and `#` or `*` where read) is on
  the line. `Y 2026 ; c` followed by a blank is accepted.
- `end apply tag` with anything but single spaces between its words (a tab, a no-break space,
  two spaces). Written with single spaces it takes any text. Written otherwise it takes none,
  with or without a newline.

A carriage return belongs to the line end only before a newline. As the last byte of a file it
is part of a commodity symbol it touches: `1 EUR` then the carriage return is a commodity of four
characters, which is why `format 1.00 EUR` under `commodity EUR` is then refused (two different
symbols). After anything else (an account, a left-hand symbol and its number) it is a blank.
ledgermill does the same.

## Probe

`probes/tab-indent.journal`, `probes/crlf.journal`, `probes/bom.journal`,
`probes/no-final-newline.journal`, `probes/empty.journal`,
`probes/spaces-only-last-line-no-newline.journal`, `probes/spaces-only-last-line-with-newline.journal`

Command:

```sh
spec/hledger/show.sh spec/hledger/probes/tab-indent.journal
spec/hledger/show.sh spec/hledger/probes/crlf.journal
spec/hledger/show.sh spec/hledger/probes/bom.journal
spec/hledger/show.sh spec/hledger/probes/no-final-newline.journal
spec/hledger/show.sh spec/hledger/probes/empty.journal
hledger -f spec/hledger/probes/spaces-only-last-line-no-newline.journal print -O json
spec/hledger/show.sh spec/hledger/probes/spaces-only-last-line-with-newline.journal
```

## Output

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"tab indent","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
{"date":"2026-01-02","status":"Unmarked","code":"","description":"mixed indent","comment":"","line":5,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
```
```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"crlf","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"c\n","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
```
```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"bom","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
```
```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"no final newline","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
```
```text
```
```text
hledger: Error: spec/hledger/probes/spaces-only-last-line-no-newline.journal:4:3:
  |
4 |   
  |   ^
unexpected end of input
(exit status 1)
```
```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"t","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1,0]]}]}
```

### Probes

`probes/last-line-*.journal`, one per line above; each but `comment-open-newline` has no final
newline. In `probes/last-line-includes/`, `comment-main` and `year-main` end with one and include
a file that does not. Probed 2027-01-01 with hledger 1.52.4.

```sh
cd spec/hledger/probes
for f in last-line-*.journal last-line-includes/*-main.journal; do hledger --no-conf -f $f print; done
hledger --no-conf -f last-line-symbol-cr.journal commodities | od -c
hledger --no-conf -f last-line-left-symbol-cr.journal commodities | od -c
```

| Probe (`last-line-`) | Exit | Line and column | hledger expects |
|---|---|---|---|
| `comment-word`, `comment-open`, `comment-end`, `comment-end-blanks` | 1 | 1:8, 2:2, 2:12, 2:14 | `newline` |
| `comment-main` (error in `comment-child`) | 1 | 2:12 | `newline` |
| `comment-open-newline` | 0 | | |
| `apply-account`, `apply-account-comment` | 1 | 1:16, 1:20 | `newline` |
| `end-tag` | 1 | 1:8 | `end of line` |
| `year-blanks`, `year-cr`, `apply-year-blank` | 1 | 1:9, 1:11, 1:17 | `newline` |
| `year-main` (error in `year-child`) | 1 | 1:9 | `newline` |
| `end-aliases-blank`, `end-apply-account-blank` | 1 | 1:13, 2:19 | `newline` |
| `year-comment` | 0 | | |
| `end-apply-tag` | 0 | | |
| `end-apply-tag-tab`, `end-apply-tag-nbsp`, `end-apply-tag-tab-text` | 1 | 1:20, 1:14, 1:21 | `end of line` |
| `format-cr` | 1 | 2:10 | the two symbols to be the same |
| `symbol-cr` | 0, commodity `E U R \r` | | |
| `left-symbol-cr` | 0, commodity `E U R` | | |
| `account-cr` | 0 | | |
