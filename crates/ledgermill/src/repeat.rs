//! Reading a file again: what an `include` of a file already read does to the marks, and which of
//! its number samples hledger now refuses (spec/includes.md, "Reading a file again").
//!
//! hledger reads the file and what it includes once more, in order, with the marks then in force.
//! Its transactions and prices count once here, so what is left to do is to judge each
//! `commodity`, `format` and `D` sample again and to leave the marks behind. Reading them again
//! line by line would take 2^n steps when n files each include the next twice.
//!
//! # The algorithm
//!
//! The first reading of a file records its [`Effect`]s in order. A sample is bare when it writes
//! no symbol: it gives `D`'s commodity and mark, whatever `D` is in force. A file whose effects,
//! those of the files it includes among them, hold a bare sample is not summarised: each reading
//! of it walks the effects in order with the real marks, at the cost of every sample's text.
//!
//! One declarations file with a bare sample may be named by every other file of a set, so a walk
//! that refused nothing is remembered with its [`Circumstances`], and the same ones cost 1: if
//! it changed a commodity mark, the marks are no longer those it remembers. What still costs the
//! whole walk each time is a set that changes a commodity mark between the readings, and files
//! that include each other twice, whose walk takes 2^n steps: the budget ends both.
//!
//! In any other file, reading a sample again can only refuse it: a sample that is accepted
//! always gives the same mark, the one written in it. So the marks the file leaves behind never
//! depend on what was in force, and whether its samples pass depends, per commodity, on three
//! marks at entry: `decimal-mark`, `D`'s and that commodity's.
//! Each is none, point or comma: 27 states, a bit each. A [`Summary`] holds, per commodity, the
//! states in which every sample of the file and of those it includes passes, and the mark left
//! behind. A `decimal-mark` or `D` of a file hides the caller's until the file ends; a commodity
//! mark stays.
//!
//! A summary is made when a file is first named again, by walking its effects forwards and adding
//! the summaries already made of the files it includes. An included file without one has been
//! named once only (the second reading of a file makes its summary), so one walk goes through no
//! file twice, however often files include each other. Reading the file again is then checking
//! each commodity's state and writing its mark: replaying it in a state already judged costs no
//! more than that. When a state is not accepted, one more walk in that state finds the first
//! refused sample, going only into the included files that hold one.
//!
//! All of it is charged to a budget of the load.

use crate::alias::charge;
use crate::amount::{Styles, precedence, sample_mark};
use crate::number::Mark;
use crate::problem::{Parsed, Problem, Unsupported};
use foldhash::{HashMap, HashSet};
use std::rc::Rc;

/// Something a file does that counts again when a directive names it a second time.
pub(crate) enum Effect<'a> {
    /// A `commodity` sample, `format` line or `D` sample that was accepted. `text` and
    /// `trailing_ok` are what [`sample_mark`] judged.
    Sample {
        commodity: Rc<str>,
        line: u32,
        text: &'a str,
        trailing_ok: bool,
        bare: bool,
        /// The symbol of the directive, for a `format` line.
        format_of: Option<Rc<str>>,
    },
    /// A `decimal-mark` directive.
    DecimalMark(Mark),
    /// A `D` directive. If `bare`, a walk takes what its sample gives there instead.
    Default {
        commodity: Rc<str>,
        mark: Mark,
        bare: bool,
    },
    /// A `commodity` directive's decimal mark; `None` when it gives none, which clears an
    /// earlier one. If `bare`, a walk takes what the directive's last sample gives there instead.
    Mark {
        commodity: Rc<str>,
        mark: Option<Mark>,
        bare: bool,
    },
    /// An account declared as a conversion account.
    Conversion(Rc<str>),
    /// Another file, read from here.
    Included(usize),
}

impl Effect<'_> {
    /// What one reading of it costs the budget: the bytes it may look at.
    fn cost(&self) -> usize {
        match self {
            Self::Sample {
                commodity, text, ..
            } => commodity.len() + text.len() + 1,
            Self::Mark {
                commodity: name, ..
            }
            | Self::Conversion(name) => name.len() + 1,
            Self::DecimalMark(_) | Self::Default { .. } | Self::Included(_) => 1,
        }
    }
}

