//! Reading the raw text around the parser: line numbers, and the lines that are refused before
//! the parser sees them. Includes are resolved separately from the disk-aware parser.

use super::expr::{self, Expressions};
use super::includes::Directive;
use super::plugins::{self, Plugin};
use super::roots::{self, Roots};
use crate::diagnostic::{BookingReason, Diagnostic};
use crate::problem::Unsupported;
use std::borrow::Cow;
use std::collections::HashSet;

/// Byte offsets where each line starts.
pub(super) fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(text.match_indices('\n').map(|(i, _)| i + 1))
        .collect()
}

/// 1-based line of a byte offset.
pub(super) fn line_of(starts: &[usize], offset: usize) -> u32 {
    let index = starts.partition_point(|&s| s <= offset);
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// A line refused before the parser runs.
pub(super) struct Refusal {
    pub line: u32,
    pub diagnostic: Diagnostic,
}

/// Options checked to change nothing transactions or postings show
/// (spec/beancount/options-and-directives.md); `booking_method` is read from the parser. The
/// `name_*` options are not here: `roots.rs` reads them, and a repeat of one is not dropped.
const HARMLESS_OPTIONS: &[&str] = &[
    "title",
    "operating_currency",
    "render_commas",
    "documents",
    "booking_method",
    "long_string_maxlines",
    "conversion_currency",
    "account_previous_balances",
    "account_previous_earnings",
    "account_previous_conversions",
    "account_current_earnings",
    "account_current_conversions",
    "account_unrealized_gains",
    "account_rounding",
];

/// Longest run of digits (and `,` `.` inside it) read as a number.
const MAX_NUMBER_CHARS: usize = 22;

fn starts_with_keyword(line: &str, keyword: &str) -> bool {
    line.strip_prefix(keyword)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with([' ', '\t', '"']))
}

/// The line without its quoted strings and its `;` comment, given whether a string is already open
/// at the start of the line.
fn code_of(line: &str, mut in_string: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut escaped = false;
    for c in line.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(' ');
        } else if c == ';' {
            break;
        } else {
            out.push(c);
        }
    }
    out
}

/// `{*}` and `, *}` mark a lot merge; the `*` is not an operator.
fn merge_marker_removed(code: &str) -> String {
    // Walking backwards keeps "is the next char that is not blank a `}`" as one flag, where
    // looking ahead from every `*` would rescan a long run of blanks each time.
    let mut backwards = Vec::with_capacity(code.len());
    let mut before_brace = false;
    for c in code.chars().rev() {
        if !(c == '*' && before_brace) {
            backwards.push(c);
        }
        if !c.is_whitespace() {
            before_brace = c == '}';
        }
    }
    backwards.into_iter().rev().collect()
}

fn longest_number(code: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for c in code.chars() {
        if c.is_ascii_digit() || (run > 0 && (c == ',' || c == '.')) {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// `2026-01-02`, possibly with more after it (`2026-01-02}`).
pub(super) fn is_date_like(token: &str) -> bool {
    token.len() >= 10
        && token.bytes().take(10).enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
}

/// A number in a piece of a cost: a token that starts with a digit or a dot, not a date.
fn has_number(part: &str) -> bool {
    part.split(|c: char| c == ',' || c.is_whitespace())
        .any(|t| {
            let t = t.trim_start_matches(['+', '-', '(']);
            t.starts_with(|c: char| c.is_ascii_digit() || c == '.') && !is_date_like(t)
        })
}

/// `{# 5 EUR}` and `{2 # EUR}`: a `#` with a number missing on one side. The reference works the
/// missing part out (inferred-cost-and-price.md); the rewrite of `{{ total }}` into `{# total}`
/// would make it look like a written total, so it is refused here, on the text as written.
fn has_partial_cost(code: &str) -> bool {
    let mut rest = code;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return false;
        };
        if let Some((left, right)) = after[..close].split_once('#')
            && !(has_number(left) && has_number(right))
        {
            return true;
        }
        rest = &after[close + 1..];
    }
    false
}

fn option_name(line: &str) -> Option<String> {
    let rest = line.strip_prefix("option")?;
    let start = rest.find('"')? + 1;
    let end = rest.get(start..)?.find('"')? + start;
    rest.get(start..end).map(str::to_string)
}

/// Whether a line can be skipped by `prescan`'s number checks without looking at its code: it
/// has none of the characters that make an expression, a tolerance or a partial cost, and no run of digits
/// long enough to refuse. Strings and comments only ever remove characters from the code, so
/// what holds for the whole line holds for the code too (the converse need not hold).
fn plainly_fine(raw: &str) -> bool {
    let mut run = 0usize;
    let mut after_sign = false;
    for b in raw.bytes() {
        if matches!(b, b'(' | b')' | b'/' | b'*' | b'#' | b'~') {
            return false;
        }
        // Two signs with only blanks between: `--4`, looked at closer.
        if matches!(b, b'+' | b'-') {
            if after_sign {
                return false;
            }
            after_sign = true;
        } else if b != b' ' && b != b'\t' {
            after_sign = false;
        }
        if b.is_ascii_digit() || (run > 0 && (b == b',' || b == b'.')) {
            run += 1;
            if run > MAX_NUMBER_CHARS {
                return false;
            }
        } else {
            run = 0;
        }
    }
    true
}

/// What a `plugin` line says (spec/beancount/auto-accounts.md).
enum PluginLine<'a> {
    /// A module name as written between the quotes, and whether a configuration string follows.
    Named { module: &'a str, config: bool },
    /// Any other form, the keyword alone included: the reference rejects it and so does the
    /// parser, which reports it.
    Malformed,
}

/// The text of a string whose opening quote is already cut off, as written (escapes are not
/// read: a backslash makes the next character part of the string, so `\"` does not end it), and
/// what follows the closing quote.
pub(super) fn string_at(rest: &str) -> Option<(&str, &str)> {
    let mut chars = rest.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '"' => return Some((rest.get(..at)?, rest.get(at + 1..)?)),
            _ => {}
        }
    }
    None
}

