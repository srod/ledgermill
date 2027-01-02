// The blank characters and blank lines of spec/hledger/blank-lines.md, for the random journals.

/** Every character hledger counts as blank, but the newline and the carriage return: ledgermill refuses one inside a line. */
const BLANKS = [" ", "\t", "\v", "\f", "\u00a0", "\u1680", "\u2000", "\u2003", "\u200a", "\u202f", "\u205f", "\u3000"] as const;

export function blankForms(r: () => number) {
  const pick = <T>(xs: readonly T[]): T => xs[Math.floor(r() * xs.length)] as T;
  /** One to three blanks, mostly spaces and tabs: an indentation, or what separates two words. */
  const blanks = (): string => Array.from({ length: 1 + Math.floor(r() * 3) }, () => (r() < 0.6 ? pick([" ", "\t"]) : pick(BLANKS))).join("");
  return {
    /** One blank, as one inside a name. */
    blank: (): string => pick(BLANKS),
    blanks,
    /** A line of only blanks, without its newline: it goes on a directive's block. Now and then with the CR of a CRLF ending. */
    blankLine: (): string => `${blanks()}${r() < 0.15 ? "\r" : ""}`,
    /** An empty line, without its newline: it ends a block. */
    emptyLine: (): string => (r() < 0.2 ? "\r" : ""),
  };
}