/// A sample that reading a file again refuses.
pub(crate) struct Refused {
    pub file: usize,
    pub line: u32,
    pub problem: Problem,
}

const MARKS: [Option<Mark>; 3] = [None, Some(Mark::Point), Some(Mark::Comma)];
const ANY_STATE: u32 = (1 << 27) - 1;

fn code(mark: Option<Mark>) -> usize {
    match mark {
        None => 0,
        Some(Mark::Point) => 1,
        Some(Mark::Comma) => 2,
    }
}

/// The bit of the state where `decimal-mark`, `D` and the commodity give these marks.
fn state(decimal: Option<Mark>, default: Option<Mark>, commodity: Option<Mark>) -> u32 {
    let index = code(decimal) + 3 * code(default) + 9 * code(commodity);
    1 << index
}

/// The states `accepts` is true of.
fn states(accepts: impl Fn(Option<Mark>, Option<Mark>, Option<Mark>) -> bool) -> u32 {
    let mut found = 0;
    for decimal in MARKS {
        for default in MARKS {
            for commodity in MARKS {
                if accepts(decimal, default, commodity) {
                    found |= state(decimal, default, commodity);
                }
            }
        }
    }
    found
}

/// What reading a file does for one commodity.
#[derive(Clone, Copy)]
struct Rule {
    /// The entry states in which its samples pass.
    accepted: u32,
    /// The mark it leaves, if it declares the commodity.
    left: Option<Option<Mark>>,
}

const NO_RULE: Rule = Rule {
    accepted: ANY_STATE,
    left: None,
};

/// What reading a file again does, included files and all.
pub(crate) struct Summary {
    rules: Vec<(Rc<str>, Rule)>,
    conversions: Vec<Rc<str>>,
}

impl Summary {
    /// The commodity marks left behind.
    pub fn marks(&self) -> impl Iterator<Item = (&str, Option<Mark>)> {
        let rules = self.rules.iter();
        rules.filter_map(|(name, rule)| Some((&**name, rule.left?)))
    }

    /// The conversion accounts declared.
    pub fn conversions(&self) -> &[Rc<str>] {
        &self.conversions
    }

    fn cost(&self) -> usize {
        let rules = self.rules.iter().map(|(name, _)| name.len() + 1);
        let conversions = self.conversions.iter().map(|name| name.len() + 1);
        rules.chain(conversions).sum()
    }

    /// Whether no sample is refused with these marks in force.
    fn accepts(&self, local: Local, mark_of: impl Fn(&str) -> Option<Mark>) -> bool {
        self.rules.iter().all(|(name, rule)| {
            rule.accepted == ANY_STATE
                || rule.accepted & state(local.decimal, local.default, mark_of(name)) != 0
        })
    }
}

/// The `decimal-mark` and `D` marks declared so far by the file being walked or those above it;
/// `None` leaves the caller's.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Local {
    decimal: Option<Mark>,
    default: Option<Mark>,
}

/// A [`Summary`] being made.
#[derive(Default)]
struct Builder {
    rules: HashMap<Rc<str>, Rule>,
    conversions: HashSet<Rc<str>>,
    /// Counts the changes of the marks left.
    version: u64,
    /// Included files that added nothing, and in what circumstances: they add nothing again.
    settled: HashMap<usize, (Local, u64)>,
}

impl Builder {
    /// `accepts` is about the marks where the requirement stands, after what was declared before.
    fn require(
        &mut self,
        commodity: &Rc<str>,
        accepts: impl Fn(Option<Mark>, Option<Mark>, Option<Mark>) -> bool,
    ) {
        let rule = self.rules.entry(Rc::clone(commodity)).or_insert(NO_RULE);
        let left = rule.left;
        rule.accepted &=
            states(|decimal, default, mark| accepts(decimal, default, left.unwrap_or(mark)));
    }

