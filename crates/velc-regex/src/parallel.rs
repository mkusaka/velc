//! The matcher for expressions without back references.
//!
//! All paths advance together, one character at a time. Of the paths that
//! reach one state only the preferred one stays, so the time is linear in the
//! length of the subject.
use crate::{
    NOMATCH, SPACE,
    bounds::{scratch, wins},
    buffer::{Buf, Range},
    chars::{Cursor, Subject},
    matching::{Mode, UNSET},
    tnfa::{Tnfa, Transition},
};
use core::{cell::Cell, mem::swap};

/// The tags of one path. A row has one owner at a time: a path or `spare`.
type Row<'r> = &'r [Cell<isize>];

/// The transitions out of the state that a path is in, and its tags.
#[derive(Clone, Copy)]
struct Path<'r> {
    leaving: &'r [Transition],
    row: Row<'r>,
}

/// The last offset at which a state was reached, and by which path.
#[derive(Clone, Copy)]
struct Mark {
    pos: isize,
    path: usize,
}

#[inline(always)]
fn copy(from: Row<'_>, to: Row<'_>) {
    for (to, from) in to.iter().zip(from) {
        to.set(from.get());
    }
}

#[inline(always)]
fn stamp(row: Row<'_>, tags: Range, pool: &[u32], pos: isize) {
    if tags.len == 0 {
        return;
    }
    #[cfg(target_arch = "aarch64")]
    crate::matching::stamp(row, tags, pool, pos);
    // Keep tagged parallel matches inline on x86-64.
    #[cfg(not(target_arch = "aarch64"))]
    for &tag in tags.of(pool) {
        if let Some(offset) = row.get(tag as usize) {
            offset.set(pos);
        }
    }
}

#[inline(always)]
fn better(new: Row<'_>, old: Row<'_>, maximize: &[bool]) -> bool {
    // SAFETY: a cell has the layout of its content, and nothing writes to a
    // row during the comparison.
    let read = |row: Row<'_>| unsafe { &*(core::ptr::from_ref(row) as *const [isize]) };
    wins(read(new), read(old), maximize)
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
    let width = best.len();
    let best = Cell::from_mut(best).as_slice_of_cells();
    let (path_count, rows) = scratch(states, width).ok_or(SPACE)?;
    let mut local = [UNSET; 16];
    let mut heap;
    let offsets = if let Some(small) = local.get_mut(..rows) {
        small
    } else {
        heap = Buf::filled(rows, UNSET)?;
        &mut *heap
    };
    let mut rest: Row<'_> = Cell::from_mut(offsets).as_slice_of_cells();
    let mut row = || {
        let (row, after) = rest.split_at_checked(width).ok_or(SPACE)?;
        rest = after;
        Ok::<_, i32>(row)
    };
    let mut spare = row()?;
    let idle = Path {
        leaving: &[],
        row: spare,
    };
    let mut local_paths = [idle; 8];
    let mut heap_paths;
    let both = if let Some(small) = local_paths.get_mut(..path_count) {
        small
    } else {
        heap_paths = Buf::filled(path_count, idle)?;
        &mut *heap_paths
    };
    for path in both.iter_mut() {
        path.row = row()?;
    }
    let (mut paths, mut next) = both.split_at_mut_checked(states).ok_or(SPACE)?;
    let empty = Mark { pos: -1, path: 0 };
    let mut local_marks = [empty; 8];
    let mut heap_marks;
    let marks = if let Some(small) = local_marks.get_mut(..states) {
        small
    } else {
        heap_marks = Buf::filled(states, empty)?;
        &mut *heap_marks
    };
    let maximize = &*tnfa.layout.maximize;
    let first_is_least = maximize.first() == Some(&false);

    let mut end = -1;
    let mut reached = 0;
    let mut at = Cursor::START;
    at.advance(subject)?;
    loop {
        if end < 0 {
            // A match can also begin here, if any can begin so.
            let entries = if tnfa.begins(at.next) {
                &*tnfa.entries
            } else {
                &[]
            };
            for entry in entries {
                let mark = marks.get_mut(entry.state as usize).ok_or(SPACE)?;
                if mark.pos >= at.pos || !mode.admits(entry.assertions, &at) {
                    continue;
                }
                let path = next.get_mut(reached).ok_or(SPACE)?;
                path.leaving = tnfa.leaving(entry.state);
                for offset in path.row {
                    offset.set(UNSET);
                }
                stamp(path.row, entry.tags, &tnfa.tags, at.pos);
                if entry.state == tnfa.accepting {
                    end = at.pos;
                    copy(path.row, best);
                }
                *mark = Mark {
                    pos: at.pos,
                    path: reached,
                };
                reached += 1;
            }
        } else if width == 0 || reached == 0 {
            break;
        }
        if at.next == 0 {
            break;
        }
        at.advance(subject)?;
        swap(&mut paths, &mut next);
        let active = reached;
        reached = 0;
        for from in paths.iter().take(active) {
            for t in from.leaving {
                if !mode.takes(tnfa, t, &at) {
                    continue;
                }
                let mark = marks.get_mut(t.target as usize).ok_or(SPACE)?;
                let path;
                if mark.pos < at.pos {
                    copy(from.row, spare);
                    stamp(spare, t.tags, &tnfa.tags, at.pos);
                    *mark = Mark {
                        pos: at.pos,
                        path: reached,
                    };
                    path = next.get_mut(reached).ok_or(SPACE)?;
                    path.leaving = tnfa.leaving(t.target);
                    reached += 1;
                    swap(&mut path.row, &mut spare);
                    // A longer match counts if it does not begin later.
                    if t.target != tnfa.accepting
                        || end != -1
                            && !matches!((path.row.first(), best.first()),
                                (Some(new), Some(old)) if new.get() <= old.get())
                    {
                        continue;
                    }
                } else {
                    path = next.get_mut(mark.path).ok_or(SPACE)?;
                    // Most paths that meet another one began later. They lose
                    // whether or not the transition sets the first tag.
                    if first_is_least
                        && let (Some(new), Some(old)) = (from.row.first(), path.row.first())
                        && new.get().min(at.pos) > old.get()
                    {
                        continue;
                    }
                    copy(from.row, spare);
                    stamp(spare, t.tags, &tnfa.tags, at.pos);
                    if !better(spare, path.row, maximize) {
                        continue;
                    }
                    swap(&mut path.row, &mut spare);
                    if t.target != tnfa.accepting {
                        continue;
                    }
                }
                end = at.pos;
                copy(path.row, best);
            }
        }
    }
    if end >= 0 { Ok(end) } else { Err(NOMATCH) }
}
