//! Line-by-line reading of the hledger files of a set into transactions and findings. A start
//! file and the files it includes are read as one tree (spec/includes.md).
//!
//! A line is either understood exactly, or it produces a finding: `parse-error` when the
//! reference tool rejects it too, `unsupported-syntax` when it is something ledgermill does not
//! read yet. A transaction with any such line is dropped, never half-reported.

use crate::alias::{Alias, AliasMark, AliasSet, MAX_ACCOUNT_LEN, charge, parse_alias};
use crate::amount::{Default, Sample, Styles, read_amount, read_symbol, sample_mark};
use crate::balance::Draft;
use crate::chars::{find_double_blank, is_blank, is_blank_line, trim_blank};
use crate::cost;
use crate::cursor::Cursor;
use crate::date::{Date, YearSource, parse_date};
use crate::diagnostic::{Diagnostic, Ignored, issue_finding};
use crate::exact::{Exact, ExactPosting};
use crate::flat;
use crate::include::{self, Failure, Resolved, Target};
use crate::lines::{Item, Lines, has_stray_return, split_directive};
use crate::model::{
    Amount, Cost, Finding, FlatPosting, Lot, Posting, PostingKind, Quantity, Source, SourceFile,
    Status, Transaction,
};
use crate::number::Mark;
use crate::period::{self, Verdict};
use crate::posting::{CostKind, Mode, WrittenAmount, account_name, parse_posting};
use crate::prices::Price;
use crate::problem::{Parsed, Problem, Unsupported, invalid};
use crate::repeat::{Effect, Refused, Repeats};
use crate::tags::{check_posting_comment, posting_date, tags};
use crate::walk::{self, Assertion, PostingInfo, Tx};
use foldhash::{HashMap, HashSet, HashSetExt};
use regex_lite::Regex;
use std::rc::Rc;
use std::sync::OnceLock;

pub(crate) struct Output {
    /// What the aliases and account names of the whole load may still look at (see
    /// `alias::work_budget`).
    pub work_budget: usize,
    /// `(transaction, what `at_cost` and `value` need of it, its flat posting rows, date)`; sorted
    /// by the caller.
    pub transactions: Vec<(Transaction, Exact, Vec<FlatPosting>, Date)>,
    /// Every `P` line, in the order read: tree by tree, each include where it stands.
    pub prices: Vec<Price>,
    /// `(index of its file in the files given, finding)`, in the order they are met.
    pub findings: Vec<(usize, Finding)>,
    /// The postings of each transaction kept, as written (for `format`).
    pub layouts: Vec<Vec<PostingLayout>>,
}

impl Output {
    /// Nothing read yet, for files of `input_bytes` bytes in all.
    pub fn new(input_bytes: usize) -> Self {
        Self {
            work_budget: crate::alias::work_budget(input_bytes),
            transactions: Vec::new(),
            prices: Vec::new(),
            findings: Vec::new(),
            layouts: Vec::new(),
        }
    }
}

/// Where a posting line's parts are, for `format`. Offsets are bytes into the line without its
/// indentation (and without a trailing carriage return).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PostingLayout {
    /// The 1-based line of the posting.
    pub line: u32,
    pub account_end: usize,
    pub amount: Option<(usize, usize)>,
}

struct PostingDraft {
    account: String,
    kind: PostingKind,
    line: u32,
    comment_lines: Vec<String>,
    amount: Option<WrittenAmount>,
    assertion: Option<Assertion>,
    layout: PostingLayout,
}

struct TxDraft {
    /// The file it is written in.
    file: usize,
    line: u32,
    date: Date,
    status: Status,
    description: String,
    comment_lines: Vec<String>,
    postings: Vec<PostingDraft>,
    /// A line of this transaction was refused: it is reported through findings only.
    refused: bool,
}

enum State {
    Top,
    InTransaction(TxDraft),
    /// The indented lines after a directive: only comments, plus `format` under `commodity`
    /// and `type:` tags under `account`.
    InDirective(DirectiveBody),
    /// Inside the indented lines of something refused or ignored; they belong to it.
    Skipping,
    /// The indented lines of an automated or periodic rule.
    InRule(RuleDraft),
}

/// A rule being read. Nothing of it is kept: hledger applies rules only when asked to with
/// `--auto` or `--forecast`, which ledgermill never does.
struct RuleDraft {
    mode: Mode,
    /// The styles of the file, but for values: no rule's number is read.
    styles: Styles,
    /// Where a date without a year in a posting comment gets its year.
    comment_year: YearSource,
    /// The same for the date of a lot.
    lot_year: YearSource,
    /// A posting has been read: comment lines are read from then on.
    has_posting: bool,
}

enum DirectiveBody {
    Plain,
    /// An `account` directive. The name is kept while a `type:` tag may still declare it:
    /// until the first one, or the first line under the directive that is not a `;` comment.
    Account(Option<String>),
    /// A `commodity` directive with no sample beside the symbol. The mark is what its last
    /// `format` line gives, declared only when the directive ends: hledger reads every sample in
    /// it with the mark from before. With `None` the end clears that one.
    Commodity {
        symbol: Rc<str>,
        mark: Option<Mark>,
        /// The mark is that of a sample without a symbol.
        bare: bool,
    },
    /// The code after `python`: any indented or blank lines.
    Python,
    /// The lines under `payee` and `tag`: any text, indented.
    Free,
}

impl DirectiveBody {
    /// Whether indented text may follow. A line of only blanks then leaves the block open.
    fn takes_lines(&self) -> bool {
        !matches!(self, Self::Plain)
    }

    /// A line that is not a `;` comment: no later one is part of an account's comment.
    fn end_comment(&mut self) {
        if let Self::Account(name) = self {
            *name = None;
        }
    }
}

/// The `apply account` levels in force. The innermost level's account is the whole `prefix`;
/// `outer_lens` holds, per level, the length the prefix had before it, to cut back to at its end.
///
/// An included file starts with its parent's levels, and may end them: what it ends is kept
/// aside to be given back, so that no include copies the prefix.
#[derive(Default)]
struct Parents {
    prefix: String,
    outer_lens: Vec<usize>,
    /// The levels below this one are an including file's.
    floor: usize,
    /// Levels of including files that were ended, innermost first.
    ended: Vec<(usize, String)>,
}

/// What [`Parents`] was when an included file started.
#[derive(Clone, Copy)]
struct ParentsMark {
    floor: usize,
    ended: usize,
}

impl Parents {
    /// Enters a level, unless the prefix would pass the limit on an account name.
    fn push(&mut self, name: &str) -> Parsed<()> {
        let outer = self.prefix.len();
        let colon = usize::from(outer > 0);
        if outer.saturating_add(colon).saturating_add(name.len()) > MAX_ACCOUNT_LEN {
            return Err(Problem::Unsupported(Unsupported::ACCOUNT_TOO_LARGE));
        }
        if outer > 0 {
            self.prefix.push(':');
        }
        self.prefix.push_str(name);
        self.outer_lens.push(outer);
        Ok(())
    }