/// Decode a quoted value after `string_at` has found its boundaries.
pub(super) fn decode_string(written: &str) -> Option<Cow<'_, str>> {
    Some(if written.contains('\\') {
        let mut decoded = String::with_capacity(written.len());
        let mut chars = written.chars();
        while let Some(c) = chars.next() {
            decoded.push(if c == '\\' {
                match chars.next()? {
                    // A backslash cannot escape a line feed: the reference rejects the string.
                    '\n' => return None,
                    't' => '\t',
                    'n' => '\n',
                    'r' => '\r',
                    'f' => '\u{c}',
                    'b' => '\u{8}',
                    escaped => escaped,
                }
            } else {
                c
            });
        }
        Cow::Owned(decoded)
    } else {
        Cow::Borrowed(written)
    })
}

/// Whether only blanks and a `;` comment are left on the line.
pub(super) fn nothing_more(rest: &str) -> bool {
    let rest = rest.trim_start_matches([' ', '\t']);
    rest.is_empty() || rest.starts_with([';', '\n', '\r'])
}

/// Read a `plugin` line. `from_line` is the text from the start of the line to the end of the
/// file: a string may run over several lines, and the name is then written with them.
fn plugin_line(from_line: &str) -> PluginLine<'_> {
    let rest = from_line.strip_prefix("plugin").unwrap_or(from_line);
    let Some((module, rest)) = rest
        .trim_start_matches([' ', '\t'])
        .strip_prefix('"')
        .and_then(string_at)
    else {
        return PluginLine::Malformed;
    };
    if nothing_more(rest) {
        return PluginLine::Named {
            module,
            config: false,
        };
    }
    match rest
        .trim_start_matches([' ', '\t'])
        .strip_prefix('"')
        .and_then(string_at)
    {
        Some((_, rest)) if nothing_more(rest) => PluginLine::Named {
            module,
            config: true,
        },
        _ => PluginLine::Malformed,
    }
}

/// What `prescan` found before parsing the entries.
pub(super) struct Prescan<'a> {
    pub includes: Vec<Directive<'a>>,
    pub refusals: Vec<Refusal>,
    /// Effective schedule in declaration order. One entry can represent several plugin lines.
    pub plugins: Vec<Plugin>,
    /// The names of the account roots, line by line.
    pub roots: Roots,
    /// The lines of a `name_*` option whose value is not a root name: errors, as in the reference.
    pub bad_root_names: Vec<u32>,
}

/// Lines to refuse, found without the parser.
pub(super) fn prescan(text: &str) -> Prescan<'_> {
    let mut includes = Vec::new();
    let mut out = Vec::new();
    let mut asked = plugins::Schedule::default();
    let mut roots = Roots::new();
    let mut bad_root_names = Vec::new();
    let bom = text.starts_with('\u{feff}');
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut offset = 0;
    let mut in_string = false;
    for (index, raw) in text.split('\n').enumerate() {
        let line = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let from_line = text.get(offset..).unwrap_or_default();
        offset += raw.len() + 1;
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let was_in_string = in_string;
        in_string = string_after_line(raw, was_in_string);
        if !was_in_string && is_comment_at_margin(raw) {
            continue;
        }
        let refuse = |diagnostic| Refusal { line, diagnostic };
        let unsupported = |construct| refuse(Diagnostic::unsupported(construct));
        if !was_in_string && starts_with_keyword(raw, "include") {
            // A byte-order mark spoils the directive's first token, so that line includes nothing.
            if let Some(include) = from_line
                .strip_prefix("include")
                .filter(|_| !(bom && index == 0))
                .and_then(|rest| Directive::read(line, rest))
            {
                includes.push(include);
            }
        } else if !was_in_string && starts_with_keyword(raw, "plugin") {
            // Any configuration string makes the reference fail to apply the plugin.
            match plugin_line(from_line) {
                PluginLine::Named { module, config } => {
                    match plugins::named(module).filter(|_| !config) {
                        Some(supported) => {
                            if let Some(construct) = asked.record(supported) {
                                out.push(unsupported(construct));
                            }
                        }
                        None => out.push(refuse(Diagnostic::UnsupportedPlugin {
                            module: module.to_string(),
                        })),
                    }
                }
                // The parser gives the syntax error, on the line the reference gives it.
                PluginLine::Malformed => {}
            }
        } else if !was_in_string && starts_with_keyword(raw, "option") {
            match option_name(raw) {
                Some(name) if HARMLESS_OPTIONS.contains(&name.as_str()) => {}
                Some(name) if roots::is_option(&name) => match roots.option(line, raw) {
                    roots::Outcome::Fine => {}
                    roots::Outcome::NotAName => bad_root_names.push(line),
                },
                // The keyword alone: the parser gives the syntax error, where the reference does.
                None if raw.strip_prefix("option").is_some_and(nothing_more) => {}
                name => out.push(refuse(Diagnostic::UnsupportedOption { name })),
            }
        } else if plainly_fine(raw) || (was_in_string && in_string && !raw.contains('"')) {
            // Nothing to refuse: the checks below would find nothing (or the line is all string).
        } else if raw.starts_with([' ', '\t']) {
            let code = code_of(raw, was_in_string);
            if longest_number(&code) > MAX_NUMBER_CHARS {
                out.push(unsupported(Unsupported::NUMBER_TOO_LARGE));
            } else if has_partial_cost(&code) {
                out.push(unsupported(Unsupported::COST_PARTIAL));
            } else if unreadable_sign(&code) {
                out.push(unsupported(Unsupported::NUMBER_EXPRESSION));
            }
        } else {
            let code = code_of(raw, was_in_string);
            if longest_number(&code) > MAX_NUMBER_CHARS {
                out.push(unsupported(Unsupported::NUMBER_TOO_LARGE));
            } else if !was_in_string && is_amount_header(&code) && unreadable_sign(&code) {
                out.push(unsupported(Unsupported::NUMBER_EXPRESSION));
            }
        }
    }
    Prescan {
        includes,
        refusals: out,
        plugins: asked.plugins,
        roots,
        bad_root_names,
    }
}

