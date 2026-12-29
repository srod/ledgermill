//! The include graph of the hledger files of a set, worked out before any of them is parsed: which
//! supplied files a directive names, and the files the reading starts from. See spec/includes.md.

use crate::alias::charge;
use crate::chars::trim_blank;
use crate::glob::{self, Component, Segment};
use crate::lines::{Item, Lines};
use crate::model::SourceFile;
use crate::problem::{Problem, Unsupported};
use foldhash::{HashMap, HashMapExt};
use std::cell::OnceCell;

/// Why a directive does not name a file to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    /// Nothing after `include`, a pattern that is invalid or refused, or one that would take too
    /// much work to expand.
    Problem(Problem),
    NotFound,
    OutsideSet,
}

impl From<Problem> for Failure {
    fn from(problem: Problem) -> Self {
        Failure::Problem(problem)
    }
}

/// A file named by a directive or selected as an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Target {
    pub file: usize,
    /// The format it is named in, when ledgermill does not read that one.
    pub refused: Option<Unsupported>,
}

/// The files a directive names, in the order they are read. A wildcard that matches only its own
/// file names none.
pub(crate) type Resolved = Result<Vec<Target>, Failure>;

/// What the wildcards of a load may take between them, in steps of the matcher and bytes of the
/// paths looked at: a floor, so that a small journal can name many files, and more for more
/// input. Each match costs more than one step, so this also bounds the edges of the graph.
const EXPANSION_FLOOR: usize = 4 * 1024 * 1024;
const EXPANSION_PER_INPUT_BYTE: usize = 16;

/// The work allowed for include matching, in path bytes and matcher steps.
pub(crate) fn expansion_budget(input_bytes: usize) -> usize {
    input_bytes
        .saturating_mul(EXPANSION_PER_INPUT_BYTE)
        .saturating_add(EXPANSION_FLOOR)
}

/// The target of an `include` line: what follows the directive word, without its comment.
pub(crate) fn written(rest: &str) -> &str {
    trim_blank(rest.split(';').next().unwrap_or(""))
}

/// The supplied files by their normalised paths, which are also kept as a tree of components:
/// a directive is then resolved in the length of its target, whatever the length of the path of
/// its own file.
struct Paths<'a> {
    names: &'a [String],
    /// The relative root, the absolute root, then what the paths go through.
    nodes: Vec<Node>,
    children: HashMap<(usize, &'a str), usize>,
    /// Per file, its node and that of its directory.
    places: Vec<(usize, usize)>,
    /// The first file of each path, ordered by the code points of the path; only wildcards need
    /// it.
    sorted: OnceCell<Vec<usize>>,
}

const RELATIVE: usize = 0;
const ABSOLUTE: usize = 1;

/// A directory or a file of the set.
struct Node {
    /// Where `..` leads; `None` when that leaves the set.
    parent: Option<usize>,
    /// The first file with this path.
    file: Option<usize>,
    /// A file below this directory, whose name therefore starts with its path.
    below: Option<usize>,
    /// The length of the path as a directory, its `/` included.
    len: usize,
}

impl Node {
    fn new(parent: Option<usize>, len: usize) -> Self {
        Self {
            parent,
            file: None,
            below: None,
            len,
        }
    }
}

/// Where a path has got to in the tree.
#[derive(Clone, Copy)]
struct Place {
    node: usize,
    /// The components taken below `node` that no supplied path has, which `..` can take back.
    missing: usize,
}

