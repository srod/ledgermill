//! A journal cut into what the reader takes next. The two things that keep a line from being read
//! as a directive, a `comment` block and an `alias` with no `=`, are decided here and nowhere
//! else, so the include graph and the parser cannot disagree on which `include` lines exist.

use crate::chars::{is_blank, trim_blank};

/// What comes next in a journal. `line` numbers start at 1.
pub(crate) enum Item<'a> {
    /// A line for the parser, without its carriage return.
    Line { line: u32, text: &'a str },
    /// `include PATH` or `!include PATH`; `rest` is what follows the word.
    Include { line: u32, rest: &'a str },
    /// A `comment` line: the block it opens is skipped.
    CommentBlock,
    /// Text after `end comment`.
    EndCommentJunk { line: u32 },
    /// An `alias` with no `=` on its line, ended by the first later `=`. `None` when what it
    /// names cannot be an account.
    PlainAlias(Option<(String, String)>),
    /// An `alias` with no `=` anywhere after it; `line` is the last one of the file.
    UnclosedAlias { line: u32 },
    /// The file ends inside a line of only blanks. Nothing follows.
    Cut { line: u32 },
}

/// The items of one file, in order.
pub(crate) struct Lines<'a> {
    lines: Vec<&'a str>,
    /// Index of the first line not yet read.
    next: usize,
    in_comment: bool,
}

/// A column-0 line split at its first blank.
pub(crate) fn split_directive(line: &str) -> (&str, &str) {
    match line.find(is_blank) {
        Some(i) => line.split_at(i),
        None => (line, ""),
    }
}

fn number(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

impl<'a> Lines<'a> {
    pub(crate) fn new(content: &'a str) -> Self {
        let text = content.strip_prefix('\u{feff}').unwrap_or(content);
        Self {
            lines: text.split('\n').collect(),
            next: 0,
            in_comment: false,
        }
    }

    /// `alias OLD` with no `=`: the lines up to the first `=` belong to it.
    fn plain_alias(&mut self, rest: &str) -> Option<Item<'a>> {
        let text = rest.trim_start_matches([' ', '\t']);
        if rest.is_empty() || text.starts_with(['=', '/']) || text.contains('=') {
            return None;
        }
        let mut old = text.to_string();
        while let Some(later) = self.lines.get(self.next) {
            self.next += 1;
            old.push('\n');
            if let Some((before, new)) = later.split_once('=') {
                old.push_str(before);
                // Nothing with a line break in it can name an account.
                let old = old.trim_end_matches(is_blank);
                let alias = (!old.is_empty() && !old.contains('\n'))
                    .then(|| (old.to_string(), trim_blank(new).to_string()));
                return Some(Item::PlainAlias(alias));
            }
            old.push_str(later);
        }
        Some(Item::UnclosedAlias {
            line: number(self.lines.len()),
        })
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = Item<'a>;

    fn next(&mut self) -> Option<Item<'a>> {
        while let Some(&raw) = self.lines.get(self.next) {
            self.next += 1;
            let line = number(self.next);
            let text = raw.strip_suffix('\r').unwrap_or(raw);
            // The reference tool fails on a final line of only blanks that has no newline after it.
            if self.next == self.lines.len()
                && !raw.is_empty()
                && text.chars().all(|c| c == ' ' || c == '\t')
            {
                return Some(Item::Cut { line });
            }
            if self.in_comment {
                if let Some(after) = text.strip_prefix("end comment") {
                    self.in_comment = false;
                    if !trim_blank(after).is_empty() {
                        return Some(Item::EndCommentJunk { line });
                    }
                }
                continue;
            }
            // A directive starts at column 0; most lines are postings, and are not looked into.
            // A carriage return inside a line is the parser's to refuse.
            if !text.starts_with([' ', '\t']) && !text.contains('\r') {
                let (word, rest) = split_directive(text);
                match word {
                    "comment" if trim_blank(rest).is_empty() => {
                        self.in_comment = true;
                        return Some(Item::CommentBlock);
                    }
                    "include" | "!include" => return Some(Item::Include { line, rest }),
                    "alias" => {
                        if let Some(item) = self.plain_alias(rest) {
                            return Some(item);
                        }
                    }
                    _ => {}
                }
            }
            return Some(Item::Line { line, text });
        }
        None
    }
}