/// Whether a sign stands in front of another (`--4`, `+-6`): the reference reads that, the parser
/// reads one sign only. Or a `~` tolerance that is a sum (`~ 1 + 2`): the parser reads a plain
/// number there. Lines with `( ) / *` are read by `expr.rs`, which reads both, so they do not
/// count.
fn unreadable_sign(code: &str) -> bool {
    if code.contains(['(', ')', '/', '*']) {
        return false;
    }
    let bytes = code.as_bytes();
    let signs = bytes
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b, b'+' | b'-'))
        .map(|(i, _)| i);
    for at in signs {
        // A sign of an operand starts a word: not `Assets:A--B`, not the `-` of `2026-01-02`.
        let before = bytes[..at].iter().rposition(|b| !matches!(b, b' ' | b'\t'));
        let glued = at > 0 && !matches!(bytes[at - 1], b' ' | b'\t' | b'{' | b'@' | b'~' | b',');
        let after = bytes[at + 1..]
            .iter()
            .find(|b| !matches!(b, b' ' | b'\t'))
            .copied();
        let binary = before.is_some_and(|i| matches!(bytes[i], b'0'..=b'9' | b'.'));
        if !glued && !binary && matches!(after, Some(b'+' | b'-')) {
            return true;
        }
    }
    // `~ 1 + 2`: an operator after the first character of the tolerance.
    if let Some(tilde) = code.find('~') {
        let tolerance: String = code[tilde + 1..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '+' | '-' | ' ' | '\t'))
            .collect();
        if tolerance
            .trim_start()
            .chars()
            .skip(1)
            .any(|c| matches!(c, '+' | '-'))
        {
            return true;
        }
    }
    false
}

/// A directive line that carries an amount: `balance` and `price`.
fn is_amount_header(code: &str) -> bool {
    matches!(code.split_whitespace().nth(1), Some("balance" | "price"))
}

fn is_flag_letter(c: char) -> bool {
    c.is_ascii_uppercase()
}

/// A transaction line whose flag is a bare capital letter: `2026-01-02 P "..."`.
fn header_flag_at(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let date = bytes.get(..10)?;
    let shaped = date.iter().enumerate().all(|(i, b)| match i {
        4 | 7 => *b == b'-',
        _ => b.is_ascii_digit(),
    });
    let letter = line.get(11..)?.chars().next()?;
    let after = line.get(12..)?.chars().next();
    (shaped
        && bytes.get(10) == Some(&b' ')
        && is_flag_letter(letter)
        && after.is_none_or(|c| c == ' ' || c == '\t'))
    .then_some(11)
}

/// A posting line whose flag is a bare capital letter: `  P Assets:Cash  1 EUR`.
fn posting_flag_at(line: &str) -> Option<usize> {
    let start = line.len() - line.trim_start().len();
    let rest = line.get(start..)?;
    let mut chars = rest.chars();
    let letter = chars.next()?;
    let gap = chars.next()?;
    let account = rest.get(1..)?.trim_start();
    let first_word = account.split([' ', '\t']).next()?;
    (is_flag_letter(letter)
        && (gap == ' ' || gap == '\t')
        && account.starts_with(|c: char| c.is_ascii_uppercase())
        && first_word.contains(':'))
    .then_some(start)
}

