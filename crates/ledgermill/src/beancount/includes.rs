//! Resolve Beancount includes against the Beancount part of the supplied manifest.

use super::include_glob::{self, Component};
use super::text::{Prescan, string_at};
use crate::alias::charge;
use crate::diagnostic::Diagnostic;
use crate::include::{Failure, climb, directory, expansion_budget, names_directory, normalise};
use crate::model::{Finding, SourceFile};
use crate::problem::{Problem, Unsupported};
use foldhash::{HashMap, HashSet};
use std::borrow::Cow;
use std::cell::OnceCell;

pub(super) struct Directive<'a> {
    pub line: u32,
    pub last_line: u32,
    written: &'a str,
    path: Cow<'a, str>,
}

impl<'a> Directive<'a> {
    pub(super) fn read(line: u32, rest: &'a str) -> Option<Self> {
        let (written, after) = string_at(rest.trim_start_matches([' ', '\t']).strip_prefix('"')?)?;
        let tail = after.split('\n').next().unwrap_or_default();
        let after = tail
            .strip_suffix('\r')
            .unwrap_or(tail)
            .trim_start_matches([' ', '\t']);
        if !after.is_empty() && !after.starts_with(';') {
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
        };
        let continued = written.bytes().filter(|&b| b == b'\n').count();
        Some(Self {
            line,
            last_line: line.saturating_add(u32::try_from(continued).unwrap_or(u32::MAX)),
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

struct Paths<'a> {
    names: &'a [String],
    by_name: HashMap<&'a str, usize>,
    by_prefix: OnceCell<Vec<usize>>,
}

impl<'a> Paths<'a> {
    fn new(names: &'a [String]) -> Self {
        let mut by_name = HashMap::default();
        for (index, name) in names.iter().enumerate() {
            by_name.entry(name.as_str()).or_insert(index);
        }
        Self {
            names,
            by_name,
            by_prefix: OnceCell::new(),
        }
    }

    fn resolve(&self, from: usize, path: &str, budget: &mut usize) -> Result<Vec<usize>, Failure> {
        if path.starts_with(['/', '~']) {
            return Err(Failure::OutsideSet);
        }
        let own = &self.names[from];
        charge(
            budget,
            own.len().saturating_add(path.len()),
            Unsupported::IncludeLimit,
        )?;
        let mut parts = directory(own);
        let mut given_directory = parts.len();
        for component in path.split('/') {
            match component {
                "" | "." => {}
                ".." => {
                    climb(&mut parts)?;
                    given_directory = given_directory.min(parts.len());
                }
                name => parts.push(name),
            }
        }
        if names_directory(path) {
            return Err(Failure::NotFound);
        }
        // A directory already present in the referring filename is literal even if it has `*`.
        let last = parts.len().saturating_sub(1);
        let segments: Vec<_> = parts[given_directory..]
            .iter()
            .enumerate()
            .map(|(i, part)| Component::read(part, i + given_directory < last))
            .collect();
        let wildcard = segments
            .iter()
            .position(|p| !matches!(p, Component::Literal(_)));
        let end = wildcard.map_or(parts.len(), |at| given_directory + at);
        let mut prefix = parts[..end].join("/");
        if own.starts_with('/') {
            prefix.insert(0, '/');
        }
        if let Some(at) = wildcard {
            if !prefix.is_empty() && !prefix.ends_with('/') {
                prefix.push('/');
            }
            return self.expand(own, &prefix, &segments[at..], budget);
        }
        if prefix == *own {
            return Ok(vec![from]);
        }
        self.by_name
            .get(prefix.as_str())
            .map(|&to| vec![to])
            .ok_or(Failure::NotFound)
    }

    fn expand(
        &self,
        own: &str,
        prefix: &str,
        pattern: &[Component<'_>],
        budget: &mut usize,
    ) -> Result<Vec<usize>, Failure> {
        let sorted = self.by_prefix.get_or_init(|| {
            let mut sorted: Vec<_> = self.by_name.values().copied().collect();
            sorted.sort_unstable_by_key(|&index| self.names[index].as_str());
            sorted
        });
        let first = sorted.partition_point(|&index| self.names[index].as_str() < prefix);
        let mut targets = Vec::new();
        let mut matched_own = false;
        for &index in &sorted[first..] {
            let name = &self.names[index];
            let Some(remainder) = name.strip_prefix(prefix) else {
                break;
            };
            charge(
                budget,
                name.len().saturating_add(1),
                Unsupported::IncludeLimit,
            )?;
            if include_glob::matches(pattern, remainder, budget)? {
                if name == own {
                    matched_own = true;
                } else {
                    targets.push(index);
                }
            }
        }
        if targets.is_empty() && !matched_own {
            return Err(Failure::NotFound);
        }
        targets.sort_unstable();
        Ok(targets)
    }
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
    let paths = Paths::new(&names);
    let mut budget = expansion_budget(files.iter().fold(0usize, |total, file| {
        total
            .saturating_add(file.name.len())
            .saturating_add(file.content.len())
    }));
    let mut findings = Vec::new();
    let mut edges = Vec::with_capacity(files.len());
    let mut incoming = vec![false; files.len()];
    for (from, scan) in scans.iter().enumerate() {
        let mut children = Vec::new();
        for directive in &scan.includes {
            match paths.resolve(from, &directive.path, &mut budget) {
                Ok(targets) => {
                    for to in targets {
                        incoming[to] = true;
                        children.push(Edge { to, directive });
                    }
                }
                Err(failure) => {
                    findings.push(directive.failure(files[from], failure));
                    if failure == Failure::Problem(Problem::Unsupported(Unsupported::IncludeLimit))
                    {
                        return Err(Rejected {
                            root: None,
                            findings,
                        });
                    }
                }
            }
        }
        edges.push(children);
    }
    let starts: Vec<_> = (0..files.len()).filter(|&i| !incoming[i]).collect();
    findings.extend(
        cycles(&edges, &starts)
            .into_iter()
            .map(|(from, directive)| {
                Diagnostic::IncludeCycle {
                    path: directive.written.to_string(),
                }
                .at(&files[from].name, directive.line, None)
            }),
    );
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

fn cycles<'a>(edges: &[Vec<Edge<'a>>], starts: &[usize]) -> Vec<(usize, &'a Directive<'a>)> {
    let mut found = Vec::new();
    let mut reported = HashSet::default();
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
                Visit::Open => {
                    if reported.insert((from, edge.directive.line)) {
                        found.push((from, edge.directive));
                    }
                }
                Visit::Unseen => {
                    state[edge.to] = Visit::Open;
                    stack.push((edge.to, 0));
                }
                Visit::Done => {}
            }
        }
    }
    found
}