    fn leave(&mut self, commodity: &Rc<str>, mark: Option<Mark>) {
        let rule = self.rules.entry(Rc::clone(commodity)).or_insert(NO_RULE);
        if rule.left != Some(mark) {
            rule.left = Some(mark);
            self.version += 1;
        }
    }

    /// Adds an included file that has its summary.
    fn add(
        &mut self,
        child: usize,
        summary: &Summary,
        local: Local,
        budget: &mut usize,
    ) -> Parsed<()> {
        if self.settled.get(&child) == Some(&(local, self.version)) {
            return charge(budget, 1, Unsupported::INCLUDE_LIMIT);
        }
        charge(budget, summary.cost(), Unsupported::INCLUDE_LIMIT)?;
        let before = self.version;
        for (name, theirs) in &summary.rules {
            if theirs.accepted != ANY_STATE {
                self.require(name, |decimal, default, mark| {
                    let there = state(local.decimal.or(decimal), local.default.or(default), mark);
                    theirs.accepted & there != 0
                });
            }
            if let Some(mark) = theirs.left {
                self.leave(name, mark);
            }
        }
        self.conversions
            .extend(summary.conversions.iter().map(Rc::clone));
        if before == self.version {
            self.settled.insert(child, (local, before));
        }
        Ok(())
    }

    fn finish(self) -> Summary {
        Summary {
            rules: self.rules.into_iter().collect(),
            conversions: self.conversions.into_iter().collect(),
        }
    }
}

/// All that decides what a walk of a file finds and does, its effects being fixed.
#[derive(PartialEq, Eq)]
struct Circumstances {
    /// The start file of the tree, which has its own conversion accounts and counts its own
    /// mark changes.
    start: usize,
    local: Local,
    /// `D`'s commodity.
    symbol: Option<Rc<str>>,
    /// [`Styles::mark_changes`].
    mark_changes: u64,
}

/// A file being walked, and the `D` in force there, its own or a caller's.
struct Walking<'e, 'a> {
    file: usize,
    rest: std::slice::Iter<'e, Effect<'a>>,
    local: Local,
    /// `D`'s commodity.
    symbol: Option<Rc<str>>,
}

/// What a walk found on its way.
#[derive(Default)]
struct Walked {
    /// The commodity marks declared, over those in force at entry.
    declared: HashMap<Rc<str>, Option<Mark>>,
    conversions: HashSet<Rc<str>>,
    refused: Option<Refused>,
}

impl Walked {
    /// What it leaves behind, as the summary of a file that has no other to give.
    fn summary(self) -> Summary {
        let rules = self.declared.into_iter().map(|(name, mark)| {
            let left = Some(mark);
            (name, Rule { left, ..NO_RULE })
        });
        Summary {
            rules: rules.collect(),
            conversions: self.conversions.into_iter().collect(),
        }
    }
}

/// The effects of the files of a load, and what has been worked out about them.
pub(crate) struct Repeats<'a> {
    effects: Vec<Vec<Effect<'a>>>,
    /// Whether the effects of a file, nested ones included, hold a bare sample.
    bare: Vec<bool>,
    summaries: Vec<Option<Rc<Summary>>>,
    /// For a file with a bare sample: those of its last walk that refused nothing.
    walked: Vec<Option<Circumstances>>,
    /// What reading files again may still cost.
    budget: usize,
}

impl<'a> Repeats<'a> {
    pub fn new(files: usize, budget: usize) -> Self {
        Self {
            effects: (0..files).map(|_| Vec::new()).collect(),
            bare: vec![false; files],
            summaries: vec![None; files],
            walked: (0..files).map(|_| None).collect(),
            budget,
        }
    }

    /// Notes the next effect of `file`, on its first reading.
    pub fn record(&mut self, file: usize, effect: Effect<'a>) {
        self.bare[file] |= match effect {
            Effect::Sample { bare, .. } => bare,
            Effect::Included(child) => self.bare[child],
            _ => false,
        };
        self.effects[file].push(effect);
    }

