// The journals of `fuzz.ts --lines`: how hledger reads lines (spec/hledger/blank-lines.md, source-lines.md). Blank and empty
// lines in and after directive blocks, indentation by any blank, the comment of an `account` directive, `comment` blocks, and
// last lines with and without a newline. About four in ten journals are refused. Its own random stream.
import { blankForms } from "./blank-forms.ts";
import { rng } from "./rng.ts";

export function lineForms(seed: number): { journal: () => { text: string; used: string[] } } {
  const r = rng(seed ^ 0x1d872b41);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
  const chance = (p: number) => r() < p;
  const { blank, blanks, blankLine, emptyLine } = blankForms(r);

  /** A line hledger does not read as blank or indented: U+0085 and the zero-width space are ordinary characters. */
  const indent = (): string => (chance(0.002) ? pick(["\u0085", "\u200b"]) : blanks());
  const between = (): string => (chance(0.6) ? "  " : `${blanks()}${blanks()}`);
  const anyBlankLine = (): string => (chance(0.5) ? emptyLine() : blankLine());
  const comment = (): string => `${indent()}; c`;

  const posting = (account: string, amount: string): string => `${indent()}${account}${amount && `${between()}${amount}`}${chance(0.1) ? `${between()}; c` : ""}`;
  const transaction = (): string[] => {
    const amount = `${pick(["1", "12.5", "-3", "1,000.00"])} ${pick(["EUR", "USD"])}`;
    const lines = [`2026-01-0${1 + int(9)}${chance(0.9) ? " " : blanks()}t`, posting(pick(["a", "b:c"]), amount), posting("d", "")];
    if (chance(0.25)) lines.splice(1 + int(3), 0, comment());
    // A blank line in a transaction ends it: what follows is then out of place.
    if (chance(0.015)) lines.splice(2, 0, anyBlankLine());
    return lines;
  };
  const rule = (): string[] => {
    const lines = [pick(["~ monthly", "= a", `~${blanks()}monthly`, `=${blanks()}a`])];
    // Only an automated rule takes a multiplier.
    const times = lines[0]?.startsWith("=") ? "*2" : "2 EUR";
    for (let k = 0, n = int(3); k < n; k++) lines.push(chance(0.25) ? comment() : posting(pick(["a", "(b)"]), chance(0.5) ? "1 EUR" : times));
    if (chance(0.03)) lines.push(anyBlankLine(), posting("a", "1 EUR"));
    return lines;
  };

  /** The lines under a directive that takes free ones; `more` are its own. A line of blanks goes on, an empty line ends. */
  const block = (head: string, more: readonly (() => string)[]): string[] => {
    const lines = [head];
    for (let k = 0, n = int(6); k < n; k++)
      lines.push(chance(0.35) ? blankLine() : chance(0.01) ? emptyLine() : `${indent()}${pick(more)()}`);
    return lines;
  };
  const other = [() => "; c", () => "# c", () => "* c", () => "note x", () => "format x"];
  const accountBlock = (name: string): string[] => {
    const type = () => `; type:${chance(0.5) ? " " : ""}${pick(["V", "V", "V", "A", "nonsense"])}`;
    const head = `account ${name}${chance(0.25) ? `  ${chance(0.1) ? "; type: nonsense" : pick(["; type: V", "; c"])}` : ""}`;
    // A bad type on a line still in the comment is not written: hledger blames the `account` line and ledgermill the
    // tag's line. After the line that ends the comment a bad type is no error in either, which is what is asked here.
    let open = true;
    return block(head, [type, type, ...other]).map((line, i) => {
      open &&= i === 0 || line.trimStart().startsWith(";");
      return open && i > 0 ? line.replace("nonsense", "A") : line;
    });
  };
  /** A swap that balances only if `equity:x` is a conversion account, and the directive that may say so. */
  const conversion = (): string[][] => {
    // A blank inside a declared name is a space.
    const [declared, used] = chance(0.2) ? [`equity:x${blank()}y`, "equity:x y"] : ["equity:x", "equity:x"];
    const directive = accountBlock(declared);
    // Most say so directly under the directive; the rest leave it to the random lines, where a line may have ended the comment.
    if (chance(0.85)) directive.splice(1, 0, `${indent()}; type: V`);
    const swap = ["2026-01-02 swap", ...[[used, "-11 USD"], [used, "10 EUR"], ["assets:dollars", "11 USD @@ 10 EUR"], ["assets:euros", "-10 EUR"]].map(([a, n]) => `${indent()}${a}${between()}${n}`)];
    return chance(0.5) ? [directive, swap] : [swap, directive];
  };

  const blockDirective = (): string[] => {
    switch (int(5)) {
      case 0:
        return accountBlock(pick(["a", "d", "b:c"]));
      case 1:
        return block(pick(["payee P", `payee${blanks()}P`]), other);
      case 2:
        return block(pick(["tag t", `tag${blanks()}t`]), other);
      case 3:
        return block("python", other);
      default:
        // `format` must give a decimal mark and the same symbol; it counts wherever it stands in the block.
        return block(pick(["commodity EUR", "commodity USD  ; c", `commodity${blanks()}EUR`]), [
          () => `format${blanks()}1.000,00 ${chance(0.97) ? "EUR" : "USD"}`,
          ...other.slice(0, 4),
        ]);
    }
  };
  /** After a year, `end aliases` and `end apply account`, `#` and `*` start a comment as `;` does. */
  const remark = (): string => (chance(0.3) ? `${chance(0.8) ? blanks() : ""}${pick(["#", "*", ";"])}${pick(["", " c"])}` : "");
  const yearLine = (): string => `${pick(["Y 2026", "Y2026", "year 2026", "year2026", "apply year 2026"])}${remark()}`;
  /** Any blank may follow `alias`; with no name before `=` or a regex that is not closed, its own line is refused. */
  const alias = (): string => `alias${blanks()}${chance(0.9) ? "a=b" : pick(["= b", "/a"])}`;

  /** A directive that takes no indented lines: a blank line of any kind ends it, and indented text after that is refused. */
  const oneLine = (): string[] => {
    const head = pick(["commodity 1,000.00 EUR", "D 1,000.00 EUR", "P 2026-01-01 EUR 2 USD", alias(), yearLine(), `end aliases${remark()}`, "decimal-mark .", "; c", "# c", "* c"]);
    if (!chance(0.08)) return [head];
    return chance(0.4) ? [head, anyBlankLine(), `${indent()}${pick(["; c", "note x"])}`] : [head, anyBlankLine()];
  };
  const commentBlock = (): string[] => {
    const lines = [`comment${chance(0.2) ? blanks() : ""}`];
    for (let k = 0, n = int(3); k < n; k++) lines.push(chance(0.04) ? "end commentfoo" : pick(["text", "", blanks(), ` end comment`, "2026-99-99"]));
    // Left open, it swallows the rest of the file.
    if (chance(0.9)) lines.push(`end comment${chance(0.3) ? blanks() : ""}${chance(0.04) ? " after" : ""}`);
    return lines;
  };

  /** The lines a journal ends with: those hledger reads differently with no newline after them, and some it does not. */
  const ending = (): string[] => {
    switch (int(8)) {
      case 0:
        return [pick(["apply account x", "end tag", yearLine(), `end aliases${remark()}`, "account a", "account (v)"])];
      case 1:
        return [`apply account x${chance(0.5) ? `${blank()}y` : ""}`, ...(chance(0.5) ? transaction() : []), `end apply account${remark()}`];
      case 2:
        return [pick(["end apply tag", `end${blanks()}apply tag`, `end apply${blanks()}tag`])];
      case 3:
        return commentBlock();
      case 4:
        return ["commodity EUR", `${indent()}format 1.00 EUR`];
      case 5:
        return [...blockDirective(), blankLine()];
      case 6:
        return [...transaction(), chance(0.5) ? "" : blanks()];
      default:
        return [pick(["P 2026-01-01 EUR 2 USD", "commodity 1.00 EUR", "2026-01-09 t"]), ...(chance(0.5) ? [posting("a", "1 EUR"), posting("b", "")] : [])];
    }
  };
  /** What stands at the very end of the file: no carriage return but as its last character, or before the newline. */
  const tail = (): string => {
    const end = chance(0.25) ? pick(["", blanks(), blanks(), `${blanks()}; c`, `  ; c${blanks()}`, `${between()}text`]) : "";
    return `${end}${chance(0.2) ? "\r" : ""}${chance(0.5) ? "\n" : ""}`;
  };
  return {
    journal: () => {
      const blocks: string[][] = [];
      if (chance(0.3)) blocks.push(...conversion());
      for (let k = 0, n = 1 + int(4); k < n; k++) blocks.push(pick([transaction, transaction, blockDirective, blockDirective, oneLine, rule, commentBlock])());
      blocks.push(ending());
      const lines = blocks.flatMap((b, i) => {
        // Blocks may follow each other with nothing between; a transaction or a rule then takes what is indented.
        const gap = i === 0 || chance(0.1) ? [] : Array.from({ length: 1 + int(2) }, anyBlankLine);
        const crlf = chance(0.1);
        return [...gap, ...(crlf ? b.map((l) => (l.endsWith("\r") ? l : `${l}\r`)) : b)];
      });
      const last = lines.pop() ?? "";
      return { text: [...lines, `${last.replace(/\r$/, "")}${tail()}`].join("\n"), used: ["EUR", "USD"] };
    },
  };
}
