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
//! The first reading of a file records its [`Effect`]s in order. Reading a sample again can only
//! refuse it: a sample that is accepted always gives the same mark, the one written in it. So the
//! marks a file leaves behind never depend on what was in force, and whether its samples pass
//! depends, per commodity, on three marks at entry: `decimal-mark`, `D`'s and that commodity's.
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
use foldhash::{HashMap, HashMapExt, HashSet};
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
    },
    /// A `decimal-mark` directive.
    DecimalMark(Mark),
    /// A `D` directive.
    DefaultMark(Mark),
    /// A `commodity` directive's decimal mark; `None` when it gives none, which clears an
    /// earlier one.
    Mark(Rc<str>, Option<Mark>),
    /// An account declared as a conversion account.
    Conversion(Rc<str>),
    /// Another file, read from here.
    Included(usize),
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

/// The effects of the files of a load, and what has been worked out about them.
pub(crate) struct Repeats<'a> {
    effects: Vec<Vec<Effect<'a>>>,
    summaries: Vec<Option<Rc<Summary>>>,
    /// What reading files again may still cost.
    budget: usize,
}

impl<'a> Repeats<'a> {
    pub fn new(files: usize, budget: usize) -> Self {
        Self {
            effects: (0..files).map(|_| Vec::new()).collect(),
            summaries: vec![None; files],
            budget,
        }
    }

    /// Notes the next effect of `file`, on its first reading.
    pub fn record(&mut self, file: usize, effect: Effect<'a>) {
        self.effects[file].push(effect);
    }

    /// Notes that `child` was read from `file`, if that does anything.
    pub fn record_include(&mut self, file: usize, child: usize) {
        if !self.effects[child].is_empty() {
            self.record(file, Effect::Included(child));
        }
    }

    /// Reads `file`, already read, again with the marks of `styles`: what it leaves behind, and
    /// if `judge`, the first sample refused.
    pub fn read_again(
        &mut self,
        file: usize,
        styles: &Styles,
        judge: bool,
    ) -> Parsed<(Rc<Summary>, Option<Refused>)> {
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
            self.first_refused(file, entry, styles)?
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
        } = self;
        let mut built = Builder::default();
        // A stack of our own: include depth must not be call depth.
        let mut stack = vec![(effects[root].iter(), Local::default())];
        while let Some((rest, local)) = stack.last_mut() {
            let Some(effect) = rest.next() else {
                stack.pop();
                continue;
            };
            let cost = match effect {
                Effect::Mark(name, _) | Effect::Conversion(name) => name.len() + 1,
                _ => 1,
            };
            charge(budget, cost, Unsupported::INCLUDE_LIMIT)?;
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
                        sample_mark(&styles, text, *trailing_ok).is_ok()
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
                Effect::DefaultMark(mark) => local.default = Some(*mark),
                Effect::Mark(commodity, mark) => built.leave(commodity, *mark),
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

    /// The first sample, in the order read, that `root` read with these marks refuses.
    fn first_refused(
        &mut self,
        root: usize,
        entry: Local,
        styles: &Styles,
    ) -> Parsed<Option<Refused>> {
        let Self {
            effects,
            summaries,
            budget,
        } = self;
        // The marks declared on the way, over those of `styles`.
        let mut declared: HashMap<Rc<str>, Option<Mark>> = HashMap::new();
        let mark_of = |declared: &HashMap<Rc<str>, Option<Mark>>, name: &str| {
            let own = declared.get(name).copied();
            own.unwrap_or_else(|| styles.commodity_marks.get(name).copied())
        };
        let mut stack = vec![(root, effects[root].iter(), entry)];
        while let Some((file, rest, local)) = stack.last_mut() {
            let Some(effect) = rest.next() else {
                stack.pop();
                continue;
            };
            charge(budget, 1, Unsupported::INCLUDE_LIMIT)?;
            match effect {
                Effect::Sample {
                    commodity,
                    line,
                    text,
                    trailing_ok,
                } => {
                    let mark = mark_of(&declared, commodity);
                    let in_force = precedence(local.decimal, mark, local.default);
                    let styles = Styles::with_decimal_mark(in_force);
                    if let Err(problem) = sample_mark(&styles, text, *trailing_ok) {
                        return Ok(Some(Refused {
                            file: *file,
                            line: *line,
                            problem,
                        }));
                    }
                }
                Effect::DecimalMark(mark) => local.decimal = Some(*mark),
                Effect::DefaultMark(mark) => local.default = Some(*mark),
                Effect::Mark(commodity, mark) => {
                    declared.insert(Rc::clone(commodity), *mark);
                }
                Effect::Conversion(_) => {}
                Effect::Included(child) => {
                    let child = *child;
                    if let Some(summary) = &summaries[child] {
                        // Looking at it costs this much whether or not it has to be walked.
                        charge(budget, summary.cost(), Unsupported::INCLUDE_LIMIT)?;
                        if summary.accepts(*local, |name| mark_of(&declared, name)) {
                            for (name, rule) in &summary.rules {
                                if let Some(mark) = rule.left {
                                    declared.insert(Rc::clone(name), mark);
                                }
                            }
                            continue;
                        }
                    }
                    let inherited = *local;
                    stack.push((child, effects[child].iter(), inherited));
                }
            }
        }
        Ok(None)
    }
}
