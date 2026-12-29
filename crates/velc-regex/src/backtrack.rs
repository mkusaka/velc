//! The matcher for expressions with back references.
//!
//! It tries all paths through the automaton one after another and keeps the
//! best match, which can take exponential time. A path that comes to the same
//! reference again with nothing changed is given up; musl walks it for ever.
//! musl takes the character ahead of a reference for one byte, and after a
//! return to an earlier choice it uses the width of another character. Here an
//! offset is always the one of the character, so characters of any width match.
use crate::{
    NOMATCH, SPACE,
    bounds::wins,
    buffer::Buf,
    capture::{ABSENT, Span},
    chars::{Cursor, Subject},
    matching::{Mode, UNSET, stamp, submatches},
    tnfa::{BACK_REFERENCE, Tnfa},
};

/// A choice to return to. Its tags are the last row of `Choices::tags`.
#[derive(Clone, Copy)]
struct Choice {
    state: u32,
    pos: isize,
    after: usize,
    next: u32,
    path: Path,
}

/// The references that the current path matched without going forward: a list
/// through `Search::turns`, from the last one back.
#[derive(Clone, Copy)]
struct Path {
    /// One more than the index of the last one, or zero.
    last: usize,
    /// How many are kept, with those of other paths.
    kept: usize,
    /// A reference went backwards, so characters can come again.
    back: bool,
}

impl Path {
    const START: Path = Path {
        last: 0,
        kept: 0,
        back: false,
    };
}

/// A reference that did not go forward, and where the search was before it. Its
/// tags and marks are the rows of the same number in `Search::old`.
#[derive(Clone, Copy)]
struct Turn {
    before: usize,
    state: u32,
    at: Cursor,
}

/// Rows of the tags and the marks of `Search`.
struct Rows {
    tags: Buf<isize>,
    passed: Buf<bool>,
}

struct Choices {
    list: Buf<Choice>,
    tags: Buf<isize>,
}

impl Choices {
    /// Saves a choice and returns its tags.
    fn push(&mut self, state: u32, search: &mut Search<'_, '_>) -> Result<&mut [isize], i32> {
        let Cursor {
            pos, after, next, ..
        } = search.at;
        self.list.push(Choice {
            state,
            pos,
            after,
            next,
            path: search.path,
        })?;
        search.saved = search.path.kept;
        let start = self.tags.len();
        self.tags.extend(&search.tags)?;
        self.tags.get_mut(start..).ok_or(SPACE)
    }

    fn pop(&mut self, search: &mut Search<'_, '_>) -> Option<u32> {
        let choice = self.list.pop()?;
        let start = self.tags.len().saturating_sub(search.tags.len());
        for (tag, saved) in search.tags.iter_mut().zip(self.tags.get(start..)?) {
            *tag = *saved;
        }
        self.tags.truncate(start);
        let at = &mut search.at;
        (at.pos, at.after, at.next) = (choice.pos, choice.after, choice.next);
        search.path = choice.path;
        search.saved = self.list.last().map_or(0, |c| c.path.kept);
        Some(choice.state)
    }
}

struct Search<'a, 'b> {
    tnfa: &'a Tnfa,
    subject: &'a mut Subject<'b>,
    at: Cursor,
    tags: Buf<isize>,
    spans: Buf<Span>,
    /// States that were passed with an empty back reference.
    passed: Buf<bool>,
    path: Path,
    /// How many turns the last choice needs.
    saved: usize,
    turns: Buf<Turn>,
    old: Rows,
}

/// Whether the row of `all` that starts at `start` is `row`.
fn equal<T: PartialEq>(all: &[T], start: usize, row: &[T]) -> bool {
    all.get(start..)
        .is_some_and(|old| old.iter().zip(row).all(|(a, b)| a == b))
}

impl Search<'_, '_> {
    fn back_reference(&self, state: u32) -> Option<(u32, u32)> {
        let t = self.tnfa.leaving(state).first()?;
        (t.assertions & BACK_REFERENCE != 0).then_some((t.backref, t.target))
    }

    /// Whether the path was in this state before, with nothing changed since. It
    /// would come here for ever. If not, the state is noted.
    fn again(&mut self, state: u32) -> Result<bool, i32> {
        let (tags, states) = (self.tags.len(), self.passed.len());
        let mut last = self.path.last;
        while last > 0 {
            let i = last - 1;
            let turn = self.turns.get(i).ok_or(SPACE)?;
            if turn.state == state
                && turn.at == self.at
                && equal(&self.old.tags, i * tags, &self.tags)
                && equal(&self.old.passed, i * states, &self.passed)
            {
                return Ok(true);
            }
            last = turn.before;
        }
        let kept = self.path.kept;
        self.turns.truncate(kept);
        self.old.tags.truncate(kept * tags);
        self.old.passed.truncate(kept * states);
        self.old.tags.extend(&self.tags)?;
        self.old.passed.extend(&self.passed)?;
        self.turns.push(Turn {
            before: self.path.last,
            state,
            at: self.at,
        })?;
        self.path.kept = kept + 1;
        self.path.last = self.path.kept;
        Ok(false)
    }

    /// The path went forward, so what it did before cannot come again.
    fn forward(&mut self) {
        if !self.path.back {
            self.path.last = 0;
            self.path.kept = self.saved;
        }
    }