/// `{{}}` as `{}`, and a comma right after `{` dropped (`{ , "label"}`), outside strings and
/// comments: the reference reads both, the parser neither.
fn braces_tidied(line: &str, mut in_string: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut escaped = false;
    let mut skip_to = 0;
    for (i, c) in line.char_indices() {
        if i < skip_to {
            continue;
        }
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            ';' => {
                out.push_str(&line[i..]);
                break;
            }
            '{' => {
                let rest = &line[i + 1..];
                let trimmed = rest.trim_start();
                let empty_total = trimmed
                    .strip_prefix('{')
                    .and_then(|r| r.trim_start().strip_prefix("}}"));
                let after_comma = trimmed
                    .strip_prefix(',')
                    .filter(|r| !r.trim_start().starts_with('}'));
                if let Some(left) = empty_total {
                    out.push_str("{}");
                    skip_to = i + 1 + rest.len() - left.len();
                } else if let Some(left) = after_comma {
                    out.push('{');
                    skip_to = i + 1 + rest.len() - left.len();
                } else {
                    out.push(c);
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// `{{ total }}` as `{# total}`, outside strings and comments.
fn single_braces(line: &str, mut in_string: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut escaped = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if in_string {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            ';' => {
                out.push(c);
                out.extend(chars.by_ref());
            }
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push_str("{# ");
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            _ => out.push(c),
        }
    }
    out
}

/// The header of a transaction, `note` or `document` with a tag or a link written twice: the
/// reference reads the second as the first, the parser objects, so the second is blanked
/// (spec/beancount/noduplicates.md). `None` when there is nothing to blank.
fn repeated_labels_blanked(line: &str) -> Option<String> {
    let shaped = line.get(..10).is_some_and(|date| {
        date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    });
    let keyword = line.get(10..)?.split_whitespace().next()?;
    if !shaped
        || !line.contains(['#', '^'])
        || [
            "open",
            "close",
            "commodity",
            "price",
            "balance",
            "pad",
            "event",
            "query",
            "custom",
        ]
        .contains(&keyword)
    {
        return None;
    }
    let mut seen: Vec<&str> = Vec::new();
    let mut blank: Vec<(usize, usize)> = Vec::new();
    let mut in_string = false;
    let mut token_at: Option<usize> = None;
    let mut chars = line.char_indices().peekable();
    let mut previous_blank = true;
    while let Some((at, c)) = chars.next() {
        if in_string {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => in_string = false,
                _ => {}
            }
            previous_blank = false;
            continue;
        }
        let ends = c.is_whitespace() || c == ';';
        if let Some(start) = token_at
            && ends
        {
            let token = line.get(start..at)?;
            if seen.contains(&token) {
                blank.push((start, at));
            } else {
                seen.push(token);
            }
            token_at = None;
        }
        if c == ';' {
            break;
        }
        match c {
            '"' => in_string = true,
            '#' | '^' if previous_blank => token_at = Some(at),
            _ => {}
        }
        previous_blank = c.is_whitespace();
    }
    if let Some(start) = token_at {
        let token = line.get(start..)?;
        if seen.contains(&token) {
            blank.push((start, line.len()));
        }
    }
    if blank.is_empty() {
        return None;
    }
    let mut out = line.to_string();
    for (start, end) in blank {
        out.replace_range(start..end, &" ".repeat(end - start));
    }
    Some(out)
}

/// Whether a digit run starting at byte offset `start` starts a numeric literal (rather than sitting
/// inside a currency like `X1.Y`, `/1.A`, `X-1.Y`, a tag `#1.a`, a link `^1.a`, or a metadata key).
fn number_starts_at(bytes: &[u8], start: usize, in_braces: bool) -> bool {
    let start = match start.checked_sub(1).and_then(|i| bytes.get(i)) {
        Some(b'+' | b'-') => start - 1,
        _ => start,
    };
    match start.checked_sub(1).and_then(|i| bytes.get(i)) {
        None => true,
        Some(&b) => {
            matches!(b, b' ' | b'\t' | b'{' | b'@' | b'~' | b',') || (in_braces && b == b'#')
        }
    }
}

/// `5.` as `5`: the reference reads a number that ends in a dot, the parser does not.
///
/// Only drops a dot that ends a standalone numeric literal (including one glued to a currency like
/// `10.EUR`); dots inside currencies (`X1.Y`, `/1.A`), tags, links, metadata keys, strings, and
/// comments are preserved.
fn trailing_dots_dropped(line: &str, mut in_string: bool) -> Cow<'_, str> {
    // Most lines have no dot that ends a number: a dot after a digit and before another digit
    // (`12.50`) never does, so leave those alone without a closer look.
    let bytes = line.as_bytes();
    let candidate = bytes.iter().enumerate().any(|(i, &b)| {
        b == b'.'
            && i > 0
            && bytes.get(i - 1).is_some_and(u8::is_ascii_digit)
            && !bytes
                .get(i + 1)
                .is_some_and(|next| next.is_ascii_digit() || *next == b'.')
    });
    if !candidate {
        return Cow::Borrowed(line);
    }
    // Copied only once a dot is dropped: most lines keep every character.
    let mut out: Option<String> = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut brace_depth = 0usize;
    let mut digit_start: Option<usize> = None;
    let mut previous = ' ';
    let mut chars = line.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let mut skip = false;
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            digit_start = None;
        } else if in_comment {
            digit_start = None;
        } else if c == '"' {
            in_string = true;
            digit_start = None;
        } else if c == ';' {
            in_comment = true;
            digit_start = None;
        } else {
            match c {
                '{' => {
                    brace_depth += 1;
                    digit_start = None;
                }
                '}' => {
                    brace_depth = brace_depth.saturating_sub(1);
                    digit_start = None;
                }
                _ if c.is_ascii_digit() => {
                    digit_start.get_or_insert(at);
                }
                ',' if digit_start.is_some() => {}
                '.' => {
                    let ends_number = !chars
                        .peek()
                        .is_some_and(|(_, next)| next.is_ascii_digit() || *next == '.');
                    if previous.is_ascii_digit()
                        && ends_number
                        && digit_start
                            .is_some_and(|start| number_starts_at(bytes, start, brace_depth > 0))
                    {
                        skip = true;
                    }
                    digit_start = None;
                }
                _ => {
                    digit_start = None;
                }
            }
        }
        if skip {
            out.get_or_insert_with(|| line[..at].to_string());
        } else if let Some(out) = out.as_mut() {
            out.push(c);
        }
        previous = c;
    }
    out.map_or(Cow::Borrowed(line), Cow::Owned)
}

/// Where the minus sign of a negative tolerance is on a `balance` line (`500 ~ -0.5 EUR`). The
/// reference reads it and a negative tolerance passes nothing (spec/beancount/balance-directive.md);
/// the parser does not read it, so `normalize` drops the sign and says which lines had one.
fn negative_tolerance_at(line: &str) -> Option<usize> {
    if line.starts_with([' ', '\t']) || !line.contains('~') {
        return None;
    }
    let code = line.split(';').next()?;
    if code.split_whitespace().nth(1) != Some("balance") {
        return None;
    }
    let after = code.get(code.find('~')? + 1..)?;
    let trimmed = after.trim_start();
    trimmed.starts_with('-').then(|| code.len() - trimmed.len())
}

/// Whether a margin line is a comment the reference skips: it starts with `*` and has anything
/// after it, or with `#` and a character that cannot start a tag after it. A lone `*` or `#` and
/// `#tag` are syntax errors there (spec/beancount/syntax.md). A `\r` still on the line counts as
/// that character.
fn is_margin_comment(line: &str) -> bool {
    let mut chars = line.chars();
    match (chars.next(), chars.next()) {
        (Some('*'), Some(_)) => true,
        (Some('#'), Some(next)) => !is_label_char(next),
        _ => false,
    }
}