/// `path` without empty and `.` components, `..` taking back the component before it. A `..`
/// with nothing to take back stays in a relative path.
pub(crate) fn normalise(path: &str) -> String {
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

/// The formats ledgermill refuses by extension, unless an include overrides the format.
fn refused_extension(path: &str) -> Option<Unsupported> {
    let (_, extension) = path.rsplit_once('.')?;
    match extension.to_ascii_lowercase().as_str() {
        "timeclock" => Some(Unsupported::TIMECLOCK),
        "timedot" => Some(Unsupported::TIMEDOT),
        "csv" | "tsv" | "ssv" | "rules" => Some(Unsupported::CSV),
        _ => None,
    }
}

/// The format a `name:` prefix forces, for the names that force one; `Some(None)` is a journal.
fn prefix_format(prefix: &str) -> Option<Option<Unsupported>> {
    match prefix {
        "journal" => Some(None),
        "csv" | "tsv" | "ssv" | "rules" => Some(Some(Unsupported::CSV)),
        "timeclock" => Some(Some(Unsupported::TIMECLOCK)),
        "timedot" => Some(Some(Unsupported::TIMEDOT)),
        _ => None,
    }
}

impl<'a> Paths<'a> {
    /// `names` are normalised. Of two files with one path, a directive reaches the first.
    fn new(names: &'a [String]) -> Self {
        let mut nodes = vec![Node::new(None, 0), Node::new(None, 1)];
        let mut children = HashMap::new();
        let mut places = Vec::with_capacity(names.len());
        for (file, name) in names.iter().enumerate() {
            let mut at = if name.starts_with('/') {
                ABSOLUTE
            } else {
                RELATIVE
            };
            let mut directory = at;
            for part in name.split('/').filter(|p| !p.is_empty()) {
                directory = at;
                nodes[at].below.get_or_insert(file);
                at = *children.entry((at, part)).or_insert_with(|| {
                    // A `..` kept in a supplied path already leads out of the set.
                    let parent = (part != "..").then_some(at);
                    nodes.push(Node::new(parent, nodes[at].len + part.len() + 1));
                    nodes.len() - 1
                });
            }
            nodes[at].file.get_or_insert(file);
            places.push((at, directory));
        }
        Self {
            names,
            nodes,
            children,
            places,
            sorted: OnceCell::new(),
        }
    }

    /// The directory that `file` is in.
    fn directory(&self, file: usize) -> Place {
        Place {
            node: self.places[file].1,
            missing: 0,
        }
    }

    /// Takes one component of a target.
    fn step(&self, place: &mut Place, part: &str) -> Result<(), Failure> {
        match part {
            "" | "." => {}
            ".." if place.missing > 0 => place.missing -= 1,
            ".." => place.node = self.nodes[place.node].parent.ok_or(Failure::OutsideSet)?,
            _ => match self.children.get(&(place.node, part)) {
                Some(&child) if place.missing == 0 => place.node = child,
                _ => place.missing += 1,
            },
        }
        Ok(())
    }

    /// The path of a directory that has files below it: empty, or ending in `/`.
    fn base(&self, place: Place) -> Option<&'a str> {
        if place.missing > 0 {
            return None;
        }
        let node = &self.nodes[place.node];
        match place.node {
            RELATIVE => Some(""),
            ABSOLUTE => Some("/"),
            _ => node.below.map(|file| &self.names[file][..node.len]),
        }
    }

    fn sorted(&self) -> &[usize] {
        self.sorted.get_or_init(|| {
            let mut sorted: Vec<usize> = self.nodes.iter().filter_map(|n| n.file).collect();
            // Byte order of UTF-8 is code point order.
            sorted.sort_unstable_by_key(|&file| self.names[file].as_str());
            sorted
        })
    }

    /// The files that `target`, written in file `from`, names. A file naming its own path gets
    /// itself, also when it is a second copy of that path; a wildcard skips it.
    fn resolve(&self, from: usize, target: &str, budget: &mut usize) -> Resolved {
        let (format, path) = match target
            .split_once(':')
            .and_then(|(prefix, path)| Some((prefix_format(prefix)?, path)))
        {
            Some((format, path)) => (Some(format), path),
            None => (None, target),
        };
        if path.is_empty() {
            return Err(Problem::Invalid("include needs a file path.").into());
        }
        if path.starts_with(['/', '~']) {
            return Err(Failure::OutsideSet);
        }
        if glob::is_pattern(path) {
            return self.expand(from, path, format, budget);
        }
        let mut place = self.directory(from);
        for part in path.split('/') {
            self.step(&mut place, part)?;
        }
        if names_directory(path) || place.missing > 0 {
            return Err(Failure::NotFound);
        }
        let file = if place.node == self.places[from].0 {
            from
        } else {
            self.nodes[place.node].file.ok_or(Failure::NotFound)?
        };
        let refused = format.unwrap_or_else(|| refused_extension(path));
        Ok(vec![Target { file, refused }])
    }

    /// [`Paths::resolve`] for a wildcard: the supplied files it matches, in path order.
    fn expand(
        &self,
        from: usize,
        path: &str,
        format: Option<Option<Unsupported>>,
        budget: &mut usize,
    ) -> Resolved {
        let Search { base, segments } = Search::new(self, from, path)?;
        // Finding where the directory's files start compares its path.
        charge(budget, base.len(), Unsupported::INCLUDE_LIMIT)?;
        let deep = segments.iter().any(|s| matches!(s, Segment::AnyDirs));
        let sorted = self.sorted();
        let first = sorted.partition_point(|&file| self.names[file].as_str() < base);
        let mut targets = Vec::new();
        let mut matched_own = false;
        for &file in &sorted[first..] {
            let name = &self.names[file];
            let Some(below) = name.strip_prefix(base) else {
                break;
            };
            charge(budget, name.len() + 1, Unsupported::INCLUDE_LIMIT)?;
            // An absolute path is not below the directory of a relative one.
            if below.starts_with('/') {
                continue;
            }
            if deep && directories(below).any(dot_name) {
                return Err(REFUSED);
            }
            if !glob::matches(&segments, below, budget)? {
                continue;
            }
            if *name == self.names[from] {
                matched_own = true;
            } else {
                let refused = format.unwrap_or_else(|| refused_extension(name));
                targets.push(Target { file, refused });
            }
        }
        if targets.is_empty() && !matched_own {
            return Err(Failure::NotFound);
        }
        Ok(targets)
    }
}

const REFUSED: Failure = Failure::Problem(Problem::Unsupported(Unsupported::INCLUDE_PATTERN));

