//! The matcher for expressions with back references.
//!
//! It tries all paths through the automaton one after another and keeps the
//! best match, which can take exponential time. Offsets are counted as musl
//! does: after a return to an earlier choice the width of the character that
//! was read last is still used once. With characters of different widths the
//! offsets of musl, and so these, can be wrong.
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
}

struct Choices {
    list: Buf<Choice>,
    tags: Buf<isize>,
}

impl Choices {
    /// Saves a choice and returns its tags.
    fn push(&mut self, state: u32, at: &Cursor, tags: &[isize]) -> Result<&mut [isize], i32> {
        let (pos, after, next) = (at.pos, at.after, at.next);
        self.list.push(Choice {
            state,
            pos,
            after,
            next,
        })?;
        let start = self.tags.len();
        self.tags.extend(tags)?;
        self.tags.get_mut(start..).ok_or(SPACE)
    }

    fn pop(&mut self, at: &mut Cursor, tags: &mut [isize]) -> Option<u32> {
        let choice = self.list.pop()?;
        let start = self.tags.len().saturating_sub(tags.len());
        for (tag, saved) in tags.iter_mut().zip(self.tags.get(start..)?) {
            *tag = *saved;
        }
        self.tags.truncate(start);
        (at.pos, at.after, at.next) = (choice.pos, choice.after, choice.next);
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
}

impl Search<'_, '_> {
    fn back_reference(&self, state: u32) -> Option<(u32, u32)> {
        let t = self.tnfa.leaving(state).first()?;
        (t.assertions & BACK_REFERENCE != 0).then_some((t.backref, t.target))
    }

    /// Moves over the text of subexpression `number` and one more character.
    fn repeat(&mut self, number: u32, target: u32) -> Result<bool, i32> {
        let wanted = self.spans.get_mut(..=number as usize).ok_or(SPACE)?;
        submatches(self.tnfa, &self.tags, self.at.pos, wanted);
        let Some(&Span { so, eo }) = self.spans.get(number as usize) else {
            return Err(SPACE);
        };
        let len = eo.wrapping_sub(so);
        // musl takes the character ahead for one byte.
        let here = self.at.after.wrapping_sub(1);
        if len != 0 && !self.subject.same(so as usize, here, len as usize) {
            return Ok(false);
        }
        let passed = self.passed.get_mut(target as usize).ok_or(SPACE)?;
        if len == 0 && *passed {
            return Ok(false);
        }
        *passed = len == 0;
        let Some(after) = here.checked_add_signed(len) else {
            return Ok(false);
        };
        self.at.after = after;
        self.at.pos = self.at.pos.wrapping_add(len).wrapping_sub(1);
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
        let width = search.at.width;
        search.at = Cursor { width, ..start };
        search.at.advance(search.subject)?;
        start = search.at;

        let mut state = None;
        let mut chosen = crate::buffer::Range::EMPTY;
        for entry in tnfa.entries.iter() {
            if !mode.admits(entry.assertions, &search.at) {
                continue;
            }
            if state.is_none() {
                (state, chosen) = (Some(entry.state), entry.tags);
            } else {
                let tags = choices.push(entry.state, &search.at, &search.tags)?;
                stamp(tags, entry.tags, &tnfa.tags, search.at.pos);
            }
        }
        stamp(&mut search.tags, chosen, &tnfa.tags, search.at.pos);

        loop {
            if let Some(current) = state {
                state = None;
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
                    search.repeat(number, target)?
                } else if search.at.next == 0 {
                    false
                } else {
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
                            let tags = choices.push(t.target, &search.at, &search.tags)?;
                            stamp(tags, t.tags, &tnfa.tags, search.at.pos);
                        }
                    }
                    if state.is_some() {
                        stamp(&mut search.tags, chosen, &tnfa.tags, search.at.pos);
                    }
                }
                continue;
            }
            state = choices.pop(&mut search.at, &mut search.tags);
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
        if search.at.next == 0 {
            return Err(NOMATCH);
        }
    }
}