/// A character of a tag or link name: ASCII letters and digits, `_`, `-`, `.` and `/`. Others (an
/// accent, a Han character) end the name and are a lexical error of their own
/// (spec/beancount/indented-tags.md).
pub(super) fn is_label_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')
}

/// Whether a line at the margin starts like a comment but is a syntax error for the reference: one
/// of `*#!&?%:` alone on its line, or `#` and a tag. The line still has its `\r`, which counts as
/// the character after it.
fn is_margin_error(line: &str) -> bool {
    line.starts_with(['*', '#', '!', '&', '?', '%', ':']) && !is_comment_at_margin(line)
}

/// The bytes that end a word of a line's code: blanks, the delimiters around amounts, and the `"`
/// and `;` that start a string or a comment.
const WORD_BREAKS: [bool; 256] = {
    let mut table = [false; 256];
    let breaks = b" \t{},@~()\";";
    let mut i = 0;
    while i < breaks.len() {
        table[breaks[i] as usize] = true;
        i += 1;
    }
    table
};

fn is_word_break(b: u8) -> bool {
    WORD_BREAKS[usize::from(b)]
}

/// Whether a word (no space, brace, comma, `@`, `~`, parenthesis or quote in it) is a one-letter
/// currency glued to what follows it. `next` is the byte after the word, `None` at the end of the
/// line, and `eof` says that end is the end of the file. Bytes, not chars: every byte looked for
/// is ASCII, which never occurs inside a multi-byte sequence.
fn is_glued_currency(word: &[u8], next: Option<u8>, eof: bool) -> bool {
    // A sign and a number may be glued to the currency (`-2X`, `1.5X`). A word that starts with
    // `#`, `^` or `/` (a tag, a link, a longer currency) has no capital here and is not one.
    let start = word
        .iter()
        .position(|c| !(c.is_ascii_digit() || matches!(c, b'+' | b'-' | b',' | b'.')))
        .unwrap_or(word.len());
    let Some((letter, tail)) = word.get(start..).and_then(<[u8]>::split_first) else {
        return false;
    };
    if !letter.is_ascii_uppercase() {
        return false;
    }
    let glued = match tail.first().copied().or(next) {
        // A space, a tab or the end of the line after the letter: read as is. The end of the file
        // is not a line end for the reference.
        None => eof,
        Some(b' ' | b'\t') => false,
        // Otherwise only a longer currency saves it: one that ends in a letter or a digit.
        Some(_) => !tail
            .iter()
            .take_while(|&&c| expr::is_currency_byte(c))
            .any(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
    };
    // Accounts and metadata keys have capitals in them that are not currencies; looked at last,
    // as it reads the whole word.
    glued && !word.contains(&b':')
}

/// One pass over a line, given whether a string was open when it began: whether a word of its
/// code (outside strings and the comment) is a glued one-letter currency, and whether a string is
/// open after it. `\r` is a word byte: it is not a space for a one-letter currency.
fn scan_line(line: &[u8], mut open: bool, eof: bool) -> (bool, bool) {
    let mut found = false;
    let mut escaped = false;
    let mut i = 0;
    while let Some(&c) = line.get(i) {
        if open {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                open = false;
            }
            i += 1;
        } else if c == b'"' {
            open = true;
            i += 1;
        } else if c == b';' {
            break;
        } else if is_word_break(c) {
            i += 1;
        } else {
            let rest = line.get(i..).unwrap_or_default();
            let len = rest
                .iter()
                .position(|&b| is_word_break(b))
                .unwrap_or(rest.len());
            let word = rest.get(..len).unwrap_or_default();
            found = found || is_glued_currency(word, rest.get(len).copied(), eof);
            i += len;
        }
    }
    (found, open)
}

/// Lines with a one-letter currency glued to the character after it, outside strings, comments,
/// and margin comment lines (spec/beancount/check-errors.md). The parser reads `{2 X}` and `X;`
/// where the reference says `Invalid token: 'X}'`.
pub(super) fn glued_currency_errors(text: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let mut in_string = false;
    let last = text.bytes().filter(|&b| b == b'\n').count();
    for (index, raw) in text.split('\n').enumerate() {
        let raw = if index == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        if !in_string && is_comment_at_margin(raw) {
            continue;
        }
        let (found, open) = scan_line(raw.as_bytes(), in_string, index == last);
        in_string = open;
        if found {
            out.extend(u32::try_from(index + 1));
        }
    }
    out
}

/// What `book::said_on_reading` says of a posting, found in the text: the line and the reason of
/// each price written with a minus sign and each cost and price in two currencies, outside
/// strings and comments, the minus sign first on a line that has both. The reference reports each
/// as it reads the file, among the other errors of the parser in file order; where the file does
/// not read the parser gives no posting to look at. A posting is read line by line, so one that a
/// string spanning lines cuts in two is not found.
pub(super) fn said_on_reading_lines(text: &str) -> Vec<(u32, BookingReason)> {
    let mut out = Vec::new();
    let mut in_string = false;
    for (index, raw) in text.split('\n').enumerate() {
        let raw = if index == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let was_in_string = in_string;
        in_string = string_after_line(raw, was_in_string);
        if was_in_string || !raw.starts_with([' ', '\t']) {
            continue;
        }
        let Ok(line) = u32::try_from(index + 1) else {
            break;
        };
        let code = code_of(raw, false);
        if has_signed_price(&code) {
            out.push((line, BookingReason::NegativePrice));
        }
        if has_two_currencies(&code) {
            out.push((line, BookingReason::CostAndPriceCurrenciesDiffer));
        }
    }
    out
}

