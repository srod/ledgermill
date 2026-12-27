//! The wildcards of an hledger `include` target (spec/includes.md, "hledger wildcards"): what a
//! pattern may be, and whether it matches a path. The matcher never goes back further than the
//! last star of each kind, and every step is charged to a budget, so no pattern takes more than
//! its share of work.

use crate::alias::charge;
use crate::problem::{Parsed, Problem, Unsupported, invalid};

/// One thing to match within a component.
#[derive(Debug)]
enum Token {
    Char(char),
    /// `?`
    Any,
    /// `*`
    Star,
    /// `[..]`: inclusive ranges, a single character being a range of one.
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
    },
}

/// One component of a path pattern that holds a wildcard, or follows one that does.
#[derive(Debug)]
pub(crate) enum Segment<'a> {
    /// `**/`: any number of directories.
    AnyDirs,
    Name(Name),
    Literal(&'a str),
}

/// The pattern of one component.
#[derive(Debug)]
pub(crate) struct Name(Vec<Token>);

/// A component of a target as written.
pub(crate) enum Component<'a> {
    /// Nothing in it is a wildcard.
    Literal(&'a str),
    /// One segment, or two for `**.EXT`.
    Wild(Vec<Segment<'a>>),
}

/// The components of `target`. An error that the reference tool would also report wins over a
/// form that is only refused here.
pub(crate) fn parse(target: &str) -> Parsed<Vec<Component<'_>>> {
    let mut parser = Parser {
        rest: target,
        tokens: Vec::new(),
        refused: false,
    };
    let mut components = Vec::new();
    let mut written = target;
    loop {
        let end = parser.component()?;
        let text = match end {
            Some(after) => &written[..written.len() - after.len() - 1],
            None => written,
        };
        components.push(parser.finish(text, end.is_none()));
        match end {
            Some(after) => written = after,
            None => break,
        }
    }
    if parser.refused {
        return Err(Problem::Unsupported(Unsupported::IncludePattern));
    }
    Ok(components)
}

/// Whether `text` holds anything that makes a target a pattern.
pub(crate) fn is_pattern(text: &str) -> bool {
    text.contains(['*', '?', '[', '<'])
}

struct Parser<'a> {
    rest: &'a str,
    /// Of the component being read.
    tokens: Vec<Token>,
    /// A form that is refused was met.
    refused: bool,
}

impl<'a> Parser<'a> {
    fn bump(&mut self) -> Option<char> {
        let mut chars = self.rest.chars();
        let c = chars.next();
        self.rest = chars.as_str();
        c
    }

    fn eat(&mut self, c: char) -> bool {
        match self.rest.strip_prefix(c) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Reads tokens up to the next `/` outside brackets; returns what follows it.
    fn component(&mut self) -> Parsed<Option<&'a str>> {
        while let Some(c) = self.bump() {
            let token = match c {
                '/' => return Ok(Some(self.rest)),
                '?' => Token::Any,
                '*' => {
                    if self.rest.starts_with("**") {
                        return invalid("A pattern cannot hold three stars in a row.");
                    }
                    Token::Star
                }
                '[' => self.class()?,
                '<' => self.number_range()?,
                _ => Token::Char(c),
            };
            self.tokens.push(token);
        }
        Ok(None)
    }

    /// What follows `[`. A `]` right at the start is a character of the class.
    fn class(&mut self) -> Parsed<Token> {
        let negated = self.eat('!') || self.eat('^');
        // hledger reads `[!-a]` as a range from `!`.
        if negated && self.rest.starts_with('-') {
            self.refused = true;
        }
        let mut ranges = Vec::new();
        let mut range = false;
        loop {
            let Some(from) = self.bump() else {
                return invalid("A `[` in a pattern is not closed.");
            };
            if from == ']' && !ranges.is_empty() {
                break;
            }
            match from {
                // No class matches across directories, and hledger's reading of one that names
                // `/` is not settled.
                '/' => self.refused = true,
                // `[:digit:]` and the like name character classes.
                '[' if self.rest.starts_with(':') => {
                    let after = &self.rest[1..];
                    let tail = after.trim_start_matches(|c: char| c.is_ascii_alphabetic());
                    if tail.starts_with(":]") {
                        if !POSIX_CLASSES.contains(&&after[..after.len() - tail.len()]) {
                            return invalid("A pattern names an unknown character class.");
                        }
                        self.refused = true;
                    }
                }
                _ => {}
            }
            let mut to = from;
            if let Some(after) = self.rest.strip_prefix('-')
                && let Some(end) = after.chars().next()
                && end != ']'
            {
                self.rest = &after[end.len_utf8()..];
                to = end;
                range = true;
                if end == '/' {
                    self.refused = true;
                }
            }
            ranges.push((from, to));
        }
        let first = ranges.first().copied();
        if !negated && !range && ranges.iter().all(|&r| Some(r) == first) {
            self.refused = true;
        }
        Ok(Token::Class { negated, ranges })
    }

