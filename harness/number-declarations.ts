// The journals of `fuzz.ts --numbers`: `commodity` (with a sample, with `format` lines, or with neither), `D` and now and then
// `decimal-mark`, declared again and again between transactions whose amounts mean one number or another by what is declared at that
// line (`1,000`, `12.5`). The other random journals declare a mark at most once, at the top. hledger decides what each amount is.
// Its own random stream.
import { rng } from "./rng.ts";

const NAMES = ["EUR", "USD", "$", '"X1"', '""'] as const;
/** Sample numbers with a decimal mark, the ones that end or start with it included. */
const SAMPLES = ["1.000,00", "1,000.00", "1000,00", "1000.00", "1000,", "1000.", "1.000,", "1,000.", "1 000,00", "1 000.00", "0,5", ".5", ",5"] as const;
/** Amounts, most of them ambiguous. */
const NUMBERS = ["12.5", "12,5", "1,000", "1.000", "1,234.5", "1.234,5", "1 000", "1 000,5", "1,000,000", "1.000.000", ".5", ".500", ",5", ",500", "7", "7,", "7."] as const;

export function numberDeclarations(seed: number): { journal: () => { text: string; used: string[] } } {
  const r = rng(seed ^ 0x2f6e2b1);
  const int = (n: number) => Math.floor(r() * n);
  const pick = <T>(xs: readonly T[]): T => xs[int(xs.length)] as T;
  const chance = (p: number) => r() < p;

  /** A number that starts with a comma is only one after a symbol; before it, hledger mostly rejects the whole journal. */
  const amount = (name: string, number: string): string => {
    const left = number.startsWith(",") ? !chance(0.01) : chance(0.3);
    return left ? `${name}${chance(0.8) ? " " : ""}${number}` : `${number} ${name}`;
  };
  const signed = (number: string) => (chance(0.2) && !number.startsWith(",") ? `-${number}` : number);

  const declaration = (): string => {
    if (chance(0.04)) return `decimal-mark ${pick([".", ","])}\n`;
    if (chance(0.15)) return `D ${amount(pick(["EUR", "USD", "$"]), pick(SAMPLES))}\n`;
    const name = pick(NAMES);
    if (chance(0.45)) return `commodity ${amount(name, pick(SAMPLES))}\n`;
    // Several `format` lines: each is read with the mark from before the directive, and the last one wins.
    const lines = chance(0.5) ? 0 : 1 + int(3);
    const indented = Array.from({ length: lines }, () => (chance(0.8) ? `  format ${amount(name, pick(SAMPLES))}\n` : "  note n\n")).join("");
    return `commodity ${name}${chance(0.1) ? "  ; c" : ""}\n${indented}`;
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
