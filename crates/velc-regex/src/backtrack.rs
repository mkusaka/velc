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
    tnfa::{BACK_REFERENCE, Tnfa, Transition},
};
#[cfg(target_arch = "aarch64")]
use core::cell::Cell;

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
        #[cfg(not(target_arch = "x86_64"))]
        let start = self.tags.len().saturating_sub(search.tags.len());
        #[cfg(not(target_arch = "x86_64"))]
        {
            for (tag, saved) in search.tags.iter_mut().zip(self.tags.get(start..)?) {
                *tag = *saved;
            }
            self.tags.truncate(start);
        }
        // One tag at a time: on x86-64 this is faster and smaller.
        #[cfg(target_arch = "x86_64")]
        for tag in search.tags.iter_mut().rev() {
            *tag = self.tags.pop()?;
        }
        let at = &mut search.at;
        (at.pos, at.after, at.next) = (choice.pos, choice.after, choice.next);
        search.path = choice.path;
        search.saved = self.list.last().map_or(0, |c| c.path.kept);
        Some(choice.state)
    }
}

/// The reference that the transitions of a state match, and where it leads.
fn back_reference(leaving: &[Transition]) -> Option<(u32, u32)> {
    let t = leaving.first()?;
    (t.assertions & BACK_REFERENCE != 0).then_some((t.backref, t.target))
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
    // Each round tries the matches that begin at one character.
    loop {
        for tag in search.tags.iter_mut() {
            *tag = UNSET;
        }
        search.passed.fill(false);
        search.at = start;
        search.at.advance(search.subject)?;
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
                #[cfg(target_arch = "aarch64")]
                let tags = Cell::from_mut(tags).as_slice_of_cells();
                stamp(tags, entry.tags, &tnfa.tags, search.at.pos);
            }
        }
        let tags = &mut *search.tags;
        #[cfg(target_arch = "aarch64")]
        let tags = Cell::from_mut(tags).as_slice_of_cells();
        stamp(tags, chosen, &tnfa.tags, search.at.pos);

        // Whether `state` is a choice that was returned to. The mark of its
        // empty reference is taken back then. On x86-64 this is done where the
        // state is looked up anyway; on AArch64 that made the code larger.
        #[cfg(target_arch = "x86_64")]
        let mut resumed = false;
        loop {
            if let Some(current) = state {
                state = None;
                let leaving = tnfa.leaving(current);
                #[cfg(target_arch = "x86_64")]
                {
                    if resumed
                        && back_reference(leaving).is_some()
                        && let Some(passed) = search.passed.get_mut(current as usize)
                    {
                        *passed = false;
                    }
                    resumed = false;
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
                } else if let Some((number, target)) = back_reference(leaving) {
                    search.repeat(current, number, target)?
                } else if search.at.next == 0 {
                    false
                } else {
                    search.forward();
                    search.at.advance(search.subject)?;
                    true
                };
                if moved {
                    for t in leaving {
                        if !mode.takes(tnfa, t, &search.at) {
                            continue;
                        }
                        if state.is_none() {
                            (state, chosen) = (Some(t.target), t.tags);
                        } else {
                            let tags = choices.push(t.target, &mut search)?;
                            #[cfg(target_arch = "aarch64")]
                            let tags = Cell::from_mut(tags).as_slice_of_cells();
                            stamp(tags, t.tags, &tnfa.tags, search.at.pos);
                        }
                    }
                    if state.is_some() {
                        let tags = &mut *search.tags;
                        #[cfg(target_arch = "aarch64")]
                        let tags = Cell::from_mut(tags).as_slice_of_cells();
                        stamp(tags, chosen, &tnfa.tags, search.at.pos);
                    }
                }
                continue;
            }
            state = choices.pop(&mut search);
            #[cfg(target_arch = "x86_64")]
            {
                if state.is_none() {
                    break;
                }
                resumed = true;
            }
            #[cfg(not(target_arch = "x86_64"))]
            {
                let Some(resumed) = state else {
                    break;
                };
                if back_reference(tnfa.leaving(resumed)).is_some()
                    && let Some(passed) = search.passed.get_mut(resumed as usize)
                {
                    *passed = false;
                }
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
