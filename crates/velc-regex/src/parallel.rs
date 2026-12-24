//! The matcher for expressions without back references.
//!
//! All paths advance together, one character at a time. Of the paths that
//! reach one state only the preferred one stays, so the time is linear in the
//! length of the subject.
use crate::{
    NOMATCH, SPACE,
    bounds::wins,
    buffer::Buf,
    chars::{Cursor, Subject},
    matching::{Mode, UNSET, stamp},
    tnfa::Tnfa,
};
use core::mem::swap;

/// A state that a path is in, and the row of `Rows` with its tags.
#[derive(Clone, Copy)]
struct Reached {
    state: u32,
    row: u32,
}

/// The last offset at which a state was reached, and by which path.
#[derive(Clone, Copy)]
struct Mark {
    pos: isize,
    path: u32,
}

/// Tag vectors of equal length.
struct Rows {
    offsets: Buf<isize>,
    width: usize,
}

impl Rows {
    fn new(count: usize, width: usize) -> Result<Self, i32> {
        let len = count.checked_mul(width).ok_or(SPACE)?;
        Ok(Self {
            offsets: Buf::filled(len, UNSET)?,
            width,
        })
    }

    fn range(&self, row: u32) -> core::ops::Range<usize> {
        let start = row as usize * self.width;
        start..start + self.width
    }

    #[inline(always)]
    fn get(&self, row: u32) -> &[isize] {
        self.offsets.get(self.range(row)).unwrap_or(&[])
    }

    #[inline(always)]
    fn get_mut(&mut self, row: u32) -> &mut [isize] {
        let range = self.range(row);
        self.offsets.get_mut(range).unwrap_or(&mut [])
    }

    #[inline(always)]
    fn copy(&mut self, from: u32, to: u32) {
        if self.width == 0 {
            return;
        }
        let ranges = [self.range(from), self.range(to)];
        if let Ok([from, to]) = self.offsets.get_disjoint_mut(ranges) {
            copy(from, to);
        }
    }
}

#[inline(always)]
fn copy(from: &[isize], to: &mut [isize]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = *from;
    }
}

/// Returns the end of the leftmost longest match. Its tags are stored in
/// `best`, unless that is empty because no submatches are wanted.
pub fn run(
    tnfa: &Tnfa,
    subject: &mut Subject<'_>,
    best: &mut [isize],
    mode: Mode,
) -> Result<isize, i32> {
    let states = tnfa.states();
    let count = u32::try_from(states)
        .ok()
        .filter(|n| *n < u32::MAX / 2)
        .ok_or(SPACE)?;
    let mut rows = Rows::new(2 * states + 1, best.len())?;
    let mut both = Buf::filled(2 * states, Reached { state: 0, row: 0 })?;
    for (row, path) in (0..).zip(both.iter_mut()) {
        path.row = row;
    }
    let (mut paths, mut next) = both.split_at_mut_checked(states).ok_or(SPACE)?;
    let mut spare = 2 * count;
    let mut marks = Buf::filled(states, Mark { pos: -1, path: 0 })?;

    let mut end = -1;
    let mut reached = 0u32;
    let mut at = Cursor::START;
    at.advance(subject)?;
    loop {
        if end < 0 {
            // A match can also begin here.
            for entry in tnfa.entries.iter() {
                let mark = marks.get_mut(entry.state as usize).ok_or(SPACE)?;
                if mark.pos >= at.pos || !mode.admits(entry.assertions, &at) {
                    continue;
                }
                let path = next.get_mut(reached as usize).ok_or(SPACE)?;
                path.state = entry.state;
                let row = rows.get_mut(path.row);
                for offset in row.iter_mut() {
                    *offset = UNSET;
                }
                stamp(row, entry.tags, &tnfa.tags, at.pos);
                if entry.state == tnfa.accepting {
                    end = at.pos;
                    copy(row, best);
                }
                *mark = Mark {
                    pos: at.pos,
                    path: reached,
                };
                reached += 1;
            }
        } else if best.is_empty() || reached == 0 {
            break;
        }
        if at.next == 0 {
            break;
        }
        at.advance(subject)?;
        swap(&mut paths, &mut next);
        let active = reached as usize;
        reached = 0;
        for from in paths.iter().take(active) {
            for t in tnfa.leaving(from.state) {
                if !mode.takes(tnfa, t, &at) {
                    continue;
                }
                rows.copy(from.row, spare);
                stamp(rows.get_mut(spare), t.tags, &tnfa.tags, at.pos);
                let mark = marks.get_mut(t.target as usize).ok_or(SPACE)?;
                let path;
                let accepted = if mark.pos < at.pos {
                    *mark = Mark {
                        pos: at.pos,
                        path: reached,
                    };
                    path = next.get_mut(reached as usize).ok_or(SPACE)?;
                    path.state = t.target;
                    reached += 1;
                    // A longer match counts if it does not begin later.
                    end == -1
                        || matches!((rows.get(spare).first(), best.first()),
                            (Some(new), Some(old)) if new <= old)
                } else {
                    path = next.get_mut(mark.path as usize).ok_or(SPACE)?;
                    if !wins(rows.get(spare), rows.get(path.row), &tnfa.layout.maximize) {
                        continue;
                    }
                    true
                };
                swap(&mut path.row, &mut spare);
                if accepted && t.target == tnfa.accepting {
                    end = at.pos;
                    copy(rows.get(path.row), best);
                }
            }
        }
    }
    if end >= 0 { Ok(end) } else { Err(NOMATCH) }
}