    /// Notes that `child` was read from `file`, if that does anything.
    pub fn record_include(&mut self, file: usize, child: usize) {
        if !self.effects[child].is_empty() {
            self.record(file, Effect::Included(child));
        }
    }

    /// Reads `file`, already read, again with the marks of `styles`, in the tree of `start`: what
    /// it leaves behind, and if `judge`, the first sample refused.
    pub fn read_again(
        &mut self,
        start: usize,
        file: usize,
        styles: &Styles,
        judge: bool,
    ) -> Parsed<(Rc<Summary>, Option<Refused>)> {
        if self.bare[file] {
            let default = styles.default_commodity.as_ref();
            let now = Circumstances {
                start,
                local: Local {
                    decimal: styles.decimal_mark,
                    default: styles.default_mark(),
                },
                symbol: default.map(|(symbol, _)| Rc::clone(symbol)),
                mark_changes: styles.mark_changes,
            };
            if self.walked[file].as_ref() == Some(&now) {
                charge(&mut self.budget, 1, Unsupported::INCLUDE_LIMIT)?;
                return Ok((Rc::new(Walked::default().summary()), None));
            }
            let mut walked = self.walk(file, styles, judge)?;
            let refused = walked.refused.take();
            // Without `judge` a refused sample goes unnoticed, so nothing is known.
            if judge && refused.is_none() {
                self.walked[file] = Some(now);
            }
            return Ok((Rc::new(walked.summary()), refused));
        }
        let summary = match &self.summaries[file] {
            Some(summary) => {
                charge(&mut self.budget, summary.cost(), Unsupported::INCLUDE_LIMIT)?;
                Rc::clone(summary)
            }
            // Making it is the price of this reading.
            None => {
                let summary = Rc::new(self.summarise(file)?);
                self.summaries[file] = Some(Rc::clone(&summary));
                summary
            }
        };
        let entry = Local {
            decimal: styles.decimal_mark,
            default: styles.default_mark(),
        };
        let mark_of = |name: &str| styles.commodity_marks.get(name).copied();
        let refused = if judge && !summary.accepts(entry, mark_of) {
            self.walk(file, styles, true)?.refused
        } else {
            None
        };
        Ok((summary, refused))
    }

    fn summarise(&mut self, root: usize) -> Parsed<Summary> {
        let Self {
            effects,
            summaries,
            budget,
            ..
        } = self;
        let mut built = Builder::default();
        // A stack of our own: include depth must not be call depth.
        let mut stack = vec![(effects[root].iter(), Local::default())];
        while let Some((rest, local)) = stack.last_mut() {
            let Some(effect) = rest.next() else {
                stack.pop();
                continue;
            };
            charge(budget, effect.cost(), Unsupported::INCLUDE_LIMIT)?;
            match effect {
                Effect::Sample {
                    commodity,
                    text,
                    trailing_ok,
                    ..
                } => {
                    // The sample depends on the one mark that precedence picks.
                    let passes = MARKS.map(|mark| {
                        let styles = Styles::with_decimal_mark(mark);
                        sample_mark(&styles, text, *trailing_ok, None).is_ok()
                    });
                    if passes != [true; 3] {
                        let local = *local;
                        built.require(commodity, |decimal, default, mark| {
                            passes[code(precedence(
                                local.decimal.or(decimal),
                                mark,
                                local.default.or(default),
                            ))]
                        });
                    }
                }
                Effect::DecimalMark(mark) => local.decimal = Some(*mark),
                Effect::Default { mark, .. } => local.default = Some(*mark),
                Effect::Mark {
                    commodity, mark, ..
                } => built.leave(commodity, *mark),
                Effect::Conversion(account) => {
                    built.conversions.insert(Rc::clone(account));
                }
                Effect::Included(child) => match &summaries[*child] {
                    Some(summary) => built.add(*child, summary, *local, budget)?,
                    None => {
                        let inherited = *local;
                        stack.push((effects[*child].iter(), inherited));
                    }
                },
            }
        }
        Ok(built.finish())
    }

