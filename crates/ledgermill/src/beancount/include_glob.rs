//! Beancount wildcard matching over virtual path components (spec/includes.md).

use crate::alias::charge;
use crate::problem::{Parsed, Unsupported};
use std::ops::RangeInclusive;

pub(super) enum Component<'a> {
    Literal(&'a str),
    Wild {
        dot: bool,
        atoms: Vec<Atom>,
    },
    /// A whole `**/`, never a final component.
    Directories,
}

pub(super) enum Atom {
    Char(char),
    Any,
    Star,
    Class {
        negated: bool,
        ranges: Vec<RangeInclusive<char>>,
    },
}

impl Component<'_> {
    pub(super) fn read(part: &str, directory: bool) -> Component<'_> {
        if directory && part == "**" {
            return Component::Directories;
        }
        if !part.contains(['*', '?', '[']) {
            return Component::Literal(part);
        }
        let last_close = part.rfind(']');
        let mut chars = part.chars();
        let mut atoms = Vec::new();
        let mut wild = false;
        while let Some(c) = chars.next() {
            let atom = match c {
                '*' if matches!(atoms.last(), Some(Atom::Star)) => continue,
                '*' => Atom::Star,
                '?' => Atom::Any,
                '[' if last_close.is_some_and(|end| end >= part.len() - chars.as_str().len()) => {
                    match class(chars.as_str()) {
                        Some((class, rest)) => {
                            chars = rest.chars();
                            class
                        }
                        None => Atom::Char(c),
                    }
                }
                _ => Atom::Char(c),
            };
            wild |= !matches!(atom, Atom::Char(_));
            atoms.push(atom);
        }
        if wild {
            Component::Wild {
                dot: part.starts_with('.'),
                atoms,
            }
        } else {
            Component::Literal(part)
        }
    }
}

fn class(after_open: &str) -> Option<(Atom, &str)> {
    let (negated, body) = match after_open.strip_prefix('!') {
        Some(body) => (true, body),
        None => (false, after_open),
    };
    // A `]` at the start is a class member, not the closing bracket.
    let skip = usize::from(body.starts_with(']'));
    let end = body.get(skip..)?.find(']')? + skip;
    let mut chars = body.get(..end)?.chars().peekable();
    let mut ranges = Vec::new();
    while let Some(start) = chars.next() {
        let end = if chars.peek() == Some(&'-') && chars.clone().nth(1).is_some() {
            chars.next();
            chars.next().unwrap_or(start)
        } else {
            start
        };
        ranges.push(start..=end);
    }
    Some((Atom::Class { negated, ranges }, body.get(end + 1..)?))
}

fn name_matches(atoms: &[Atom], name: &str, budget: &mut usize) -> Parsed<bool> {
    let chars: Vec<_> = name.chars().collect();
    let (mut token, mut at) = (0, 0);
    let mut star = None;
    loop {
        charge(budget, 1, Unsupported::INCLUDE_LIMIT)?;
        match (atoms.get(token), chars.get(at)) {
            (None, None) => return Ok(true),
            (Some(Atom::Star), _) => {
                token += 1;
                star = Some((token, at));
                continue;
            }
            (Some(atom), Some(c)) => {
                let same = match atom {
                    Atom::Char(value) => value == c,
                    Atom::Any => true,
                    Atom::Class { negated, ranges } => {
                        charge(budget, ranges.len(), Unsupported::INCLUDE_LIMIT)?;
                        ranges.iter().any(|range| range.contains(c)) != *negated
                    }
                    Atom::Star => false,
                };
                if same {
                    token += 1;
                    at += 1;
                    continue;
                }
            }
            _ => {}
        }
        let Some((after_star, consumed)) = star else {
            return Ok(false);
        };
        if consumed == chars.len() {
            return Ok(false);
        }
        token = after_star;
        at = consumed + 1;
        star = Some((token, at));
    }
}

pub(super) fn matches(pattern: &[Component<'_>], path: &str, budget: &mut usize) -> Parsed<bool> {
    if path.is_empty() || path.starts_with('/') {
        return Ok(false);
    }
    let parts: Vec<_> = path.split('/').collect();
    // Each cell says whether the pattern so far consumed that many components. Walk forward
    // for `**/`, which can keep consuming; backward otherwise to keep the previous row intact.
    let mut matched = vec![false; parts.len() + 1];
    matched[0] = true;
    for component in pattern {
        charge(budget, parts.len(), Unsupported::INCLUDE_LIMIT)?;
        if matches!(component, Component::Directories) {
            for (at, part) in parts.iter().enumerate() {
                if matched[at] && !part.starts_with('.') {
                    matched[at + 1] = true;
                }
            }
            continue;
        }
        for (at, part) in parts.iter().enumerate().rev() {
            matched[at + 1] = matched[at]
                && match component {
                    Component::Literal(name) => {
                        charge(
                            budget,
                            name.len().min(part.len()),
                            Unsupported::INCLUDE_LIMIT,
                        )?;
                        name == part
                    }
                    Component::Wild { dot, atoms } => {
                        if part.starts_with('.') && !dot {
                            false
                        } else {
                            charge(budget, part.len(), Unsupported::INCLUDE_LIMIT)?;
                            name_matches(atoms, part, budget)?
                        }
                    }
                    Component::Directories => false,
                };
        }
        matched[0] = false;
        if !matched.contains(&true) {
            return Ok(false);
        }
    }
    Ok(matched[parts.len()])
}