    /// Leaves the innermost level; false when there is none.
    fn pop(&mut self) -> bool {
        let Some(outer) = self.outer_lens.pop() else {
            return false;
        };
        if self.outer_lens.len() < self.floor {
            self.floor = self.outer_lens.len();
            self.ended.push((outer, self.prefix.split_off(outer)));
        } else {
            self.prefix.truncate(outer);
        }
        true
    }

    /// Starts an included file; give the mark back to [`Parents::leave`] at its end.
    fn enter(&mut self) -> ParentsMark {
        let mark = ParentsMark {
            floor: self.floor,
            ended: self.ended.len(),
        };
        self.floor = self.outer_lens.len();
        mark
    }

    /// The levels as they were at [`Parents::enter`].
    fn leave(&mut self, mark: ParentsMark) {
        while self.outer_lens.len() > self.floor {
            self.pop();
        }
        while self.ended.len() > mark.ended
            && let Some((outer, level)) = self.ended.pop()
        {
            self.prefix.push_str(&level);
            self.outer_lens.push(outer);
        }
        self.floor = mark.floor;
    }

    /// The length of `name` under the levels in force, what `join` would make.
    fn joined_len(&self, name: &str) -> usize {
        if self.outer_lens.is_empty() {
            name.len()
        } else {
            self.prefix
                .len()
                .saturating_add(1)
                .saturating_add(name.len())
        }
    }

    /// `name` under the levels in force.
    fn join(&self, name: &str) -> String {
        if self.outer_lens.is_empty() {
            name.to_string()
        } else {
            format!("{}:{name}", self.prefix)
        }
    }
}

/// What a tree has set up so far; directives reach the lines after them. An included file
/// starts with its parent's and the parent gets its own back ([`Inherited`]), but for the
/// commodity marks, which stay, and the conversion accounts, which are the whole tree's.
#[derive(Default)]
struct TreeState {
    styles: Styles,
    year: Option<u32>,
    aliases: AliasSet,
    parents: Parents,
    conversion_accounts: ConversionAccounts,
}

/// The accounts declared with type `V` (Conversion).
#[derive(Default)]
struct ConversionAccounts {
    names: HashSet<Rc<str>>,
    /// The lengths of the names: no other prefix of an account is worth looking up.
    lengths: HashSet<usize>,
}

impl ConversionAccounts {
    fn insert(&mut self, name: Rc<str>) {
        self.lengths.insert(name.len());
        self.names.insert(name);
    }

    /// Whether `account` is one of them or below one. Looking the prefixes up costs at most
    /// what the declarations took to write, however many they are.
    fn covers(&self, account: &str) -> bool {
        account
            .match_indices(':')
            .map(|(at, _)| at)
            .chain([account.len()])
            .any(|end| self.lengths.contains(&end) && self.names.contains(&account[..end]))
    }
}

/// What an included file may change of its parent's and the parent gets back.
struct Inherited {
    year: Option<u32>,
    decimal_mark: Option<Mark>,
    default_commodity: Option<(Rc<str>, Option<Mark>)>,
    default_places: u32,
    aliases: AliasMark,
    parents: ParentsMark,
}

/// How far the reading of a file has got.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Read {
    No,
    /// Its own lines or those of a file it includes are being read: naming it closes a cycle.
    Open,
    Done,
}

/// Conversion accounts by name, used while the file declares none.
fn conversion_name() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        #[expect(clippy::expect_used, reason = "the pattern is a constant")]
        Regex::new(r"(?i)^equity:(conversion|trades?|trading)(:|$)").expect("valid regex")
    })
}

const ACCOUNT_TYPES: [&str; 18] = [
    "a",
    "l",
    "e",
    "r",
    "x",
    "c",
    "v",
    "g",
    "u",
    "asset",
    "liability",
    "equity",
    "revenue",
    "expense",
    "cash",
    "conversion",
    "gain",
    "unrealisedgain",
];

/// What starts a comment after a year, `end aliases` or `end apply account`. Other directives
/// take `;` only, or read the rest their own way.
const COMMENT_MARKS: [char; 3] = [';', '#', '*'];

/// What the trees of one load share.
struct Load<'a> {
    files: &'a [&'a SourceFile],
    /// What each `include` names, taken as its line is read.
    directives: HashMap<(usize, u32), Resolved>,
    out: &'a mut Output,
    read: Vec<Read>,
    /// What each file does when a directive names it again.
    repeats: Repeats<'a>,
    /// `(file, line)` of the samples refused on a repeated reading, each reported once.
    refused_samples: HashSet<(usize, u32)>,
    /// `(file, start of its tree)` for the files read through an `include`.
    children: Vec<(usize, usize)>,
}

/// The reading of one start file and the files it includes.
struct TreeParser<'l, 'a> {
    load: &'l mut Load<'a>,
    start: usize,
    /// The file the line being read is in.
    current: usize,
    st: TreeState,
    /// Transactions read without a refused line, in the order read, waiting for the walk.
    done: Vec<TxDraft>,
    /// Findings reported while reading lines: the tree was not read completely if there are any.
    reported: usize,
    /// A repeated reading has refused a sample: hledger reads no further.
    sample_refused: bool,
}

/// A file being read. The frames are a stack of our own: include depth must not be call depth,
/// which is small in a browser.
struct Frame<'a> {
    file: usize,
    lines: Lines<'a>,
    state: State,
    /// What to give back to the including file; `None` for the start.
    inherited: Option<Inherited>,
    /// The line of the last `include`, and the files it names that are still to be read.
    include_line: u32,
    matches: std::vec::IntoIter<Target>,
}

/// Reads the hledger files of a set into `out`. Returns, for each file read through an
/// `include`, `(file, the start its reading came from)`.
pub(crate) fn parse_files(files: &[&SourceFile], out: &mut Output) -> Vec<(usize, usize)> {
    let include::Graph {
        entries,
        directives,
    } = include::graph(files);
    let mut load = Load {
        files,
        directives,
        out,
        read: vec![Read::No; files.len()],
        repeats: Repeats::new(
            files.len(),
            crate::alias::work_budget(files.iter().map(|f| f.content.len()).sum()),
        ),
        refused_samples: HashSet::new(),
        children: Vec::new(),
    };
    for entry in entries {
        let start = entry.file;
        if load.read[start] == Read::No {
            TreeParser {
                load: &mut load,
                start,
                current: start,
                st: TreeState::default(),
                done: Vec::new(),
                reported: 0,
                sample_refused: false,
            }
            .run(entry.refused);
        }
    }
    load.children
}

/// Join comment lines the way the reference tool reports them, then trim.
fn join_comment(lines: &[String]) -> String {
    trim_blank(&lines.join("\n")).to_string()
}

fn to_quantity(commodity: &str, value: &crate::decimal::Decimal) -> Quantity {
    Quantity {
        commodity: commodity.to_string(),
        quantity: value.output(),
    }
}

/// `*` and nothing else (blanks aside): a line `!` alone is an error instead.
fn is_lone_star(content: &str) -> bool {
    content
        .strip_prefix('*')
        .is_some_and(|rest| trim_blank(rest).is_empty())
}