    /// Reads `root` effect by effect with the marks of `styles`: what it declares, and if
    /// `judge`, the first sample refused, where the walk ends.
    fn walk(&mut self, root: usize, styles: &Styles, judge: bool) -> Parsed<Walked> {
        let Self {
            effects,
            summaries,
            budget,
            ..
        } = self;
        let mut walked = Walked::default();
        let mark_of = |declared: &HashMap<Rc<str>, Option<Mark>>, name: &str| {
            let own = declared.get(name).copied();
            own.unwrap_or_else(|| styles.commodity_marks.get(name).copied())
        };
        // What the last sample gave, for the directive of a bare one.
        let mut last: Option<(Rc<str>, Option<Mark>)> = None;
        let default = styles.default_commodity.as_ref();
        let mut stack = vec![Walking {
            file: root,
            rest: effects[root].iter(),
            local: Local {
                decimal: styles.decimal_mark,
                default: styles.default_mark(),
            },
            symbol: default.map(|(symbol, _)| Rc::clone(symbol)),
        }];
        while let Some(at) = stack.last_mut() {
            let Some(effect) = at.rest.next() else {
                stack.pop();
                continue;
            };
            charge(budget, effect.cost(), Unsupported::INCLUDE_LIMIT)?;
            match effect {
                Effect::Sample {
                    commodity,
                    line,
                    text,
                    trailing_ok,
                    bare,
                    format_of,
                } => {
                    let written = if *bare { "" } else { commodity };
                    let declared = mark_of(&walked.declared, written);
                    let in_force = precedence(at.local.decimal, declared, at.local.default);
                    let mut there = Styles::with_decimal_mark(in_force);
                    there.default_commodity = at
                        .symbol
                        .as_ref()
                        .map(|symbol| (Rc::clone(symbol), at.local.default));
                    let format_of = format_of.as_deref();
                    match sample_mark(&there, text, *trailing_ok, format_of) {
                        Ok(sample) => last = Some((sample.commodity.into(), sample.mark)),
                        Err(problem) => {
                            last = None;
                            if judge {
                                walked.refused = Some(Refused {
                                    file: at.file,
                                    line: *line,
                                    problem,
                                });
                                break;
                            }
                        }
                    }
                }
                Effect::DecimalMark(mark) => at.local.decimal = Some(*mark),
                Effect::Default {
                    commodity,
                    mark,
                    bare,
                } => {
                    let (symbol, mark) = match &last {
                        Some((symbol, mark)) if *bare => (symbol, *mark),
                        _ => (commodity, Some(*mark)),
                    };
                    at.symbol = Some(Rc::clone(symbol));
                    at.local.default = mark;
                }
                Effect::Mark {
                    commodity,
                    mark,
                    bare,
                } => {
                    let (name, mark) = match &last {
                        Some((name, mark)) if *bare => (name, *mark),
                        _ => (commodity, *mark),
                    };
                    walked.declared.insert(Rc::clone(name), mark);
                }
                Effect::Conversion(account) => {
                    walked.conversions.insert(Rc::clone(account));
                }
                Effect::Included(child) => {
                    let child = *child;
                    if let Some(summary) = &summaries[child] {
                        // Looking at it costs this much whether or not it has to be walked.
                        charge(budget, summary.cost(), Unsupported::INCLUDE_LIMIT)?;
                        let declared = &walked.declared;
                        if !judge || summary.accepts(at.local, |name| mark_of(declared, name)) {
                            for (name, mark) in summary.marks() {
                                walked.declared.insert(name.into(), mark);
                            }
                            let conversions = summary.conversions().iter();
                            walked.conversions.extend(conversions.map(Rc::clone));
                            continue;
                        }
                    }
                    let (local, symbol) = (at.local, at.symbol.clone());
                    stack.push(Walking {
                        file: child,
                        rest: effects[child].iter(),
                        local,
                        symbol,
                    });
                }
            }
        }
        Ok(walked)
    }
}