/// Where a wildcard looks, and what the paths below have to match.
struct Search<'a> {
    /// The directory of every match: empty, or ending in `/`.
    base: &'a str,
    segments: Vec<Segment<'a>>,
}

impl<'a> Search<'a> {
    /// The search of the pattern `path`, written in the file `from`.
    fn new(paths: &Paths<'a>, from: usize, path: &'a str) -> Result<Self, Failure> {
        let components = glob::parse(path)?;
        let mut place = paths.directory(from);
        let mut segments = Vec::new();
        let mut climbs_after_wildcard = false;
        for component in components {
            match component {
                Component::Literal("" | ".") => {}
                Component::Literal("..") if segments.is_empty() => paths.step(&mut place, "..")?,
                Component::Literal("..") => climbs_after_wildcard = true,
                Component::Literal(name) if segments.is_empty() => paths.step(&mut place, name)?,
                Component::Literal(name) => segments.push(Segment::Literal(name)),
                Component::Wild(wild) => segments.extend(wild),
            }
        }
        if names_directory(path) {
            return Err(Failure::NotFound);
        }
        // hledger lets a directory component such as `.*` match `..`, what it does with dot
        // names near `**` depends on the depth, and after a second `**` it matches dot files.
        let deep = segments
            .iter()
            .filter(|s| matches!(s, Segment::AnyDirs))
            .count();
        // hledger matches the directories after `**/` against the end of their absolute path.
        // With two or more, names above the set then count, which are not known here.
        let directories_after_deep = segments
            .iter()
            .skip_while(|s| !matches!(s, Segment::AnyDirs))
            .skip(1)
            .count()
            .saturating_sub(1);
        if climbs_after_wildcard
            || directories_after_deep > 1
            || directories(path).any(|c| dot_name(c) && glob::is_pattern(c))
            || deep > 1
            || (deep == 1 && path.split('/').any(dot_name))
        {
            return Err(REFUSED);
        }
        // No supplied file is below it, so none can match.
        let base = paths.base(place).ok_or(Failure::NotFound)?;
        Ok(Self { base, segments })
    }
}

/// The components of `path` before the last.
fn directories(path: &str) -> impl Iterator<Item = &str> {
    path.rsplit_once('/')
        .into_iter()
        .flat_map(|(directories, _)| directories.split('/'))
}

fn dot_name(name: &str) -> bool {
    name.starts_with('.') && !matches!(name, "." | "..")
}

/// The components of the directory `file` is in.
pub(crate) fn directory(file: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = file.split('/').filter(|p| !p.is_empty()).collect();
    parts.pop();
    parts
}

/// Takes a `..`, unless that leaves the set.
pub(crate) fn climb(parts: &mut Vec<&str>) -> Result<(), Failure> {
    match parts.pop() {
        Some(dir) if dir != ".." => Ok(()),
        _ => Err(Failure::OutsideSet),
    }
}

/// A path that ends in `/`, `.` or `..` names a directory.
pub(crate) fn names_directory(path: &str) -> bool {
    matches!(path.rsplit('/').next(), Some("" | "." | ".."))
}

/// The include graph of the hledger files of a set.
pub(crate) struct Graph {
    /// The files the reading starts from: those no directive names, in the order given, then, for
    /// what none of them reaches, the first file of each cycle that nothing else leads into.
    pub entries: Vec<Target>,
    /// What each directive names, by its file and line, for every file that may be read.
    pub directives: HashMap<(usize, u32), Resolved>,
}

/// A file refused by extension is scanned for directives only if an include names it as a
/// journal. The override still applies if the file is selected to start a rootless cycle.
pub(crate) fn graph(files: &[&SourceFile]) -> Graph {
    let names: Vec<String> = files.iter().map(|f| normalise(&f.name)).collect();
    let paths = Paths::new(&names);
    let mut budget = expansion_budget(files.iter().map(|f| f.content.len()).sum());
    let mut directives = HashMap::new();
    let count = files.len();
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); count];
    let mut included = vec![false; count];
    let mut start_refusals: Vec<_> = files.iter().map(|f| refused_extension(&f.name)).collect();
    let mut scan: Vec<_> = start_refusals
        .iter()
        .enumerate()
        .filter_map(|(file, refused)| refused.is_none().then_some(file))
        .collect();
    while let Some(from) = scan.pop() {
        // Cutting a file into lines is a pass of its own, not worth it without a directive.
        if !files[from].content.contains("include") {
            continue;
        }
        for item in Lines::new(&files[from].content) {
            let Item::Include { line, rest } = item else {
                continue;
            };
            let resolved = paths.resolve(from, written(rest), &mut budget);
            for &Target { file, refused } in resolved.iter().flatten() {
                included[file] = true;
                if refused.is_none() {
                    children[from].push(file);
                    if start_refusals[file].take().is_some() {
                        scan.push(file);
                    }
                }
            }
            directives.insert((from, line), resolved);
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
    Graph {
        entries: entries
            .into_iter()
            .map(|file| Target {
                file,
                refused: start_refusals[file],
            })
            .collect(),
        directives,
    }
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
