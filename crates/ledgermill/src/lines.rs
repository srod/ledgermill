//! A journal cut into what the reader takes next. The two things that keep a line from being read
//! as a directive, a `comment` block and an `alias` with no `=`, are decided here and nowhere
//! else, so the include graph and the parser cannot disagree on which `include` lines exist.

use crate::chars::{is_blank, is_blank_line, trim_blank};

/// What comes next in a journal. `line` numbers start at 1.
pub(crate) enum Item<'a> {
    /// A line for the parser, without the carriage return of its line end.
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
    /// `line` is the last one and no newline follows it, where the reference tool may refuse
    /// that. Nothing follows. `text` keeps its carriage return, and is `None` for a line of a
    /// `comment` block, which is always refused. Only the parser can judge any other line: a
    /// directive's open block takes a line of blanks, and a line with text on it comes first
    /// as [`Item::Line`].
    Cut { line: u32, text: Option<&'a str> },
}

/// The items of one file, in order.
pub(crate) struct Lines<'a> {
    lines: Vec<&'a str>,
    /// Index of the first line not yet read.
    next: usize,
    in_comment: bool,
    /// The [`Item::Cut`] that follows the last [`Item::Line`].
    cut: Option<Item<'a>>,
}

/// A column-0 line split at its first blank.
pub(crate) fn split_directive(line: &str) -> (&str, &str) {
    match line.find(is_blank) {
        Some(i) => line.split_at(i),
        None => (line, ""),
    }
}

/// Whether a carriage return sits inside `line`, a [`Item::Line`] of `content`. One that ends
/// the file is not inside it: no newline follows, so it was left on the line.
pub(crate) fn has_stray_return(content: &str, line: &str) -> bool {
    let ends_the_file =
        || line.as_bytes().as_ptr_range().end == content.as_bytes().as_ptr_range().end;
    match line.split_once('\r') {
        None => false,
        Some((_, after)) => !(after.is_empty() && ends_the_file()),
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
            cut: None,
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
            let unended = self.next == self.lines.len() && !raw.is_empty();
            if unended && is_blank_line(text) {
                let text = Some(raw);
                return Some(Item::Cut { line, text });
            }
            if self.in_comment {
                if let Some(after) = text.strip_prefix("end comment") {
                    self.in_comment = false;
                    if !trim_blank(after).is_empty() {
                        return Some(Item::EndCommentJunk { line });
                    }
                }
                if unended {
                    return Some(Item::Cut { line, text: None });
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
                        return Some(if unended {
                            Item::Cut { line, text: None }
                        } else {
                            Item::CommentBlock
                        });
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
            if unended {
                // A carriage return with no newline after it is not a line end: the parser
                // gets it, and reads it as part of a commodity symbol it touches.
                let text = Some(raw);
                self.cut = Some(Item::Cut { line, text });
                return Some(Item::Line { line, text: raw });
            }
            return Some(Item::Line { line, text });
        }
        self.cut.take()
    }
}