    /// What follows `<`: a numeric range `<n-m>`, which is refused, or nothing hledger accepts.
    fn number_range(&mut self) -> Parsed<Token> {
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        match self.rest.split_once('>') {
            Some((inside, after))
                if inside
                    .split_once('-')
                    .is_some_and(|(low, high)| digits(low) && digits(high)) =>
            {
                self.rest = after;
                self.refused = true;
                Ok(Token::Any)
            }
            _ => invalid("A `<` in a pattern does not open a numeric range."),
        }
    }

    /// The component just read, written as `text`.
    fn finish(&mut self, text: &'a str, last: bool) -> Component<'a> {
        let mut tokens = std::mem::take(&mut self.tokens);
        if !is_pattern(text) {
            return Component::Literal(text);
        }
        let mut segments = Vec::new();
        let stars = tokens
            .windows(2)
            .any(|w| matches!(w, [Token::Star, Token::Star]));
        if stars {
            let leading = matches!(tokens.as_slice(), [Token::Star, Token::Star, ..]);
            if leading && tokens.len() == 2 && !last {
                return Component::Wild(vec![Segment::AnyDirs]);
            }
            // `**.EXT` is `**/*.EXT`.
            let extension = last
                && leading
                && matches!(tokens.get(2), Some(Token::Char('.')))
                && tokens.len() > 3
                && !tokens[2..]
                    .windows(2)
                    .any(|w| matches!(w, [Token::Star, Token::Star]));
            if extension {
                segments.push(Segment::AnyDirs);
                tokens.remove(0);
            } else {
                self.refused = true;
            }
        }
        segments.push(Segment::Name(Name(tokens)));
        Component::Wild(segments)
    }
}

const POSIX_CLASSES: [&str; 14] = [
    "alnum", "alpha", "ascii", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
    "space", "upper", "word", "xdigit",
];

impl Name {
    /// Whether the whole of `name` matches. A leading dot is matched only by a written dot.
    fn matches(&self, name: &str, budget: &mut usize) -> Parsed<bool> {
        let tokens = self.0.as_slice();
        if name.starts_with('.') && !matches!(tokens.first(), Some(Token::Char('.'))) {
            return Ok(false);
        }
        let (mut next, mut rest) = (0, name);
        // The token after the last star, and what the star has not taken yet.
        let mut star: Option<(usize, &str)> = None;
        loop {
            let token = tokens.get(next);
            let cost = match token {
                Some(Token::Class { ranges, .. }) => ranges.len(),
                _ => 1,
            };
            charge(budget, cost, Unsupported::IncludeLimit)?;
            let mut chars = rest.chars();
            match (token, chars.next()) {
                (Some(Token::Star), _) => {
                    next += 1;
                    star = Some((next, rest));
                    continue;
                }
                (Some(token), Some(c)) if token.matches(c) => {
                    next += 1;
                    rest = chars.as_str();
                    continue;
                }
                (None, None) => return Ok(true),
                _ => {}
            }
            let Some((after, left)) = star else {
                return Ok(false);
            };
            let mut chars = left.chars();
            if chars.next().is_none() {
                return Ok(false);
            }
            rest = chars.as_str();
            star = Some((after, rest));
            next = after;
        }
    }
}

impl Token {
    /// Whether this matches the one character `c`; a star is the matcher's to handle.
    fn matches(&self, c: char) -> bool {
        match self {
            Token::Char(wanted) => *wanted == c,
            Token::Any => true,
            Token::Star => false,
            Token::Class { negated, ranges } => {
                ranges.iter().any(|&(from, to)| (from..=to).contains(&c)) != *negated
            }
        }
    }
}

/// Whether the components of `path` match `segments`.
pub(crate) fn matches(segments: &[Segment], path: &str, budget: &mut usize) -> Parsed<bool> {
    let mut next = 0;
    let mut names = path.split('/');
    // The segment after the last `**/`, and the names it has not taken yet.
    let mut any: Option<(usize, std::str::Split<char>)> = None;
    loop {
        charge(budget, 1, Unsupported::IncludeLimit)?;
        if let Some(Segment::AnyDirs) = segments.get(next) {
            next += 1;
            any = Some((next, names.clone()));
            continue;
        }
        let mut after = names.clone();
        let Some(name) = after.next() else {
            return Ok(next == segments.len());
        };
        // Finding where a component ends is work too, done again after going back.
        charge(budget, name.len(), Unsupported::IncludeLimit)?;
        let matched = match segments.get(next) {
            Some(Segment::Name(pattern)) => pattern.matches(name, budget)?,
            Some(Segment::Literal(wanted)) => *wanted == name,
            Some(Segment::AnyDirs) | None => false,
        };
        if matched {
            next += 1;
            names = after;
            continue;
        }
        let Some((resume, left)) = &mut any else {
            return Ok(false);
        };
        match left.next() {
            Some(skipped) if !skipped.starts_with('.') => {
                charge(budget, skipped.len(), Unsupported::IncludeLimit)?;
                next = *resume;
                names = left.clone();
            }
            _ => return Ok(false),
        }
    }
}
