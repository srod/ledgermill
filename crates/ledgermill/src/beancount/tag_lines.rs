//! Tags and links on an indented line of their own under a directive (spec/beancount/indented-tags.md).
//!
//! The parser reads one tag or link per line, and objects to a repeat, so the text pass turns
//! every such line into a comment and this scan reads them instead: it follows the entries of a
//! file as `text::stray_indent_errors` does, and says what each tag line comes to.

use foldhash::HashMap;

use super::text::{
    is_comment_at_margin, is_date_like, is_label_char, is_margin_error, is_undated_directive,
    string_after_line,
};

/// The tags and links of an indented line that holds nothing else, each with its `#` or `^`.
/// A comment after them is no part of the line. A token is cut at every inner `#` or `^`
/// (`#a#b` is two tags); an empty name anywhere (`#a#`, `^#a`) makes it no tag line.
pub(super) fn labels_of(line: &str) -> Option<Vec<&str>> {
    if !line.starts_with([' ', '\t']) || !line.trim_start().starts_with(['#', '^']) {
        return None;
    }
    let code = line.split(';').next().unwrap_or("");
    let mut labels = Vec::new();
    for token in code.split_whitespace() {
        let mut start = 0;
        for (at, c) in token.char_indices().skip(1) {
            if matches!(c, '#' | '^') {
                labels.push(token.get(start..at)?);
                start = at;
            }
        }
        labels.push(token.get(start..)?);
    }
    labels.iter().all(|label| is_label(label)).then_some(labels)
}

/// A `#tag` or `^link`: the characters the parser allows in a name.
fn is_label(label: &str) -> bool {
    label
        .strip_prefix(['#', '^'])
        .is_some_and(|name| !name.is_empty() && name.chars().all(is_label_char))
}

/// Whether an indented line of an entry is a posting (and not metadata, a tag line or a comment).
pub(super) fn is_posting_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    line.starts_with([' ', '\t'])
        && !trimmed.starts_with([';', '#', '^'])
        && trimmed
            .split_whitespace()
            .next()
            .is_some_and(|first| !first.ends_with(':'))
}

/// A tag line that is an error. The reference stays quiet about it when it has already dropped
/// the entry for a syntax error, so `first..=last` are the lines of the entry to look in.
#[derive(Debug)]
pub(super) struct Misplaced {
    /// The line the error is reported on.
    pub line: u32,
    pub first: u32,
    pub last: u32,
}

/// What the tag lines of a file come to.
#[derive(Default)]
pub(super) struct TagLines {
    /// For the header line of a transaction, the tags and links (with their `#` and `^`) of the
    /// lines that stand before its first posting.
    pub joined: HashMap<u32, Vec<String>>,
    /// Lines after the first posting: an error on the header, one per line; the transaction is
    /// kept without them.
    pub late: Vec<Misplaced>,
    /// The first tag line under a directive that takes none: a syntax error on that line.
    pub under_directive: Vec<Misplaced>,
}

/// What the header of an entry makes of the tag lines under it.
#[derive(Clone, Copy, PartialEq)]
enum Header {
    Transaction,
    Directive,
    /// Not a dated line: whatever is wrong with it is reported elsewhere.
    Unknown,
}

/// The directives with a keyword after the date.
const KEYWORDS: [&str; 11] = [
    "open",
    "close",
    "commodity",
    "price",
    "balance",
    "pad",
    "note",
    "document",
    "event",
    "query",
    "custom",
];

fn header_of(body: &str) -> Header {
    let mut words = body.split_whitespace();
    match (words.next(), words.next()) {
        (Some(date), Some(keyword)) if is_date_like(date) => {
            if KEYWORDS.contains(&keyword) {
                Header::Directive
            } else {
                Header::Transaction
            }
        }
        _ => Header::Unknown,
    }
}

/// The entry being read: where it starts, what it is, and what has been seen in it.
struct Entry {
    header_line: u32,
    kind: Header,
    last: u32,
    posting: bool,
    misplaced: bool,
    /// Where this entry's late lines start in `TagLines::late`.
    late_from: usize,
}

/// Read the tag lines of a file. An indented line that follows no entry directly (a stray line)
/// is not looked at: it is an error of its own (`text::stray_indent_errors`).
pub(super) fn scan(text: &str) -> TagLines {
    let mut out = TagLines::default();
    let mut in_string = false;
    let mut entry: Option<Entry> = None;
    for (index, raw) in text.split('\n').enumerate() {
        let body = raw.strip_suffix('\r').unwrap_or(raw);
        let body = if index == 0 {
            body.strip_prefix('\u{feff}').unwrap_or(body)
        } else {
            body
        };
        let margin_line = if index == 0 {
            raw.strip_prefix('\u{feff}').unwrap_or(raw)
        } else {
            raw
        };
        let inside_string = in_string;
        in_string = string_after_line(body, inside_string);
        if inside_string {
            continue;
        }
        let Ok(line) = u32::try_from(index + 1) else {
            break;
        };
        let blank = body.bytes().all(|b| matches!(b, b' ' | b'\t'));
        if (index == 0 && text.starts_with('\u{feff}'))
            || blank
            || is_margin_error(margin_line)
            || is_comment_at_margin(margin_line)
            || is_undated_directive(body)
        {
            close(&mut out, entry.take());
        } else if body.starts_with([' ', '\t']) {
            if let Some(entry) = &mut entry {
                entry.last = line;
                visit(&mut out, entry, line, body);
            }
        } else {
            close(&mut out, entry.take());
            entry = Some(Entry {
                header_line: line,
                kind: header_of(body),
                last: line,
                posting: false,
                misplaced: false,
                late_from: out.late.len(),
            });
        }
    }
    close(&mut out, entry);
    out
}

/// One indented line of an entry.
fn visit(out: &mut TagLines, entry: &mut Entry, line: u32, body: &str) {
    let Some(labels) = labels_of(body) else {
        entry.posting |= is_posting_line(body);
        return;
    };
    match entry.kind {
        Header::Transaction if entry.posting => out.late.push(Misplaced {
            line: entry.header_line,
            first: entry.header_line,
            last: line,
        }),
        Header::Transaction => out
            .joined
            .entry(entry.header_line)
            .or_default()
            .extend(labels.into_iter().map(str::to_string)),
        Header::Directive if !entry.misplaced => {
            entry.misplaced = true;
            out.under_directive.push(Misplaced {
                line,
                first: entry.header_line,
                last: line,
            });
        }
        Header::Directive | Header::Unknown => {}
    }
}

/// The entry ends: its late lines now know how far it reaches.
fn close(out: &mut TagLines, entry: Option<Entry>) {
    if let Some(entry) = entry {
        for late in out.late.iter_mut().skip(entry.late_from) {
            late.last = entry.last;
        }
    }
}