/// Whether a price on the line is one signed number below zero. An expression is not evaluated,
/// so `@ (1 - 3) EUR` and `@ -3 + 1 EUR` are not found, and `@ -1 + 3 EUR` (2 EUR, not an
/// error) is not taken for one.
fn has_signed_price(code: &str) -> bool {
    code.split('@').skip(1).any(|after| {
        after.trim_start().strip_prefix('-').is_some_and(|n| {
            let n = n.trim_start();
            let rest = n.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
            rest.len() < n.len()
                && !rest
                    .trim_start()
                    .starts_with(['+', '-', '*', '/', '(', ')'])
        })
    })
}

/// Whether the cost and the price on the line both name a currency, and not the same one. A total
/// price on units left out does not count: the reference drops it first.
fn has_two_currencies(code: &str) -> bool {
    let Some((head, rest)) = code.split_once('{') else {
        return false;
    };
    let Some((cost, after)) = rest.split_once('}') else {
        return false;
    };
    let Some((_, price)) = after.split_once('@') else {
        return false;
    };
    if price.starts_with('@') && !has_units_number(head) {
        return false;
    }
    matches!((currency_in(cost), currency_in(price)), (Some(a), Some(b)) if a != b)
}

/// Whether a number follows the account in what a posting has before its cost. A flag before the
/// account has no `:`.
fn has_units_number(head: &str) -> bool {
    head.split_whitespace()
        .skip_while(|word| !word.contains(':'))
        .nth(1)
        .is_some_and(|units| units.starts_with(|c: char| c.is_ascii_digit() || "+-(.".contains(c)))
}

/// The first commodity named in `text`: it starts with a capital letter, or with the `/` of a
/// slashed one. Numbers, divisions and dates have neither.
fn currency_in(text: &str) -> Option<&str> {
    let bytes = text.as_bytes();
    let start = (0..bytes.len()).find(|&at| {
        bytes.get(at).is_some_and(u8::is_ascii_uppercase)
            || expr::starts_slashed_currency(bytes, at)
    })?;
    let name = text.get(start..)?;
    let rest = name.bytes().skip(1);
    name.get(..1 + rest.take_while(|&b| expr::is_currency_byte(b)).count())
}

/// Whether a line at the margin is a comment the reference skips: `;`, or one of `*!&#?%:` and
/// another character (a `\r` is one). One of them alone on its line is a syntax error.
/// (`is_margin_error`).
fn is_comment_at_margin(line: &str) -> bool {
    match line.as_bytes() {
        [b';', ..] => true,
        [b'*' | b'#', ..] => is_margin_comment(line),
        [b'!' | b'&' | b'?' | b'%' | b':', _, ..] => true,
        _ => false,
    }
}

/// The directives that have no date. They end the entry above them, as a comment does.
fn is_undated_directive(line: &str) -> bool {
    [
        "option", "plugin", "include", "pushtag", "poptag", "pushmeta", "popmeta",
    ]
    .iter()
    .any(|keyword| starts_with_keyword(line, keyword))
}

/// Lines that are indented but follow a blank line or a comment or an option at the margin, so
/// that they belong to no entry (spec/beancount/format.md). The parser folds the blank away and
/// reads them as metadata or postings of the entry above.
///
/// The reference does not report another error until it has read three tokens after the last one,
/// stray or not. A stray line counts for two (the end of its own line is one, and the error
/// restarts the count), a blank line or a margin comment for one, and a line of an entry or a
/// directive for at least three. So a run of stray lines is one error on its first line, and a
/// second run after two blank or comment lines, or after a directive, is another.
///
/// A margin line that is a syntax error (`is_margin_error`) counts the same way: the reference
/// reports it only after that quiet stretch, and then stays quiet for the next two tokens.
///
/// So does any other syntax error: `restarts` are the sorted lines of the ones found elsewhere (the
/// parser's, and the scans of this module). The reference drops the rest of such a line and of its
/// entry, so what follows is counted as after a stray line.
///
/// Returns the lines to report, and the other stray lines, on which the parser's own errors
/// would repeat the report.
pub(super) fn stray_indent_errors(text: &str, restarts: &[u32]) -> StrayIndent {
    let mut out = StrayIndent::default();
    let mut open = false;
    // An entry cut off by a syntax error: the rest of it is dropped, and counts like stray lines.
    let mut broken = false;
    let mut quiet: u8 = 0;
    for EntryLine {
        number: line, kind, ..
    } in entry_lines(text)
    {
        match kind {
            LineKind::Bom => {
                // The reference discards the whole line with the error: no entry starts on it.
                open = false;
                quiet = 2;
            }
            LineKind::Blank => {
                open = false;
                quiet = quiet.saturating_sub(1);
            }
            LineKind::Indented => {
                if !open {
                    if quiet == 0 {
                        out.reported.push(line);
                    } else {
                        out.silent.push(line);
                    }
                    quiet = 2;
                } else if broken {
                    quiet = 2;
                }
            }
            LineKind::MarginError => {
                open = false;
                if quiet == 0 {
                    out.margin.push(line);
                } else {
                    out.silent.push(line);
                }
                quiet = 2;
            }
            LineKind::MarginComment => {
                open = false;
                quiet = quiet.saturating_sub(1);
            }
            LineKind::Undated => {
                open = false;
                quiet = 0;
            }
            LineKind::Header => {
                // A date, or a line that is a syntax error on its own.
                open = true;
                broken = false;
                quiet = 0;
            }
        }
        if restarts.binary_search(&line).is_ok() {
            broken = open;
            quiet = 2;
        }
    }
    out
}

/// A dated line whose flag is `txn` or one character, with no tag or link outside its strings:
/// `2026-01-02 * "x"`. The reference counts a third string on one as a mistake in the
/// transaction, not as a syntax error; after a tag or a link it is one.
pub(super) fn is_untagged_transaction_header(line: &str) -> bool {
    let mut words = line.split_whitespace();
    !code_of(line, false).contains(['#', '^'])
        && words.next().is_some_and(is_date_like)
        && words.next().is_some_and(|flag| {
            flag == "txn"
                || (flag.chars().count() == 1
                    && !flag.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()))
        })
}

