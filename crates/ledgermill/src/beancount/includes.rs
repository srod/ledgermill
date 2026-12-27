//! Resolve Beancount includes against the Beancount part of the supplied manifest.

use super::text::{Prescan, string_at};
use crate::diagnostic::Diagnostic;
use crate::include::{Failure, climb, directory, names_directory, normalise};
use crate::model::{Finding, SourceFile};
use foldhash::HashMap;
use std::borrow::Cow;

pub(super) struct Directive<'a> {
    pub line: u32,
    written: &'a str,
    path: Cow<'a, str>,
}

impl<'a> Directive<'a> {
    pub(super) fn read(line: u32, rest: &'a str) -> Option<Self> {
        let (written, after) = string_at(rest.trim_start_matches([' ', '\t']).strip_prefix('"')?)?;
        if !super::text::nothing_more(after) {
            return None;
        }
        let path = if written.contains('\\') {
            let mut decoded = String::with_capacity(written.len());
            let mut chars = written.chars();
            while let Some(c) = chars.next() {
                decoded.push(if c == '\\' {
                    match chars.next()? {
                        't' => '\t',
                        'n' => '\n',
                        'r' => '\r',
                        escaped => escaped,
                    }
                } else {
                    c
                });
            }
            Cow::Owned(decoded)
        } else {
            Cow::Borrowed(written)
        };
        Some(Self {
            line,
            written,
            path,
        })
    }

    fn failure(&self, file: &SourceFile, failure: Failure) -> Finding {
        let path = || self.written.to_string();
        let diagnostic = match failure {
            Failure::OutsideSet => Diagnostic::IncludeOutsideSet { path: path() },
            Failure::NotFound => Diagnostic::IncludeNotFound { path: path() },
            Failure::Problem(problem) => Diagnostic::from_problem(problem, None),
        };
        diagnostic.at(&file.name, self.line, None)
    }
}

fn resolve(
    own: &str,
    path: &str,
    paths: &HashMap<&str, usize>,
    from: usize,
) -> Result<usize, Failure> {
    if path.starts_with(['/', '~']) {
        return Err(Failure::OutsideSet);
    }
    let mut parts = directory(own);
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => climb(&mut parts)?,
            name => parts.push(name),
        }
    }
    if names_directory(path) {
        return Err(Failure::NotFound);
    }
    let mut full = parts.join("/");
    if own.starts_with('/') {
        full.insert(0, '/');
    }
    if full == own {
        return Ok(from);
    }
    paths.get(full.as_str()).copied().ok_or(Failure::NotFound)
}

struct Edge<'a> {
    to: usize,
    directive: &'a Directive<'a>,
}

pub(super) struct Rejected {
    pub root: Option<usize>,
    pub findings: Vec<Finding>,
}

/// The discovery order for booking and checking, not the presentation order. With several starts,
/// the later starts behave like includes appended to the first start.
pub(super) fn discovery_order(
    files: &[&SourceFile],
    scans: &[Prescan<'_>],
) -> Result<Vec<usize>, Rejected> {
    let names: Vec<_> = files.iter().map(|file| normalise(&file.name)).collect();
    let mut paths = HashMap::default();
    for (index, name) in names.iter().enumerate() {
        paths.entry(name.as_str()).or_insert(index);
    }
    let mut findings = Vec::new();
    let mut edges = Vec::with_capacity(files.len());
    let mut incoming = vec![false; files.len()];
    for (from, scan) in scans.iter().enumerate() {
        let mut children = Vec::new();
        for directive in &scan.includes {
            match resolve(&names[from], &directive.path, &paths, from) {
                Ok(to) => {
                    incoming[to] = true;
                    children.push(Edge { to, directive });
                }
                Err(failure) => findings.push(directive.failure(files[from], failure)),
            }
        }
        edges.push(children);
    }
    let starts: Vec<_> = (0..files.len()).filter(|&i| !incoming[i]).collect();
    if let Some((from, edge)) = first_cycle(&edges, &starts) {
        let diagnostic = Diagnostic::IncludeCycle {
            path: edge.directive.written.to_string(),
        };
        findings.push(diagnostic.at(&files[from].name, edge.directive.line, None));
    }
    if !findings.is_empty() {
        return Err(Rejected {
            root: starts.first().copied(),
            findings,
        });
    }

    let mut order = Vec::with_capacity(files.len());
    if let Some((&root, later)) = starts.split_first() {
        let mut queued = vec![false; files.len()];
        queued[root] = true;
        order.push(root);
        let mut next = 0;
        while let Some(&from) = order.get(next) {
            next += 1;
            let extra = if from == root { later } else { &[] };
            for to in edges[from]
                .iter()
                .map(|edge| edge.to)
                .chain(extra.iter().copied())
            {
                if !queued[to] {
                    queued[to] = true;
                    order.push(to);
                }
            }
        }
    }
    Ok(order)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Visit {
    Unseen,
    Open,
    Done,
}

fn first_cycle<'a>(edges: &'a [Vec<Edge<'_>>], starts: &[usize]) -> Option<(usize, &'a Edge<'a>)> {
    let mut state = vec![Visit::Unseen; edges.len()];
    let mut stack = Vec::new();
    for root in starts.iter().copied().chain(0..edges.len()) {
        if state[root] != Visit::Unseen {
            continue;
        }
        state[root] = Visit::Open;
        stack.push((root, 0));
        while let Some((from, next)) = stack.pop() {
            let Some(edge) = edges[from].get(next) else {
                state[from] = Visit::Done;
                continue;
            };
            stack.push((from, next + 1));
            match state[edge.to] {
                Visit::Open => return Some((from, edge)),
                Visit::Unseen => {
                    state[edge.to] = Visit::Open;
                    stack.push((edge.to, 0));
                }
                Visit::Done => {}
            }
        }
    }
    None
}
