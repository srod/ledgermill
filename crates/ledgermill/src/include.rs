//! The include graph of the hledger files of a set, worked out before any of them is parsed: which
//! supplied file a directive names, and the files the reading starts from. See spec/includes.md.

use crate::chars::trim_blank;
use crate::lines::{Item, Lines};
use crate::model::SourceFile;
use crate::problem::Unsupported;
use foldhash::{HashMap, HashMapExt};

/// Why a directive does not name a file to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Nothing after `include`.
    NoPath,
    /// A wildcard, which is not expanded yet.
    Wildcard,
    /// A supplied file in a format ledgermill does not read.
    Format {
        construct: Unsupported,
        file: usize,
    },
    NotFound,
    OutsideSet,
}

/// The target of an `include` line: what follows the directive word, without its comment.
pub(crate) fn written(rest: &str) -> &str {
    trim_blank(rest.split(';').next().unwrap_or(""))
}

/// The supplied files by their normalised paths.
pub(crate) struct Paths {
    names: Vec<String>,
    by_path: HashMap<String, usize>,
}

/// `path` without empty and `.` components, `..` taking back the component before it. A `..`
/// with nothing to take back stays in a relative path.
fn normalise(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => match parts.last() {
                Some(&last) if last != ".." => {
                    parts.pop();
                }
                _ if absolute => {}
                _ => parts.push(part),
            },
            _ => parts.push(part),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

/// The extensions hledger does not read as a journal, unless a `journal:` prefix says so.
fn refused_extension(path: &str) -> Option<Unsupported> {
    let (_, extension) = path.rsplit_once('.')?;
    match extension.to_ascii_lowercase().as_str() {
        "timeclock" => Some(Unsupported::Timeclock),
        "timedot" => Some(Unsupported::Timedot),
        "csv" | "tsv" | "ssv" | "rules" => Some(Unsupported::Csv),
        _ => None,
    }
}

/// The format a `name:` prefix forces, for the names that force one; `Some(None)` is a journal.
fn prefix_format(prefix: &str) -> Option<Option<Unsupported>> {
    match prefix {
        "journal" => Some(None),
        "csv" | "tsv" | "ssv" | "rules" => Some(Some(Unsupported::Csv)),
        "timeclock" => Some(Some(Unsupported::Timeclock)),
        "timedot" => Some(Some(Unsupported::Timedot)),
        _ => None,
    }
}

impl Paths {
    /// Of two files with one path, a directive reaches the first.
    pub(crate) fn new(files: &[&SourceFile]) -> Self {
        let names: Vec<String> = files.iter().map(|f| normalise(&f.name)).collect();
        let mut by_path = HashMap::with_capacity(names.len());
        for (index, name) in names.iter().enumerate() {
            by_path.entry(name.clone()).or_insert(index);
        }
        Self { names, by_path }
    }

    /// The file that `target`, written in file `from`, names. A file naming its own path gets
    /// itself, also when it is a second copy of that path.
    pub(crate) fn resolve(&self, from: usize, target: &str) -> Result<usize, Failure> {
        let (format, path) = match target
            .split_once(':')
            .and_then(|(prefix, path)| Some((prefix_format(prefix)?, path)))
        {
            Some((format, path)) => (Some(format), path),
            None => (None, target),
        };
        if path.is_empty() {
            return Err(Failure::NoPath);
        }
        if path.starts_with(['/', '~']) {
            return Err(Failure::OutsideSet);
        }
        if path.contains(['*', '?', '[', '<']) {
            return Err(Failure::Wildcard);
        }
        let own = self.names.get(from).map_or("", String::as_str);
        let mut parts: Vec<&str> = own.split('/').filter(|p| !p.is_empty()).collect();
        parts.pop();
        for part in path.split('/') {
            match part {
                "" | "." => {}
                ".." => match parts.pop() {
                    Some(dir) if dir != ".." => {}
                    _ => return Err(Failure::OutsideSet),
                },
                _ => parts.push(part),
            }
        }
        // A path that ends in `/`, `.` or `..` names a directory.
        if matches!(path.rsplit('/').next(), Some("" | "." | "..")) {
            return Err(Failure::NotFound);
        }
        let mut full = parts.join("/");
        if own.starts_with('/') {
            full.insert(0, '/');
        }
        let file = if full == own {
            from
        } else {
            *self.by_path.get(&full).ok_or(Failure::NotFound)?
        };
        match format.unwrap_or_else(|| refused_extension(path)) {
            Some(construct) => Err(Failure::Format { construct, file }),
            None => Ok(file),
        }
    }
}

/// The files the reading starts from: those no directive names, in the order given, then, for
/// what none of them reaches, the first file of each cycle that nothing else leads into.
///
/// `journal` says which files are journals by their name; a file that is not one is read, and its
/// directives count, only when a directive names it as a journal.
pub(crate) fn entries(files: &[&SourceFile], paths: &Paths, journal: &[bool]) -> Vec<usize> {
    let count = files.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut included = vec![false; count];
    let mut scan: Vec<usize> = (0..count).filter(|&i| journal[i]).collect();
    let mut queued = journal.to_vec();
    while let Some(from) = scan.pop() {
        for item in Lines::new(&files[from].content) {
            let Item::Include { rest, .. } = item else {
                continue;
            };
            match paths.resolve(from, written(rest)) {
                Ok(child) => {
                    included[child] = true;
                    children[from].push(child);
                    if !queued[child] {
                        queued[child] = true;
                        scan.push(child);
                    }
                }
                Err(Failure::Format { file, .. }) => included[file] = true,
                Err(_) => {}
            }
        }
    }
    let mut entries: Vec<usize> = (0..count).filter(|&i| !included[i]).collect();
    let mut reached = vec![false; count];
    let mut open = entries.clone();
    for &start in &entries {
        reached[start] = true;
    }
    while let Some(at) = open.pop() {
        for &child in &children[at] {
            if !reached[child] {
                reached[child] = true;
                open.push(child);
            }
        }
    }
    if reached.contains(&false) {
        entries.extend(rootless(&children, &reached));
    }
    entries
}

/// The first file of each cycle among the files not `reached` that no other of them leads into,
/// in the order given. These are the strongly connected components with no edge coming in,
/// found as Kosaraju does, without recursion.
fn rootless(children: &[Vec<usize>], reached: &[bool]) -> Vec<usize> {
    let count = children.len();
    let mut finished = Vec::new();
    let mut seen = reached.to_vec();
    for root in 0..count {
        if seen[root] {
            continue;
        }
        seen[root] = true;
        let mut stack = vec![(root, 0)];
        while let Some((at, next)) = stack.pop() {
            match children[at].get(next) {
                Some(&child) => {
                    stack.push((at, next + 1));
                    if !seen[child] {
                        seen[child] = true;
                        stack.push((child, 0));
                    }
                }
                None => finished.push(at),
            }
        }
    }
    let mut parents: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (at, list) in children.iter().enumerate() {
        for &child in list {
            if !reached[at] {
                parents[child].push(at);
            }
        }
    }
    // Components come out leading ones first.
    let mut component = vec![None; count];
    let mut found = Vec::new();
    for &root in finished.iter().rev() {
        if component[root].is_some() {
            continue;
        }
        component[root] = Some(root);
        let mut members = vec![root];
        let mut led_into = false;
        let mut cycle = false;
        let mut next = 0;
        while let Some(&at) = members.get(next) {
            next += 1;
            for &parent in &parents[at] {
                match component[parent] {
                    None => {
                        component[parent] = Some(root);
                        members.push(parent);
                        cycle = true;
                    }
                    Some(other) if other == root => cycle = true,
                    Some(_) => led_into = true,
                }
            }
        }
        if cycle
            && !led_into
            && let Some(first) = members.into_iter().min()
        {
            found.push(first);
        }
    }
    found.sort_unstable();
    found
}
