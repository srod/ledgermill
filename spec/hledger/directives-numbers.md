# Directives that decide number marks

Reference: hledger 1.52.4 (`hledger --version`: `hledger 1.52.4, mac-aarch64`), 2026-10-20; the
`directive-commodity-format-*` probes 2026-11-22.

## Rule

A lone `.` or `,` followed by three digits (`1,000`) is read with what the file declared before
that line:

1. `decimal-mark .` or `decimal-mark ,` decides for every commodity;
2. else a `commodity` directive for the amount's commodity: either a sample amount
   (`commodity 1.000,00 EUR`) or a symbol with an indented `format` line;
3. else a `D` directive's sample amount decides for every commodity;
4. else the separator is the decimal mark.

The commodity in rule 2 is the one written. A number written without one takes a `commodity`
directive for the empty commodity (`commodity 1.000,00 ""`) or else `D`'s sample, not the
directive for the commodity `D` then gives it: after `D 1,000.00 EUR` and
`commodity 1.000,00 EUR`, `1,000` is 1000 EUR and `1,000 EUR` is 1.000 EUR
(`probes/directive-bare-number-marks.journal`, 2026-12-27).

The latest `commodity` directive for a commodity replaces the one before it, also when it gives no
sample: after `commodity 1.000,00 EUR`, a line `commodity EUR` (quoted or not, with a comment, or
with indented lines other than `format`) leaves the commodity with no mark, so `12.5 EUR` is 12.5
again and not 125. Rules 3 and 4 then decide. It clears nothing for other commodities, and
`decimal-mark` still comes first (`probes/directive-commodity-cleared.journal`, 2026-12-29).

A `commodity` directive with `format` lines takes effect when it ends, with the last of them. A
line of blanks does not end it ([blank lines](blank-lines.md)). Each
sample is read with the mark from before the directive, so after `commodity 1.000,00 EUR` the lines
`commodity EUR` and `format 1000.00 EUR` are an error: the point groups digits there
(`probes/directive-commodity-format-block.journal`, 2026-12-29).

The declared mark wins even when the separator is not followed by three digits: after
`commodity 1,000.00 EUR`, `1,5 EUR` is 15. Space groups override every declaration.

The indented `format` line needs a blank after the word `format`. `format1.00 USD` and
`formatted yes` are parse errors, at the column right after `format`.

A `commodity` or `D` sample amount is read like any amount, with what is already declared, and must
end up with a decimal mark (`commodity 1000 EUR` is an error; `D 1.00 EUR` after `decimal-mark ,`
is an error because `1.00` then has no decimal mark). A sample without a symbol is
[different](#samples-without-a-symbol) while a `D` is in force.

`D AMOUNT` also gives its commodity to every amount written without one (prices and lot costs
included). Directives reach only the lines after them, in their own `-f` file: another `-f` file sees
none of them. Included files have their own scope rules, and `commodity` marks outlast the child that
declares them ([includes](includes.md#commodity-marks)).

## Samples without a symbol

Measured 2027-01-02. A sample that writes no commodity symbol, not even `""`, is read as an amount
of `D`'s commodity while a `D` is in force (the empty commodity too):

- it carries `D`'s mark, whatever its own notation, and needs no decimal mark of its own:
  after `D 1.000,00 $`, both `D 1,000.00` and `commodity 1000` mean `$` with a comma;
- a `commodity` line so declares that mark for `D`'s commodity, over an earlier one; a `D` line
  leaves `D`'s commodity and mark as they were;
- the symbol of a `format` line is `D`'s commodity, so under `commodity ""` it is an error;
- the number must still parse under the mark that reads it (`decimal-mark`, else the empty
  commodity's, else `D`'s): with a comma `1.5E+3` is an error;
- the places a `D` gives to a price with no commodity are the most of its own and of the `D`
  before it.

With a written symbol, `""` included, or with no `D` in force, nothing of this applies. A file
included again is read with the `D` then in force
([includes](includes.md#samples-of-a-file-read-again)).

## The symbol of a `commodity` line

Only a space or a tab ends an unquoted symbol. A no-break space, a vertical tab or another blank
directly after it is part of it, and so is a carriage return that ends the file, so `commodity EUR`
followed by one of them says nothing about `EUR`. One before the symbol is not: `commodity <NBSP>EUR`
is about `EUR`.

## Probe

`probes/sample-bare-under-default.journal`, `probes/sample-bare-format-symbol.journal`,
`probes/sample-bare-places.journal`, `probes/commodity-symbol-blank.journal`,
`probes/directive-decimal-mark.journal`, `probes/directive-commodity-format.journal`, `probes/directive-default-commodity.journal`, `probes/directive-precedence.journal`, `probes/directive-commodity-needs-mark.journal`, `probes/directive-scope-a.journal` + `probes/directive-scope-b.journal`,
`probes/directive-commodity-format-glued.journal`, `probes/directive-commodity-format-word.journal`, `probes/directive-commodity-cleared.journal`, `probes/directive-commodity-format-block.journal`

Command:

```sh
spec/hledger/show.sh spec/hledger/probes/directive-decimal-mark.journal
spec/hledger/show.sh spec/hledger/probes/directive-commodity-format.journal
spec/hledger/show.sh spec/hledger/probes/directive-default-commodity.journal
spec/hledger/show.sh spec/hledger/probes/directive-precedence.journal
spec/hledger/show.sh spec/hledger/probes/directive-scope-a.journal spec/hledger/probes/directive-scope-b.journal
spec/hledger/show.sh spec/hledger/probes/directive-commodity-cleared.journal
spec/hledger/show.sh spec/hledger/probes/directive-commodity-format-block.journal
hledger --no-conf -f spec/hledger/probes/directive-commodity-needs-mark.journal print -O json
spec/hledger/probe-verdicts.sh spec/hledger/probes/directive-commodity-format-glued.journal \
  spec/hledger/probes/directive-commodity-format-word.journal
spec/hledger/show.sh spec/hledger/probes/sample-bare-under-default.journal
hledger --no-conf -f spec/hledger/probes/sample-bare-format-symbol.journal print
hledger --no-conf -f spec/hledger/probes/sample-bare-places.journal prices
hledger --no-conf -f spec/hledger/probes/commodity-symbol-blank.journal print
```

## Output

sample-bare-under-default (1.000 `$` both times):

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"t","comment":"","line":5,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["$",1000,3]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["$",-1000,3]]}]}
{"date":"2026-01-02","status":"Unmarked","code":"","description":"u","comment":"","line":11,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["$",1000,3]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["$",-1000,3]]}]}
```

sample-bare-format-symbol, at 3:10:

```text
commodity directive symbol "" and format directive symbol "$" should be the same
(exit status 1)
```

sample-bare-places:

```text
P 2026-01-01 A 2.000000 $
```

commodity-symbol-blank (the point of `commodity 1,000.00 EUR` still groups):

```text
2026-01-01 t
    a      1,000. EUR
    b