/// Whether the reference tool refuses this directive line when no newline ends it
/// (spec/hledger/source-lines.md). A line it refuses either way may be answered either way.
fn needs_newline(line: &str) -> bool {
    let (word, rest) = split_directive(line);
    // Some directives stop at their last word and take blanks only before a newline or a
    // comment.
    let blanks_last = || line.ends_with(is_blank) && !line.contains([';', '#', '*']);
    let name = rest.trim_start_matches(is_blank);
    match word {
        "apply" if name.starts_with("account") => true,
        "apply" => name.starts_with("year") && blanks_last(),
        "end" if name.starts_with("aliases") => blanks_last(),
        "end" if name.starts_with("tag") => true,
        "end" => name.strip_prefix("apply").is_some_and(|after| {
            let after = after.trim_start_matches(is_blank);
            if after.starts_with("tag") {
                !rest.starts_with(" apply tag")
            } else {
                after.starts_with("account") && blanks_last()
            }
        }),
        _ => {
            let year = word.strip_prefix('Y').or_else(|| word.strip_prefix("year"));
            year.is_some_and(|glued| glued.chars().all(|c| c.is_ascii_digit())) && blanks_last()
        }
    }
}

impl<'a> TreeParser<'_, 'a> {
    fn run(mut self, refused: Option<Unsupported>) {
        let mut stack = Vec::new();
        if let Some(kind) = refused {
            self.load.read[self.start] = Read::Done;
            self.report(1, None, Problem::Unsupported(kind), None);
        } else {
            stack.push(self.open(self.start, None));
        }
        // A frame stays where it is while its lines are read: moving it for each line is slow.
        while let Some(frame) = stack.last_mut() {
            self.current = frame.file;
            if let Some(child) = self.advance(frame) {
                let inherited = self.inherit();
                self.load.children.push((child, self.start));
                stack.push(self.open(child, Some(inherited)));
            } else if let Some(frame) = stack.pop() {
                self.close(frame, stack.last().map(|parent| parent.file));
            }
        }
        self.conclude();
    }

    /// Reads the current file up to the next file it includes that has to be read, if any.
    fn advance(&mut self, frame: &mut Frame<'a>) -> Option<usize> {
        // Kept out of the frame while lines are read, which is faster.
        let mut state = std::mem::replace(&mut frame.state, State::Top);
        let child = 'read: loop {
            for target in frame.matches.by_ref() {
                if let Some(child) = self.take(frame.include_line, target) {
                    break 'read Some(child);
                }
            }
            let Some(item) = frame.lines.next() else {
                break None;
            };
            if let Item::Include { line, rest } = item {
                frame.include_line = line;
                frame.matches = self.include(line, rest).into_iter();
            }
            state = self.item(state, item);
        };
        frame.state = state;
        child
    }

    fn file(&self) -> &'a SourceFile {
        self.load.files[self.current]
    }

    fn open(&mut self, file: usize, inherited: Option<Inherited>) -> Frame<'a> {
        self.load.read[file] = Read::Open;
        self.current = file;
        Frame {
            file,
            lines: Lines::new(&self.file().content),
            state: State::Top,
            inherited,
            include_line: 0,
            matches: Vec::new().into_iter(),
        }
    }

    /// The end of a file, back to the `parent` that included it.
    fn close(&mut self, frame: Frame, parent: Option<usize>) {
        self.finish(frame.state);
        self.load.read[frame.file] = Read::Done;
        if let Some(inherited) = frame.inherited {
            self.restore(inherited);
        }
        if let Some(parent) = parent {
            self.current = parent;
            self.load.repeats.record_include(parent, frame.file);
        }
    }

    fn inherit(&mut self) -> Inherited {
        let styles = &self.st.styles;
        Inherited {
            year: self.st.year,
            decimal_mark: styles.decimal_mark,
            default_commodity: styles.default_commodity.clone(),
            default_places: styles.default_places,
            aliases: self.st.aliases.enter(),
            parents: self.st.parents.enter(),
        }
    }

    fn restore(&mut self, inherited: Inherited) {
        self.st.year = inherited.year;
        self.st.styles.decimal_mark = inherited.decimal_mark;
        self.st.styles.default_commodity = inherited.default_commodity;
        self.st.styles.default_places = inherited.default_places;
        self.st.aliases.leave(inherited.aliases);
        self.st.parents.leave(inherited.parents);
    }

    /// One item of the current file.
    fn item(&mut self, state: State, item: Item<'a>) -> State {
        if let Item::Line { line, text } = item {
            return self.line(state, line, text);
        }
        if let Item::Cut { line, text } = item {
            self.unended_line(&state, line, text);
            return state;
        }
        // Everything else is a directive or a comment at column 0, which ends what is open.
        self.finish(state);
        let after_directive = State::InDirective(DirectiveBody::Plain);
        match item {
            Item::Line { .. } | Item::Cut { .. } | Item::CommentBlock => State::Top,
            Item::Include { .. } => after_directive,
            Item::EndCommentJunk { line } => {
                let problem = Problem::Invalid("Unexpected text after end comment.");
                self.report(line, None, problem, None);
                State::Top
            }
            Item::PlainAlias(alias) => {
                if let Some((old, new)) = alias {
                    self.st.aliases.push(Alias::Plain { old, new });
                }
                after_directive
            }
            Item::UnclosedAlias { line } => {
                self.report(line, None, Problem::Invalid("An alias needs `=`."), None);
                after_directive
            }
        }
    }

    /// The last line, which no newline follows: see [`Item::Cut`].
    fn unended_line(&mut self, state: &State, line: u32, text: Option<&str>) {
        let refused = match text {
            None => true,
            // A line of blanks, which a directive's open block takes.
            Some(text) if trim_blank(text).is_empty() => {
                !matches!(state, State::InDirective(body) if body.takes_lines())
            }
            Some(text) => needs_newline(text),
        };
        // A line already refused for what it says is not reported again.
        let reported = (self.load.out.findings.last())
            .is_some_and(|(file, found)| *file == self.current && found.line == line);
        if refused && !reported {
            let problem = Problem::Invalid("The file ends inside a line.");
            self.report(line, None, problem, None);
        }
    }

    /// An `include` line of the current file: the files it names that can be read. Like hledger,
    /// every cycle it closes is found before the first of its files is read.
    fn include(&mut self, line_no: u32, rest: &str) -> Vec<Target> {
        // The graph was made from the same lines, so every directive is in it.
        let Some(resolved) = self.load.directives.remove(&(self.current, line_no)) else {
            return Vec::new();
        };
        let path = || include::written(rest).to_string();
        let diagnostic = match resolved {
            Ok(mut targets) => {
                let named = targets.len();
                targets.retain(|t| t.refused.is_some() || self.load.read[t.file] != Read::Open);
                // One finding per directive, however many open files it names.
                if targets.len() < named {
                    self.refuse(line_no, None, Diagnostic::IncludeCycle { path: path() });
                }
                return targets;
            }
            Err(Failure::Problem(problem)) => Diagnostic::from_problem(problem, None),
            Err(Failure::NotFound) => Diagnostic::IncludeNotFound { path: path() },
            Err(Failure::OutsideSet) => Diagnostic::IncludeOutsideSet { path: path() },
        };
        self.refuse(line_no, None, diagnostic);
        Vec::new()
    }

    /// The turn of one file an `include` names: it is returned if it has to be read now.
    fn take(&mut self, line_no: u32, target: Target) -> Option<usize> {
        let Target { file, refused } = target;
        if let Some(construct) = refused {
            self.report(line_no, None, Problem::Unsupported(construct), None);
            return None;
        }
        match self.load.read[file] {
            Read::No => return Some(file),
            // Open files were taken out when the directive was read.
            Read::Open => {}
            Read::Done => {
                self.read_again(line_no, file);
                self.load.repeats.record_include(self.current, file);
            }
        }
        None
    }

    /// What reading `file` once more does, without its transactions and prices.
    fn read_again(&mut self, line_no: u32, file: usize) {
        let judge = !self.sample_refused;
        let again = (self.load.repeats).read_again(self.start, file, &self.st.styles, judge);
        let (summary, refused) = match again {
            Ok(again) => again,
            Err(problem) => {
                self.report(line_no, None, problem, None);
                return;
            }
        };
        for (commodity, mark) in summary.marks() {
            self.st
                .styles
                .set_commodity_mark(commodity.to_string(), mark);
        }
        for account in summary.conversions() {
            self.st.conversion_accounts.insert(Rc::clone(account));
        }
        if let Some(Refused {
            file,
            line,
            problem,
        }) = refused
        {
            self.sample_refused = true;
            // The tree was not read completely, also when an earlier tree reported the place.
            self.reported += 1;
            if self.load.refused_samples.insert((file, line)) {
                let diagnostic = Diagnostic::from_problem(problem, None);
                let finding = diagnostic.at(&self.load.files[file].name, line, None);
                self.load.out.findings.push((file, finding));
            }
        }
    }

    fn record(&mut self, effect: Effect<'a>) {
        self.load.repeats.record(self.current, effect);
    }

    fn declare_mark(&mut self, commodity: Rc<str>, mark: Option<Mark>, bare: bool) {
        self.st
            .styles
            .set_commodity_mark(commodity.to_string(), mark);
        self.record(Effect::Mark {
            commodity,
            mark,
            bare,
        });
    }

    fn refuse(&mut self, line_no: u32, column: Option<u32>, diagnostic: Diagnostic) {
        self.reported += 1;
        let finding = diagnostic.at(&self.file().name, line_no, column);
        self.load.out.findings.push((self.current, finding));
    }

    fn report(&mut self, line_no: u32, column: Option<u32>, problem: Problem, text: Option<&str>) {
        self.refuse(line_no, column, Diagnostic::from_problem(problem, text));
    }

    fn line(&mut self, mut state: State, line_no: u32, line: &'a str) -> State {
        // Blank line: ends a transaction or a rule. A directive's block ends only at an empty
        // one, and a python block not even there.
        if is_blank_line(line) {
            match &mut state {
                State::InDirective(DirectiveBody::Python) => return state,
                State::InDirective(body) if body.takes_lines() && !line.is_empty() => {
                    body.end_comment();
                    return state;
                }
                _ => {}
            }
            self.finish(state);
            return State::Top;
        }
        let first = line.chars().next().unwrap_or(' ');
        if matches!(first, ';' | '#' | '*') {
            self.finish(state);
            return State::Top;
        }
        if is_blank(first) && first != '\r' {
            return self.indented(state, line_no, line);
        }
        self.finish(state);
        if has_stray_return(&self.file().content, line) {
            self.report(
                line_no,
                None,
                Problem::Unsupported(Unsupported::CONTROL_CHARACTER),
                None,
            );
            return State::Skipping;
        }
        if first.is_ascii_digit() {
            return match self.header(line_no, line) {
                Ok(draft) => State::InTransaction(draft),
                Err(p) => {
                    self.report(line_no, None, p, None);
                    State::Skipping
                }
            };
        }
        if matches!(first, '=' | '~') {
            return self.rule_header(line_no, line);
        }
        match self.directive(line_no, line) {
            Ok(body) => State::InDirective(body),
            Err(p) => {
                self.report(line_no, None, p, None);
                State::Skipping
            }
        }
    }

    /// `= QUERY` or `~ PERIOD  DESCRIPTION`. The query of an automated rule is not read (it is
    /// only an error when the rule is applied); the period of a periodic one is.
    fn rule_header(&mut self, line_no: u32, line: &str) -> State {
        let automated = line.starts_with('=');
        if !automated {
            let expression = period::header_expression(line.get(1..).unwrap_or(""));
            let problem = match period::judge(expression) {
                Verdict::Valid => None,
                Verdict::Invalid => Some(Problem::Invalid(
                    "A periodic rule needs a valid period expression.",
                )),
                Verdict::Unsettled => Some(Problem::Unsupported(Unsupported::PERIOD_EXPRESSION)),
            };
            if let Some(problem) = problem {
                self.report(line_no, None, problem, None);
                return State::Skipping;
            }
        }
        let ignored = if automated {
            Ignored::AutomatedRule
        } else {
            Ignored::PeriodicRule
        };
        let finding = Diagnostic::IgnoredSyntax(ignored).at(&self.file().name, line_no, None);
        self.load.out.findings.push((self.current, finding));
        // An automated rule has no year at all; a periodic one takes the `Y` directive's, or
        // else the current year.
        let lot_year = self.st.year.map_or(YearSource::Current, YearSource::Fixed);
        State::InRule(RuleDraft {
            mode: if automated {
                Mode::AutomatedRule
            } else {
                Mode::PeriodicRule
            },
            styles: Styles {
                shape_only: true,
                ..self.st.styles.clone()
            },
            comment_year: if automated {
                YearSource::Missing
            } else {
                lot_year
            },
            lot_year,
            has_posting: false,
        })
    }

    /// An indented line of a rule: a posting, or a comment (read once a posting is above it).
    fn rule_line(&mut self, mut rule: RuleDraft, line_no: u32, content: &str) -> State {
        let comment = if let Some(comment) = content.strip_prefix(';') {
            rule.has_posting.then(|| comment.to_string())
        } else {
            rule.has_posting = true;
            match parse_posting(content, &rule.styles, rule.lot_year, rule.mode) {
                Ok(posting) => posting.comment,
                Err(problem) => {
                    self.report(line_no, None, problem, Some(content));
                    None
                }
            }
        };
        if let Some(Err(problem)) = comment.map(|c| check_posting_comment(&c, rule.comment_year)) {
            self.report(line_no, None, problem, None);
        }
        State::InRule(rule)
    }

    fn header(&self, line_no: u32, line: &str) -> Parsed<TxDraft> {
        let mut cur = Cursor::new(line);
        let date = parse_date(&mut cur, self.st.year)?;
        if cur.eat('=') {
            parse_date(&mut cur, Some(date.year()))?;
        }
        if !cur.at_end() && !cur.peek().is_some_and(is_blank) {
            return invalid("Unexpected text after the date.");
        }
        cur.take_while(is_blank);
        let mut status = Status::Unmarked;
        if let Some(mark) = cur.peek().filter(|c| matches!(c, '*' | '!')) {
            cur.bump();
            status = if mark == '*' {
                Status::Cleared
            } else {
                Status::Pending
            };
            cur.take_while(is_blank);
        }
        if cur.eat('(') {
            let code = cur.take_while(|c| c != ')');
            if !cur.eat(')') {
                return invalid("A transaction code is not closed.");
            }
            let _ = code;
            cur.take_while(is_blank);
        }
        let rest = cur.rest();
        let (description, comment) = match rest.split_once(';') {
            Some((d, c)) => (d, Some(trim_blank(c).to_string())),
            None => (rest, None),
        };
        Ok(TxDraft {
            file: self.current,
            line: line_no,
            date,
            status,
            description: description.trim_end_matches(is_blank).to_string(),
            comment_lines: comment.into_iter().collect(),
            postings: Vec::new(),
            refused: false,
        })
    }

    /// A column-0 line that is not a transaction or a comment, nor what [`Lines`] takes itself.
    fn directive(&mut self, line_no: u32, line: &'a str) -> Parsed<DirectiveBody> {
        // A line that starts with two dashes is read and dropped, whatever follows.
        if line.starts_with("--") {
            return Ok(DirectiveBody::Plain);
        }
        let (word, rest) = split_directive(line);
        let arg = trim_blank(rest);
        let plain = Ok(DirectiveBody::Plain);
        match word {
            "P" => self.price_line(line_no, rest),
            w if w.starts_with('P') && w[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                self.price_line(line_no, &line[1..])
            }
            "D" => self
                .default_commodity(line_no, rest)
                .map(|()| DirectiveBody::Plain),
            "decimal-mark" => {
                let mark = arg.chars().next().and_then(Mark::of);
                let Some(mark) = mark else {
                    return invalid("decimal-mark takes `.` or `,`.");
                };
                self.st.styles.decimal_mark = Some(mark);
                self.record(Effect::DecimalMark(mark));
                plain
            }
            "commodity" => self.commodity(line_no, rest),
            "account" => self.account(rest),
            "alias" => self.alias(rest),
            "end" => self.end(rest),
            "apply" => self.apply(rest),
            "Y" | "year" => self.year(arg),
            w if w.starts_with('Y') && w[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                self.year(&line[1..])
            }
            w if w.starts_with("year") && w[4..].starts_with(|c: char| c.is_ascii_digit()) => {
                self.year(&line[4..])
            }
            "payee" => {
                // The name is what comes before a comment.
                if trim_blank(rest.split(';').next().unwrap_or("")).is_empty() {
                    return invalid("payee needs a name.");
                }
                Ok(DirectiveBody::Free)
            }
            "tag" => {
                // One word, then at most a comment.
                let name = rest.trim_start_matches(is_blank);
                let after = split_directive(name).1.trim_start_matches(is_blank);
                if name.is_empty() {
                    return invalid("tag needs a name.");
                }
                if !(after.is_empty() || after.starts_with(';')) {
                    return invalid("A tag name is one word.");
                }
                Ok(DirectiveBody::Free)
            }
            // These two need a space after the word, and take anything.
            "bucket" | "A" if rest.starts_with(' ') => plain,
            "bucket" | "A" => invalid("This directive needs an account."),
            "N" => {
                let mut cur = Cursor::new(rest);
                cur.take_while(is_blank);
                read_symbol(&mut cur)
                    .transpose()?
                    .ok_or(Problem::Invalid("N needs a commodity symbol."))?;
                plain
            }
            "C" => self.conversion_rate(rest).map(|()| DirectiveBody::Plain),
            // Any word that starts this way: the indented lines after it are code.
            w if w.starts_with("python") => Ok(DirectiveBody::Python),
            // Ledger's directives, which hledger reads and drops; any word that starts this way.
            w if [
                "assert", "capture", "check", "define", "eval", "expr", "value",
            ]
            .iter()
            .any(|d| w.starts_with(d)) =>
            {
                plain
            }
            _ => invalid("This line is not a transaction or a directive."),
        }
    }

    /// `C AMOUNT = AMOUNT`: checked only; what follows the second amount is not read.
    fn conversion_rate(&self, rest: &str) -> Parsed<()> {
        let mut cur = Cursor::new(rest);
        cur.take_while(is_blank);
        read_amount(&mut cur, &self.st.styles, Default::Ignore)?;
        cur.take_while(is_blank);
        if !cur.eat('=') {
            return invalid("C needs an `=` between its two amounts.");
        }
        cur.take_while(is_blank);
        read_amount(&mut cur, &self.st.styles, Default::Ignore)?;
        Ok(())
    }

    /// `alias OLD = NEW` on one line. A plain name with no `=` reads on: see [`Item::PlainAlias`].
    fn alias(&mut self, rest: &str) -> Parsed<DirectiveBody> {
        let text = rest.trim_start_matches(is_blank);
        if rest.is_empty() || text.starts_with('=') {
            return invalid("An alias needs something before the `=`.");
        }
        const MAX_REGEX_ALIASES: usize = 256;
        let parsed = parse_alias(rest)?;
        if matches!(parsed, Alias::Regex { .. })
            && self.st.aliases.regex_count() >= MAX_REGEX_ALIASES
        {
            return Err(Problem::Unsupported(Unsupported::ALIAS_TOO_LARGE));
        }
        self.st.aliases.push(parsed);
        Ok(DirectiveBody::Plain)
    }

    /// `end ...`. What may follow depends on the word.
    fn end(&mut self, rest: &str) -> Parsed<DirectiveBody> {
        let plain = Ok(DirectiveBody::Plain);
        let name = rest.trim_start_matches(is_blank);
        let comment_or_nothing = |t: &str| {
            let t = t.trim_start_matches(is_blank);
            t.is_empty() || t.starts_with(COMMENT_MARKS)
        };
        if let Some(after) = name.strip_prefix("aliases") {
            if !comment_or_nothing(after) {
                return invalid("Unexpected text after end aliases.");
            }
            self.st.aliases.clear();
            return plain;
        }
        if let Some(after) = name.strip_prefix("tag") {
            if !trim_blank(after).is_empty() {
                return invalid("Unexpected text after end tag.");
            }
            return plain;
        }
        if let Some(after) = name
            .strip_prefix("apply")
            .filter(|a| a.starts_with(is_blank))
        {
            let word = after.trim_start_matches(is_blank);
            if let Some(after) = word.strip_prefix("account") {
                if !comment_or_nothing(after) {
                    return invalid("Unexpected text after end apply account.");
                }
                if !self.st.parents.pop() {
                    return invalid("end apply account without apply account.");
                }
                return plain;
            }
            // With single spaces, none of these three reads what follows its words. Apart by
            // other blanks, only `tag` is known, and nothing may follow it.
            let literal = [" apply year", " apply fixed", " apply tag"]
                .iter()
                .any(|words| rest.starts_with(words));
            let bare_tag = word
                .strip_prefix("tag")
                .is_some_and(|after| trim_blank(after).is_empty());
            if literal || bare_tag {
                return plain;
            }
        }
        invalid("Unknown end directive.")
    }

    fn year(&mut self, arg: &str) -> Parsed<DirectiveBody> {
        let arg = trim_blank(arg.split(COMMENT_MARKS).next().unwrap_or(""));
        if arg.len() < 4 || !arg.chars().all(|c| c.is_ascii_digit()) {
            return invalid("Y takes a year of at least four digits.");
        }
        self.st.year = Some(arg.parse().or(invalid("Y takes a year."))?);
        Ok(DirectiveBody::Plain)
    }

    /// `apply account NAME`, `apply year YEAR`, `apply fixed ...`, `apply tag ...`. Only
    /// `account` may have more than one blank before it.
    fn apply(&mut self, rest: &str) -> Parsed<DirectiveBody> {
        let plain = Ok(DirectiveBody::Plain);
        if let Some(name) = rest.trim_start_matches(is_blank).strip_prefix("account") {
            if !(name.is_empty() || name.starts_with(is_blank)) {
                return invalid("apply account needs a blank before the account.");
            }
            let name = name.trim_start_matches(is_blank);
            if name.is_empty() {
                return invalid("apply account needs an account.");
            }
            // Two blanks end the name, and so does one with nothing after it.
            if name.ends_with(is_blank) || find_double_blank(name).is_some() {
                return invalid("Unexpected text after the account.");
            }
            self.st.parents.push(&account_name(name))?;
            return plain;
        }
        let one_space = rest.strip_prefix(' ').filter(|r| !r.starts_with(is_blank));
        match one_space {
            Some(r) if r.starts_with("fixed") || r.starts_with("tag") => plain,
            Some(r) if r.starts_with("year") => self.year(&r[4..]),
            _ => invalid("This apply directive is not known."),
        }
    }

    /// A `P` line: kept for `value`; raw output does not show prices.
    fn price_line(&mut self, line_no: u32, rest: &str) -> Parsed<DirectiveBody> {
        let price = self.price_directive(line_no, rest)?;
        self.load.out.prices.push(price);
        Ok(DirectiveBody::Plain)
    }

    /// `P DATE [TIME] COMMODITY AMOUNT`. The time of day is read and ignored.
    fn price_directive(&self, line_no: u32, rest: &str) -> Parsed<Price> {
        let mut cur = Cursor::new(rest);
        cur.take_while(is_blank);
        let date = parse_date(&mut cur, self.st.year)?;
        if cur.take_while(is_blank).is_empty() {
            return invalid("A space was expected after the date.");
        }
        if cur.peek().is_some_and(|c| c.is_ascii_digit()) {
            time_of_day(&mut cur)?;
            if cur.take_while(is_blank).is_empty() {
                return invalid("A space was expected after the time.");
            }
        }
        let Some(symbol) = read_symbol(&mut cur).transpose()? else {
            return invalid("A commodity symbol was expected.");
        };
        if !cur.peek().is_some_and(is_blank) {
            return invalid("A space was expected after the commodity.");
        }
        cur.take_while(is_blank);
        let price = read_amount(&mut cur, &self.st.styles, Default::Apply)?;
        // The reference tool reads what follows as a price, a lot or a label and lists it.
        cur.skip_blanks();
        if matches!(cur.peek(), Some('@' | '{' | '[' | '(')) {
            return Err(Problem::Unsupported(Unsupported::PRICE_ANNOTATION));
        }
        let places = if price.named {
            price.quantity.places()
        } else {
            price.quantity.places().max(self.st.styles.default_places)
        };
        Ok(Price {
            date,
            from: symbol,
            to: price.commodity,
            listed: price.quantity.padded_to(places),
            rate: price.quantity,
            file: self.file().name.clone(),
            line: line_no,
        })
    }

    /// [`sample_mark`] with the marks in force, noted for when the file is read again.
    fn sample(
        &mut self,
        line: u32,
        text: &'a str,
        trailing_ok: bool,
        format_of: Option<&Rc<str>>,
    ) -> Parsed<(Rc<str>, Sample)> {
        let symbol = format_of.map(|symbol| &**symbol);
        let sample = sample_mark(&self.st.styles, text, trailing_ok, symbol)?;
        let commodity: Rc<str> = sample.commodity.as_str().into();
        self.record(Effect::Sample {
            commodity: Rc::clone(&commodity),
            line,
            text,
            trailing_ok,
            bare: sample.bare,
            format_of: format_of.map(Rc::clone),
        });
        Ok((commodity, sample))
    }

    fn default_commodity(&mut self, line_no: u32, rest: &'a str) -> Parsed<()> {
        let text = rest.split(';').next().unwrap_or("");
        // Text after the amount is not read.
        let (commodity, sample) = self.sample(line_no, text, true, None)?;
        let Sample {
            mark, places, bare, ..
        } = sample;
        self.st.styles.default_commodity = Some((Rc::clone(&commodity), mark));
        self.st.styles.default_places = places;
        if let Some(mark) = mark {
            self.record(Effect::Default {
                commodity,
                mark,
                bare,
            });
        }
        Ok(())
    }

    fn commodity(&mut self, line_no: u32, rest: &'a str) -> Parsed<DirectiveBody> {
        // Only the start is trimmed: a symbol keeps every blank but a space or a tab, a carriage
        // return that ends the file included.
        let arg = rest.split(';').next().unwrap_or("");
        let arg = arg.trim_start_matches(is_blank);
        if arg.is_empty() {
            return invalid("commodity needs a symbol or an amount.");
        }
        // A lone `,` is a commodity symbol; a mark is part of a number only before a digit.
        let starts_number = arg.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+'))
            || (arg.starts_with(['.', ',']) && arg[1..].starts_with(|c: char| c.is_ascii_digit()));
        let quoted_then_number = {
            let mut c = Cursor::new(arg);
            matches!(read_symbol(&mut c), Some(Ok(_))) && {
                c.take_while(is_blank);
                !c.at_end()
            }
        };
        if starts_number || quoted_then_number {
            let (commodity, sample) = self.sample(line_no, arg, false, None)?;
            self.declare_mark(commodity, sample.mark, sample.bare);
            return Ok(DirectiveBody::Plain);
        }
        let mut cur = Cursor::new(arg);
        let symbol = read_symbol(&mut cur)
            .transpose()?
            .ok_or(Problem::Invalid("commodity needs a symbol."))?;
        Ok(DirectiveBody::Commodity {
            symbol: symbol.into(),
            mark: None,
            bare: false,
        })
    }

    fn account(&mut self, rest: &str) -> Parsed<DirectiveBody> {
        let rest = rest.trim_start_matches(is_blank);
        if rest.is_empty() {
            return invalid("account needs a name.");
        }
        let (name, after) = match find_double_blank(rest) {
            Some(i) => (&rest[..i], trim_blank(&rest[i..])),
            None => (rest, ""),
        };
        // The brackets that make a posting virtual do not belong to a declared name.
        if name.starts_with(['(', '[']) {
            return invalid("A declared account cannot be virtual.");
        }
        let name = self.full_account(&account_name(name))?;
        let mut typed = false;
        if !after.is_empty() {
            let Some(comment) = after.strip_prefix(';') else {
                return invalid("Unexpected text after the account name.");
            };
            typed = self.account_comment(&name, comment)?;
        }
        Ok(DirectiveBody::Account((!typed).then_some(name)))
    }

    /// `type:` tags on an account: the first one counts; its value must be a known type.
    /// Whether this part of the comment had one.
    fn account_comment(&mut self, account: &str, comment: &str) -> Parsed<bool> {
        let Some((_, value)) = tags(comment).into_iter().find(|(n, _)| *n == "type") else {
            return Ok(false);
        };
        let lower = value.to_lowercase();
        if !ACCOUNT_TYPES.contains(&lower.as_str()) {
            return invalid("This account type is not one the reference tool knows.");
        }
        if lower == "v" || lower == "conversion" {
            // One copy of the name, however many lines declare it.
            let name = match self.st.conversion_accounts.names.get(account) {
                Some(name) => Rc::clone(name),
                None => Rc::from(account),
            };
            self.record(Effect::Conversion(Rc::clone(&name)));
            self.st.conversion_accounts.insert(name);
        }
        Ok(true)
    }

    /// The account with `apply account` parents and aliases applied (aliases see the parents).
    /// Its length is charged to the load's budget, so the names of a load stay bounded.
    fn full_account(&mut self, name: &str) -> Parsed<String> {
        // A name past what is left is refused whatever follows it: it is charged its length, and
        // so is the first alias. Saying so before the prefix is copied (and hashed, with aliases)
        // for every posting keeps a refused journal of short postings under a 64 KiB prefix from
        // costing 7 GB of copying per MB, also when what is left is between the prefix and the name.
        if self.st.parents.joined_len(name) > self.load.out.work_budget {
            return Err(Problem::Unsupported(if self.st.aliases.is_empty() {
                Unsupported::ACCOUNT_TOO_LARGE
            } else {
                Unsupported::ALIAS_TOO_LARGE
            }));
        }
        let prefixed = self.st.parents.join(name);
        let full = self
            .st
            .aliases
            .resolve(prefixed, &mut self.load.out.work_budget)?;
        charge(
            &mut self.load.out.work_budget,
            full.len(),
            Unsupported::ACCOUNT_TOO_LARGE,
        )?;
        Ok(full)
    }

    fn indented(&mut self, state: State, line_no: u32, line: &'a str) -> State {
        let content = line.trim_start_matches(is_blank);
        if has_stray_return(&self.file().content, line) {
            self.report(
                line_no,
                None,
                Problem::Unsupported(Unsupported::CONTROL_CHARACTER),
                None,
            );
            return Self::mark_refused(state);
        }
        match state {
            State::Skipping => state,
            State::Top => {
                if !content.starts_with([';', '#', '*']) {
                    self.report(
                        line_no,
                        None,
                        Problem::Invalid("An indented line outside a transaction."),
                        None,
                    );
                }
                State::Top
            }
            State::InDirective(body) => self.directive_line(body, line_no, content),
            // A status mark with nothing after it is no posting: it ends the transaction or the
            // rule, and is a comment line (spec/hledger/posting-star-line.md).
            State::InRule(_) if is_lone_star(content) => State::Top,
            State::InTransaction(_) if is_lone_star(content) => {
                self.finish(state);
                State::Top
            }
            State::InRule(rule) => self.rule_line(rule, line_no, content),
            State::InTransaction(mut tx) => {
                if let Some(comment) = content.strip_prefix(';') {
                    match tx.postings.last_mut() {
                        Some(posting) => {
                            if let Err(p) =
                                check_posting_comment(comment, YearSource::Fixed(tx.date.year()))
                            {
                                self.report(line_no, None, p, None);
                                tx.refused = true;
                            }
                            posting.comment_lines.push(trim_blank(comment).to_string());
                        }
                        None => tx.comment_lines.push(trim_blank(comment).to_string()),
                    }
                } else {
                    self.posting(&mut tx, line_no, line, content);
                }
                State::InTransaction(tx)
            }
        }
    }

    fn directive_line(&mut self, mut body: DirectiveBody, line_no: u32, content: &'a str) -> State {
        if let Some(comment) = content.strip_prefix(';') {
            if let DirectiveBody::Account(open) = &mut body
                && let Some(name) = open
            {
                match self.account_comment(name, comment) {
                    Ok(false) => {}
                    Ok(true) => *open = None,
                    Err(p) => self.report(line_no, None, p, None),
                }
            }
            return State::InDirective(body);
        }
        body.end_comment();
        if content.starts_with(['#', '*']) {
            return State::InDirective(body);
        }
        if let (DirectiveBody::Commodity { symbol, mark, bare }, Some(format)) =
            (&mut body, content.strip_prefix("format"))
        {
            let sample = if format.starts_with(is_blank) {
                self.sample(line_no, format, false, Some(symbol))
            } else {
                invalid("A blank was expected after format.")
            };
            match sample {
                Ok((_, sample)) => (*mark, *bare) = (sample.mark, sample.bare),
                Err(p) => self.report(line_no, None, p, None),
            }
            return State::InDirective(body);
        }
        match body {
            DirectiveBody::Account(_)
            | DirectiveBody::Commodity { .. }
            | DirectiveBody::Python
            | DirectiveBody::Free => State::InDirective(body),
            DirectiveBody::Plain => {
                self.report(
                    line_no,
                    None,
                    Problem::Invalid("This directive takes no indented lines."),
                    None,
                );
                State::Skipping
            }
        }
    }

    fn mark_refused(state: State) -> State {
        match state {
            State::InTransaction(mut tx) => {
                tx.refused = true;
                State::InTransaction(tx)
            }
            other => other,
        }
    }

    fn posting(&mut self, tx: &mut TxDraft, line_no: u32, line: &str, content: &str) {
        let parsed = parse_posting(
            content,
            &self.st.styles,
            YearSource::Fixed(tx.date.year()),
            Mode::Transaction,
        );
        let p = match parsed {
            Ok(p) => p,
            Err(problem) => {
                self.report(line_no, None, problem, Some(content));
                tx.refused = true;
                return;
            }
        };
        let assertion = p.assertion.map(|written| {
            let indent = line.get(..line.len() - content.len()).unwrap_or("");
            let before = content.get(..written.offset).unwrap_or("");
            Assertion {
                column: column_after(indent, before),
                written,
            }
        });
        if let Some(Err(problem)) = p
            .comment
            .as_deref()
            .map(|c| check_posting_comment(c, YearSource::Fixed(tx.date.year())))
        {
            self.report(line_no, None, problem, None);
            tx.refused = true;
        }
        let account = match self.full_account(&p.account) {
            Ok(account) => account,
            Err(problem) => {
                self.report(line_no, None, problem, None);
                tx.refused = true;
                return;
            }
        };
        tx.postings.push(PostingDraft {
            account,
            kind: p.kind,
            line: line_no,
            assertion,
            layout: PostingLayout {
                line: line_no,
                account_end: p.account_end,
                amount: p.amount_span,
            },
            comment_lines: p
                .comment
                .map(|c| trim_blank(&c).to_string())
                .into_iter()
                .collect(),
            amount: p.amount,
        });
    }

    fn is_conversion_account(&self, account: &str) -> bool {
        if self.st.conversion_accounts.names.is_empty() {
            return conversion_name().is_match(account);
        }
        self.st.conversion_accounts.covers(account)
    }

    /// End of a transaction: keep it for the tree's walk, unless a line of it was refused.
    fn finish(&mut self, state: State) {
        match state {
            State::InTransaction(tx) if !tx.refused => self.done.push(tx),
            State::InDirective(DirectiveBody::Commodity { symbol, mark, bare }) => {
                self.declare_mark(symbol, mark, bare);
            }
            _ => {}
        }
    }

    /// End of the tree: balance its transactions and walk its postings (see `walk`), report what
    /// that finds, and keep the transactions. The findings come in hledger's order: what the
    /// lines gave, then the problems of plain transactions, then the walk's.
    fn conclude(&mut self) {
        let mut done = std::mem::take(&mut self.done);
        // Only now: a declaration further down the tree covers the transactions above it.
        let conversion: Vec<Vec<bool>> = done
            .iter()
            .map(|tx| {
                let postings = tx.postings.iter();
                postings
                    .map(|p| self.is_conversion_account(&p.account))
                    .collect()
            })
            .collect();
        // Which postings `--cost` drops is decided on the transaction as written, so the plan is
        // made from the drafts before the walk balances them.
        let (plans, mut txs): (Vec<cost::Plan>, Vec<Tx>) = done
            .iter_mut()
            .zip(&conversion)
            .map(|(tx, flags)| {
                let assignment = tx
                    .postings
                    .iter()
                    .any(|p| p.assertion.is_some() && p.amount.is_none());
                let drafts = drafts_of(tx, flags);
                let plan = cost::plan(&drafts, assignment);
                let info = tx
                    .postings
                    .iter_mut()
                    .map(|p| PostingInfo {
                        account: p.account.clone(),
                        line: p.line,
                        date: posting_date(&p.comment_lines, tx.date.year()),
                        assertion: p.assertion.take(),
                    })
                    .collect();
                let walked = Tx {
                    file: tx.file,
                    date: tx.date,
                    line: tx.line,
                    dropped: false,
                    info,
                    drafts,
                };
                (plan, walked)
            })
            .unzip();
        let issues = walk::process(&mut txs, self.reported == 0);
        let files = self.load.files;
        let out = &mut *self.load.out;
        out.findings.reserve(issues.len());
        for (file, issue) in issues {
            let finding = issue_finding(&files[file].name, issue);
            out.findings.push((file, finding));
        }
        // A dropped transaction leaves a little unused room, which is cheaper than regrowing.
        out.transactions.reserve(txs.len());
        out.layouts.reserve(txs.len());
        for ((tx, walked), plan) in done.into_iter().zip(txs).zip(plans) {
            if walked.dropped {
                continue;
            }
            let count = tx.postings.len();
            let mut lines = Vec::with_capacity(count);
            let mut layouts = Vec::with_capacity(count);
            let mut postings = Vec::with_capacity(count);
            let mut exact_postings = Vec::with_capacity(count);
            for (((p, d), info), &tagged) in tx
                .postings
                .into_iter()
                .zip(walked.drafts)
                .zip(&walked.info)
                .zip(&plan.tagged)
            {
                // The public amounts are made from a borrow, then the amounts move into `Exact`.
                let amounts = d.amounts.unwrap_or_default();
                let reported = amounts.iter().map(report_amount).collect();
                lines.push(p.line);
                layouts.push(p.layout);
                exact_postings.push(ExactPosting {
                    date: info.date.unwrap_or(tx.date),
                    amounts,
                    conversion_tagged: tagged
                        || p.comment_lines
                            .iter()
                            .any(|c| tags(c).iter().any(|(n, _)| *n == "_conversion-posting")),
                });
                postings.push(Posting {
                    account: p.account,
                    kind: p.kind,
                    comment: join_comment(&p.comment_lines),
                    amounts: reported,
                    flag: None,
                    line: None,
                });
            }
            let exact = Exact {
                date: tx.date,
                postings: exact_postings,
                cost_refused: plan.refused,
            };
            out.layouts.push(layouts);
            let transaction = Transaction {
                date: tx.date.to_string(),
                status: tx.status,
                flag: None,
                payee: None,
                description: tx.description,
                comment: join_comment(&tx.comment_lines),
                source: Source {
                    file: files[tx.file].name.clone(),
                    line: tx.line,
                },
                postings,
            };
            let rows = flat::rows(&transaction, &exact, &lines);
            out.transactions.push((transaction, exact, rows, tx.date));
        }
    }
}