    /// Moves over the text of subexpression `number` and one more character.
    fn repeat(&mut self, current: u32, number: u32, target: u32) -> Result<bool, i32> {
        let wanted = self.spans.get_mut(..=number as usize).ok_or(SPACE)?;
        submatches(self.tnfa, &self.tags, self.at.pos, wanted);
        let Some(&Span { so, eo }) = self.spans.get(number as usize) else {
            return Err(SPACE);
        };
        let len = eo.wrapping_sub(so);
        let here = self.at.pos as usize;
        if len != 0 && !self.subject.same(so as usize, here, len as usize) {
            return Ok(false);
        }
        if len == 0 && *self.passed.get(target as usize).ok_or(SPACE)? {
            return Ok(false);
        }
        self.path.back |= len < 0;
        if len > 0 {
            self.forward();
        } else if self.again(current)? {
            return Ok(false);
        }
        *self.passed.get_mut(target as usize).ok_or(SPACE)? = len == 0;
        let Some(after) = here.checked_add_signed(len) else {
            return Ok(false);
        };
        self.at.after = after;
        self.at.advance(self.subject)?;
        Ok(true)
    }
}

/// Returns the end of the best match. Its tags are stored in `best`, unless
/// that is empty because no submatches are wanted.
pub fn run(
    tnfa: &Tnfa,
    relaxed: Option<&Tnfa>,
    how: i32,
    subject: &mut Subject<'_>,
    best: &mut [isize],
    mode: Mode,
) -> Result<isize, i32> {
    let mut search = Search {
        tnfa,
        subject,
        at: Cursor::START,
        tags: Buf::filled(tnfa.layout.num_tags, UNSET)?,
        spans: Buf::filled(tnfa.layout.submatches.len(), ABSENT)?,
        passed: Buf::filled(tnfa.states(), false)?,
        path: Path::START,
        saved: 0,
        turns: Buf::new(),
        old: Rows {
            tags: Buf::new(),
            passed: Buf::new(),
        },
    };
    let mut choices = Choices {
        list: Buf::new(),
        tags: Buf::new(),
    };
    let mut end = -1;
    let mut start = search.at;
    // how: 0 late, 1 never, 2 first, 4 with the earliest start
    let mut relaxed = if how & 1 != 0 { None } else { relaxed };
    let mut steps = if how & 2 != 0 { usize::MAX / 2 } else { 0 };
    let mut from = 0;
    // Each round tries the matches that begin at one character.
    loop {
        for tag in search.tags.iter_mut() {
            *tag = UNSET;
        }
        search.passed.fill(false);
        search.at = start;
        search.at.advance(search.subject)?;
        while search.at.pos < from && search.at.next != 0 {
            search.at.advance(search.subject)?;
        }
        start = search.at;
        search.path = Path::START;

        let mut state = None;
        let mut chosen = crate::buffer::Range::EMPTY;
        for entry in tnfa.entries.iter() {
            if !mode.admits(entry.assertions, &search.at) {
                continue;
            }
            if state.is_none() {
                (state, chosen) = (Some(entry.state), entry.tags);
            } else {
                let tags = choices.push(entry.state, &mut search)?;
                stamp(tags, entry.tags, &tnfa.tags, search.at.pos);
            }
        }
        stamp(&mut search.tags, chosen, &tnfa.tags, search.at.pos);

        loop {
            if let Some(current) = state {
                state = None;
                steps += 1;
                if end < 0
                    && let Some(any) = relaxed
                    && steps > 4 * (search.subject.len() + 16)
                {
                    relaxed = None;
                    let mut first = [UNSET];
                    let row: &mut [isize] = if how & 4 != 0 { &mut first } else { &mut [] };
                    match crate::parallel::run(any, search.subject, row, mode) {
                        Err(NOMATCH) => return Err(NOMATCH),
                        Ok(_) if how & 4 != 0 => from = first[0],
                        _ => {}
                    }
                }
                let moved = if current == tnfa.accepting {
                    let pos = search.at.pos;
                    if end < pos || end == pos && wins(&search.tags, best, &tnfa.layout.maximize) {
                        end = pos;
                        for (to, from) in best.iter_mut().zip(search.tags.iter()) {
                            *to = *from;
                        }
                    }
                    false
                } else if let Some((number, target)) = search.back_reference(current) {
                    search.repeat(current, number, target)?
                } else if search.at.next == 0 {
                    false
                } else {
                    search.forward();
                    search.at.advance(search.subject)?;
                    true
                };
                if moved {
                    for t in tnfa.leaving(current) {
                        if !mode.takes(tnfa, t, &search.at) {
                            continue;
                        }
                        if state.is_none() {
                            (state, chosen) = (Some(t.target), t.tags);
                        } else {
                            let tags = choices.push(t.target, &mut search)?;
                            stamp(tags, t.tags, &tnfa.tags, search.at.pos);
                        }
                    }
                    if state.is_some() {
                        stamp(&mut search.tags, chosen, &tnfa.tags, search.at.pos);
                    }
                }
                continue;
            }
            state = choices.pop(&mut search);
            let Some(resumed) = state else {
                break;
            };
            if search.back_reference(resumed).is_some()
                && let Some(passed) = search.passed.get_mut(resumed as usize)
            {
                *passed = false;
            }
        }
        if end >= 0 {
            return Ok(end);
        }
        // The end of the subject was the last start. musl looks at the character where the
        // last path stopped, and so loses matches (M100).
        if start.next == 0 {
            return Err(NOMATCH);
        }
    }
}