```

directive-decimal-mark:

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"a lone comma is the decimal mark, a lone point groups","comment":"","line":3,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1000,3]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1000,0]]},{"account":"c","type":"RegularPosting","comment":"","amounts":[["",999000,3]]}]}
```

directive-commodity-format:

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"per commodity","comment":"","line":5,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["EUR",1000,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["USD",-1000,0]]},{"account":"c","type":"RegularPosting","comment":"","amounts":[["X",1000,3]]},{"account":"d","type":"RegularPosting","comment":"","amounts":[["EUR",-1000,0],["USD",1000,0],["X",-1000,3]]}]}
{"date":"2026-01-02","status":"Unmarked","code":"","description":"the declared mark wins even without three digits","comment":"","line":11,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["EUR",15,1]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["EUR",-150,1]]},{"account":"c","type":"RegularPosting","comment":"","amounts":[["EUR",135,1]]}]}
{"date":"2026-01-03","status":"Unmarked","code":"","description":"but space groups make a lone mark the decimal mark","comment":"","line":16,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["EUR",100050,2]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["EUR",-100050,2]]}]}
```

directive-default-commodity:

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"amounts without a commodity get it","comment":"","line":3,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["EUR",5,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["EUR",-5,0]]}]}
{"date":"2026-01-02","status":"Unmarked","code":"","description":"its mark decides for every commodity","comment":"","line":7,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["USD",1000,0]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["USD",-1000,0]]},{"account":"c","type":"RegularPosting","comment":"","amounts":[["USD",1000,3]]},{"account":"d","type":"RegularPosting","comment":"","amounts":[["USD",-1000,3]]}]}
```

directive-precedence:

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"decimal-mark beats commodity and D","comment":"","line":5,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["EUR",1000,0,["@","USD",1,0]]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["USD",-1000,0]]},{"account":"c","type":"RegularPosting","comment":"","amounts":[["EUR",1000,3,["@","USD",1,0]]]},{"account":"d","type":"RegularPosting","comment":"","amounts":[["USD",-1000,3]]}]}
```

directive-scope-a + directive-scope-b:

```text
{"date":"2026-01-01","status":"Unmarked","code":"","description":"nothing from the other file applies","comment":"","line":1,"postings":[{"account":"a","type":"RegularPosting","comment":"","amounts":[["",1000,3]]},{"account":"b","type":"RegularPosting","comment":"","amounts":[["",-1000,3]]}]}
```

directive-commodity-cleared (each line's `a` posting; `b` is its opposite):

```text
2026-01-01 ["EUR",125,0]
2026-01-02 ["EUR",125,1]
2026-01-03 ["EUR",125,0]
2026-01-04 ["EUR",125,1]
2026-01-05 ["EUR",125,0]
2026-01-06 ["",125,1]
2026-01-07 ["EUR",125,0]
2026-01-08 ["EUR",125,0]
2026-01-09 ["EUR",125,0]
```

directive-commodity-format-block (each line's `a` posting):

```text
2026-01-01 ["EUR",125,1]
2026-01-02 ["EUR",125,0]
2026-01-03 ["EUR",125,0]
2026-01-04 ["USD",125,1]
```

directive-commodity-needs-mark:

```text
hledger: Error: spec/hledger/probes/directive-commodity-needs-mark.journal:1:11:
  |
1 | commodity 1000 EUR
  |           ^
Please include a decimal point or decimal comma in commodity directives,
to help us parse correctly. It may be followed by zero or more decimal digits.
Examples:
commodity $1000.            ; no thousands mark, decimal period, no decimals
(exit status 1)
```

directive-commodity-format-glued (`  format1.00 USD`) and directive-commodity-format-word
(`  formatted yes`), both on line 2:

```text
directive-commodity-format-glued | rejects | directive-commodity-format-glued.journal:2:9 | parse
directive-commodity-format-word | rejects | directive-commodity-format-word.journal:2:9 | parse
```

hledger's message is `unexpected '1'` for the first and `unexpected 't'` for the second.