/// The drafts balancing starts from: the postings as written. The written amounts move into
/// them, since nothing reads them on the posting afterwards.
fn drafts_of(tx: &mut TxDraft, conversion_flags: &[bool]) -> Vec<Draft> {
    tx.postings
        .iter_mut()
        .zip(conversion_flags)
        .map(|(p, &conversion_account)| Draft {
            kind: p.kind,
            conversion_account,
            amounts: p.amount.take().map(|a| vec![a]),
        })
        .collect()
}

/// An amount as the public model reports it: quantities rounded to ten places.
pub(crate) fn report_amount(a: &WrittenAmount) -> Amount {
    Amount {
        commodity: a.commodity.clone(),
        quantity: a.quantity.output(),
        cost: a.cost.as_ref().map(|c| {
            let rounded = c.value.rounded(crate::decimal::OUTPUT_PLACES);
            // An inferred unit price loses its trailing zeros when its exact value fits in ten
            // places; otherwise it keeps all ten (inferred-prices.md).
            let exact = c.value.normalized().places() <= crate::decimal::OUTPUT_PLACES;
            let value = if c.inferred_unit && exact {
                rounded.normalized()
            } else {
                rounded
            };
            let amount = Quantity {
                commodity: c.commodity.clone(),
                quantity: value.to_string(),
            };
            match c.kind {
                CostKind::Unit => Cost::Unit { amount },
                CostKind::Total => Cost::Total { amount },
            }
        }),
        lot: a.lot.as_ref().map(|l| Lot {
            cost: l.cost.as_ref().map(|c| to_quantity(&c.commodity, &c.value)),
            date: l.date.clone(),
            label: l.label.clone(),
        }),
    }
}

/// `HH:MM` or `HH:MM:SS`, 24-hour, two digits each.
fn time_of_day(cur: &mut Cursor) -> Parsed<()> {
    fn part(cur: &mut Cursor, max: u32) -> Parsed<()> {
        let digits = cur.take_while(|c| c.is_ascii_digit());
        match digits.parse::<u32>() {
            Ok(v) if digits.len() == 2 && v <= max => Ok(()),
            _ => invalid("This is not a valid time."),
        }
    }
    part(cur, 23)?;
    if !cur.eat(':') {
        return invalid("This is not a valid time.");
    }
    part(cur, 59)?;
    if cur.eat(':') {
        part(cur, 59)?;
    }
    Ok(())
}

/// The 1-based column after `indent` and `before`, as the reference tool counts: a tab moves to
/// the next multiple of eight.
fn column_after(indent: &str, before: &str) -> u32 {
    let mut column = 0u32;
    for c in indent.chars().chain(before.chars()) {
        column = if c == '\t' {
            column.saturating_add(8) / 8 * 8
        } else {
            column.saturating_add(1)
        };
    }
    column.saturating_add(1)
}