/// What a line of a file is to the entry it stands in.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum LineKind {
    /// The first line, when it starts with a byte-order mark: an error of its own, and no entry.
    Bom,
    /// Only blanks, or nothing. It ends the entry.
    Blank,
    /// Starts with a blank: metadata, a posting, a tag line, or a stray line.
    Indented,
    /// A margin line the reference reports (`is_margin_error`). It ends the entry.
    MarginError,
    /// A comment at the margin. It ends the entry.
    MarginComment,
    /// `option`, `plugin`, `include`, `pushtag`... It ends the entry.
    Undated,
    /// A date, or a line that is a syntax error on its own: an entry starts.
    Header,
}

/// A line of a file that is not inside a string, with the number it has and what it is.
pub(super) struct EntryLine<'a> {
    /// 1-based.
    pub number: u32,
    /// Without its `\r` and, on the first line, its byte-order mark.
    pub body: &'a str,
    pub kind: LineKind,
}

/// The lines of a file that can start or continue an entry, in order: a line inside a string that
/// spans lines is part of the string and left out.
pub(super) fn entry_lines(text: &str) -> impl Iterator<Item = EntryLine<'_>> {
    let bom = text.starts_with('\u{feff}');
    text.split('\n')
        .enumerate()
        .scan(false, move |in_string, (index, raw)| {
            let body = raw.strip_suffix('\r').unwrap_or(raw);
            let body = if index == 0 {
                body.strip_prefix('\u{feff}').unwrap_or(body)
            } else {
                body
            };
            // With its `\r`: after a lone character it makes the line a comment.
            let margin_line = if index == 0 {
                raw.strip_prefix('\u{feff}').unwrap_or(raw)
            } else {
                raw
            };
            let inside_string = *in_string;
            *in_string = string_after_line(body, inside_string);
            if inside_string {
                return Some(None);
            }
            let Ok(number) = u32::try_from(index + 1) else {
                return None;
            };
            let kind = if index == 0 && bom {
                LineKind::Bom
            } else {
                kind_of(body, margin_line)
            };
            Some(Some(EntryLine { number, body, kind }))
        })
        .flatten()
}

/// What a line is, `margin_line` being it with its `\r`.
fn kind_of(body: &str, margin_line: &str) -> LineKind {
    if body.bytes().all(|b| matches!(b, b' ' | b'\t')) {
        LineKind::Blank
    } else if body.starts_with([' ', '\t']) {
        LineKind::Indented
    } else if is_margin_error(margin_line) {
        LineKind::MarginError
    } else if is_comment_at_margin(margin_line) {
        LineKind::MarginComment
    } else if is_undated_directive(body) {
        LineKind::Undated
    } else {
        LineKind::Header
    }
}

/// What [`stray_indent_errors`] found.
#[derive(Default)]
pub(super) struct StrayIndent {
    /// Lines the reference reports: the first of a run of stray lines.
    pub(super) reported: Vec<u32>,
    /// Margin lines it reports as errors: a lone `*#!&?%:`, or `#` and a tag.
    pub(super) margin: Vec<u32>,
    /// Stray lines and margin errors it stays quiet about.
    pub(super) silent: Vec<u32>,
}

/// Whether the line leaves a string open (a string that spans lines), given whether one was open
/// when it began. `;` starts a comment only outside a string.
fn string_open_after(line: &str, mut open: bool) -> bool {
    // Nothing can open a string on a line without a quote.
    if !open && !line.contains('"') {
        return false;
    }
    let mut escaped = false;
    // Bytes, not chars: the three characters that matter are ASCII, which never occur inside a
    // multi-byte sequence.
    for c in line.bytes() {
        if open {
            if escaped {
                escaped = false;
            } else if c == b'\\' {
                escaped = true;
            } else if c == b'"' {
                open = false;
            }
        } else if c == b'"' {
            open = true;
        } else if c == b';' {
            break;
        }
    }
    open
}

/// Whether the line leaves a string open, given whether one was open when it began. A quote in a
/// margin comment starts no string, whatever the comment begins with.
fn string_after_line(body: &str, was_in_string: bool) -> bool {
    if !was_in_string && is_comment_at_margin(body) {
        false
    } else {
        string_open_after(body, was_in_string)
    }
}

/// The lines of the options that a later line sets again: the reference lets the last one count
/// and the parser calls a repeat an error. Only the options ledgermill accepts are looked at.
fn superseded_options(text: &str) -> HashSet<usize> {
    let mut last: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut all: Vec<(usize, String)> = Vec::new();
    let mut in_string = false;
    for (index, raw) in text.split('\n').enumerate() {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let raw = if index == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let was_in_string = in_string;
        in_string = string_after_line(raw, was_in_string);
        if !was_in_string
            && starts_with_keyword(raw, "option")
            && let Some(name) = option_name(raw)
            && HARMLESS_OPTIONS.contains(&name.as_str())
        {
            last.insert(name.clone(), index);
            all.push((index, name));
        }
    }
    all.into_iter()
        .filter(|(index, name)| last.get(name) != Some(index))
        .map(|(index, _)| index)
        .collect()
}

