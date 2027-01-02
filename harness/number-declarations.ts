// The journals of `fuzz.ts --numbers`: `commodity` (with a sample, with `format` lines, or with neither), `D` and now and then
// `decimal-mark`, declared again and again between transactions whose amounts mean one number or another by what is declared at that
// line (`1,000`, `12.5`). The other random journals declare a mark at most once, at the top. hledger decides what each amount is.
// The `commodity` blocks hold comment lines and lines of blanks, are indented by any blank and are followed by blank lines of
// either kind (spec/hledger/blank-lines.md). Its own random stream.
import { blankForms } from "./blank-forms.ts";
import { rng } from "./rng.ts";

const NAMES = ["EUR", "USD", "$", '"X1"', '""'] as const;
/** Sample numbers with a decimal mark, the ones that end or start with it included. */
const SAMPLES = ["1.000,00", "1,000.00", "1000,00", "1000.00", "1000,", "1000.", "1.000,", "1,000.", "1 000,00", "1 000.00", "0,5", ".5", ",5"] as const;
/** Samples written with no symbol, which only a `D` in force lets go without a decimal mark (spec/hledger/directives-numbers.md). */
const BARE = [...SAMPLES, "1000", "1 000", "-5", "1,000", "1.5E+3"] as const;
/** Amounts, most of them ambiguous. */
const NUMBERS = ["12.5", "12,5", "1,000", "1.000", "1,234.5", "1.234,5", "1 000", "1 000,5", "1,000,000", "1.000.000", ".5", ".500", ",5", ",500", "7", "7,", "7."] as const;

export function numberDeclarations(seed: number): { journal: () => { text: string; used: string[] } } {
  const r = rng(seed ^ 0x2f6e2b1);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
  const chance = (p: number) => r() < p;
  const { blanks, blankLine, emptyLine } = blankForms(r);

  /** Now and then a line that says nothing in a `commodity` block; seldom an empty one, which ends it. */
  const noise = (): string => {
    if (!chance(0.25)) return "";
    if (chance(0.04)) return `${emptyLine()}\n`;
    return chance(0.4) ? `${blankLine()}\n` : `${blanks()}${pick([";", "#", "*"])} c\n`;
  };
  /** What may follow a declaration, before the empty line that separates it from the next block. */
  const after = (): string => (chance(0.15) ? `${chance(0.6) ? blankLine() : emptyLine()}\n` : "");

  /** A number that starts with a comma is only one after a symbol; before it, hledger mostly rejects the whole journal. */
  const amount = (name: string, number: string): string => {
    const left = number.startsWith(",") ? !chance(0.01) : chance(0.3);
    return left ? `${name}${chance(0.8) ? " " : ""}${number}` : `${number} ${name}`;
  };
  const signed = (number: string) => (chance(0.2) && !number.startsWith(",") ? `-${number}` : number);

  const sample = (name: string): string => (chance(0.12) ? pick(BARE) : amount(name, pick(SAMPLES)));

  const declaration = (): string => {
    if (chance(0.04)) return `decimal-mark ${pick([".", ","])}\n`;
    if (chance(0.15)) return `D ${sample(pick(["EUR", "USD", "$"]))}\n${after()}`;
    const name = pick(NAMES);
    // A sample on the directive's line takes no indented lines.
    if (chance(0.45)) return `commodity ${sample(name)}\n${after()}`;
    // Several `format` lines: each is read with the mark from before the directive, and the last one wins.
    const lines = chance(0.5) ? 0 : 1 + int(3);
    const written = () => (chance(0.8) ? `format ${sample(name)}` : "note n");
    const indented = Array.from({ length: lines }, () => `${noise()}${blanks()}${written()}\n`).join("");
    return `commodity ${name}${chance(0.1) ? "  ; c" : ""}\n${indented}${noise()}${after()}`;
  };
  const transaction = (k: number): string => {
    // With no symbol written, `D`'s commodity is given.
    const written = chance(0.2) ? signed(pick(NUMBERS.filter((n) => !n.startsWith(",")))) : amount(pick(NAMES), signed(pick(NUMBERS)));
    return `2026-01-0${1 + int(9)} t${k}\n    a  ${written}\n    b\n`;
  };
  const price = (): string => `P 2026-01-0${1 + int(9)} AAA ${amount(pick(["EUR", "USD", "$", '"X1"']), pick(NUMBERS))}\n`;

  return {
    journal: () => {
      const blocks: string[] = [];
      for (let k = 0, n = 2 + int(5); k < n; k++) {
        for (let d = int(4); d > 0; d--) blocks.push(declaration());
        blocks.push(transaction(k));
        if (chance(0.2)) blocks.push(price());
      }
      return { text: blocks.join("\n"), used: ["EUR", "USD", "$", "X1", "AAA"] };
    },
  };
}