/// Rewrite flags, costs and escaped root names into forms the parser reads, keeping line numbers.
pub(super) fn normalize(text: &str, scan: &Prescan<'_>) -> Normalized {
    let mut includes = scan.includes.iter().peekable();
    let mut rewrites = scan.roots.rewrites.iter().peekable();
    let mut out = String::with_capacity(text.len() + 16);
    let mut expressions = Expressions::default();
    let mut negative_tolerance = HashSet::new();
    let superseded = superseded_options(text);
    let mut in_string = false;
    for (index, raw) in text.split_inclusive('\n').enumerate() {
        let (body, end) = match raw.strip_suffix('\n') {
            Some(body) => match body.strip_suffix('\r') {
                Some(body) => (body, "\r\n"),
                None => (body, "\n"),
            },
            // Beancount accepts a final bare CR, but the parser rejects it. Do not add a
            // newline: an incomplete directive at EOF is reported on its own line.
            None => (raw.strip_suffix('\r').unwrap_or(raw), ""),
        };
        let (bom, body) = if index == 0 {
            match body.strip_prefix('\u{feff}') {
                Some(rest) => ("\u{feff}", rest),
                None => ("", body),
            }
        } else {
            ("", body)
        };
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if let Some((_, option)) = rewrites.next_if(|(line, _)| *line == number) {
            out.push_str(bom);
            out.push_str(option);
            out.push_str(end);
            continue;
        }
        if includes
            .peek()
            .is_some_and(|i| (i.line..=i.last_line).contains(&number))
        {
            includes.next_if(|i| i.last_line == number);
            out.push_str(bom);
            out.push(';');
            out.push_str(end);
            continue;
        }
        // A comment line (or a superseded option or an accepted single-line plugin) becomes
        // an empty `;` comment: the parser skips the reference's other comments only in some
        // places, would read an `include` in one, and ends a `;` comment at a lone `\r`.
        let was_in_string = in_string;
        // With its `\r`: after a lone character it makes the line a comment.
        let margin_line = raw.strip_suffix('\n').unwrap_or(raw);
        let margin_line = margin_line.strip_prefix(bom).unwrap_or(margin_line);
        let accepted_plugin = !was_in_string
            && starts_with_keyword(body, "plugin")
            && matches!(
                plugin_line(body),
                PluginLine::Named { module, config: false } if plugins::named(module).is_some()
            );
        if !was_in_string
            && (is_comment_at_margin(margin_line) || superseded.contains(&index) || accepted_plugin)
        {
            out.push_str(bom);
            out.push(';');
            out.push_str(end);
            continue;
        }
        in_string = string_after_line(body, was_in_string);
        // The tags and links of such a line are read from the text (`tag_lines`); the parser reads
        // one per line, and a repeat it would call an error. It is decided before the arithmetic
        // pass: a `/` in a name is no division.
        if !was_in_string && super::tag_lines::labels_of(body).is_some() {
            out.push_str(bom);
            out.push_str("  ;");
            out.push_str(body);
            out.push_str(end);
            continue;
        }
        let at = if was_in_string {
            None
        } else if body.starts_with([' ', '\t']) {
            posting_flag_at(body)
        } else {
            header_flag_at(body)
        };
        // Borrowed until a rewrite changes the line.
        let mut line: Cow<str> = match at.and_then(|i| Some((body.get(..i)?, body.get(i..)?))) {
            Some((before, after)) => Cow::Owned(format!("{before}'{after}")),
            None => Cow::Borrowed(body),
        };
        let indented = line.starts_with([' ', '\t']);
        // Arithmetic is cut out first: what is left is plain numbers.
        if Expressions::wants(&line) {
            let replaced = if indented || (!was_in_string && is_amount_header(&line)) {
                expressions.line(number, &line, was_in_string, |left| {
                    operator_left(left, indented)
                })
            } else if !was_in_string && is_custom_header(&line) {
                Some(expr::blank_operators(&line, was_in_string))
            } else {
                None
            };
            if let Some(replaced) = replaced {
                line = Cow::Owned(replaced);
            }
        }
        if indented && line.contains('{') {
            line = Cow::Owned(braces_tidied(&line, was_in_string));
        }
        if indented && line.contains("{{") {
            line = Cow::Owned(single_braces(&line, was_in_string));
        }
        if line.contains('.')
            && let Cow::Owned(dropped) = trailing_dots_dropped(&line, was_in_string)
        {
            line = Cow::Owned(dropped);
        }
        if !was_in_string
            && !indented
            && let Some(blanked) = repeated_labels_blanked(&line)
        {
            line = Cow::Owned(blanked);
        }
        if !was_in_string && let Some(at) = negative_tolerance_at(&line) {
            line.to_mut().replace_range(at..=at, " ");
            negative_tolerance.insert(number);
        }
        out.push_str(bom);
        out.push_str(&line);
        out.push_str(end);
    }
    Normalized {
        text: out,
        expressions,
        negative_tolerance,
    }
}

/// The text the parser reads, and what was cut out of it before.
pub(super) struct Normalized {
    pub text: String,
    pub expressions: Expressions,
    /// The `balance` lines whose tolerance had a minus sign (`500 ~ -0.5 EUR`), which was dropped
    /// from the text: the parser does not read it. A tolerance that was an expression has its
    /// sign in its value and is not listed.
    pub negative_tolerance: HashSet<u32>,
}

/// Whether the code left of a line, with its arithmetic and strings blanked, still has an
/// operator or a parenthesis that no number owns. A posting's flag `*` (also straight before the
/// account) and the merge mark of a
/// cost (`{*}`, `, *}`) are not operators.
fn operator_left(code: &str, indented: bool) -> bool {
    let code = merge_marker_removed(code);
    let code = match code.trim_start().strip_prefix('*') {
        Some(rest)
            if indented
                && (rest.starts_with([' ', '\t'])
                    || rest.starts_with(|c: char| c.is_uppercase())) =>
        {
            rest.to_string()
        }
        _ => code,
    };
    let bytes = code.as_bytes();
    bytes.iter().enumerate().any(|(i, &b)| match b {
        b'(' | b')' | b'*' => true,
        b'/' => !expr::starts_slashed_currency(bytes, i),
        _ => false,
    })
}

/// A `custom` directive: its values are never used, and each may be an expression.
fn is_custom_header(line: &str) -> bool {
    !line.starts_with([' ', '\t']) && line.split_whitespace().nth(1) == Some("custom")
}
