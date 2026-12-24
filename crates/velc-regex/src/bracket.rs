//! Bracket expressions.
//!
//! ```text
//! Bracket = '[' List ']' | '[^' List ']'
//! List    = Term | List Term
//! Term    = Char | Char '-' Char | Char '-' '-' | '[:' class ':]'
//! ```
//! `-` stands for itself only at either end of a list, `]` only at the
//! beginning. Collating symbols and equivalence classes are not supported.
use crate::{
    BADPAT, EBRACK, ECOLLATE, ECTYPE, ERANGE, ICASE, NEWLINE, SPACE,
    ast::{Ast, CHAR_MAX, Kind, Literal, NodeId},
    bounds::{child, gap},
    buffer::{Buf, Range},
    chars::{CLASS_NAME_MAX, byte_at, character, class_named, is_lower, is_upper, lower, upper},
};

/// Items of one bracket expression, and excluded classes of a negated one.
const MAX_ITEMS: usize = 1 << 15;
const MAX_EXCLUDED: usize = 64;

struct Items {
    list: Buf<Literal>,
    excluded: usize,
}

impl Items {
    fn add(&mut self, min: i32, max: i32, class: usize) -> Result<(), i32> {
        if self.list.len() >= MAX_ITEMS {
            return Err(SPACE);
        }
        self.list.push(Literal {
            class,
            ..Literal::new(min, max, -1)
        })
    }

    /// Adds the opposite case of a range, as runs of adjacent characters.
    fn add_folded(&mut self, min: i32, max: i32) -> Result<(), i32> {
        let mut c = min;
        while c <= max {
            let other: fn(u32) -> u32 = if is_lower(c as u32) {
                upper
            } else if is_upper(c as u32) {
                lower
            } else {
                c += 1;
                continue;
            };
            let first = other(c as u32);
            let mut end = first;
            loop {
                c += 1;
                end += 1;
                if c > max || other(c as u32) != end {
                    break;
                }
            }
            self.add(first as i32, end as i32 - 1, 0)?;
        }
        Ok(())
    }
}

/// The class name after `[:` at `at`, and the index after `:]`.
fn class_name(text: &[u8], at: usize) -> Result<(usize, usize), i32> {
    for len in 0..CLASS_NAME_MAX {
        match byte_at(text, at + len) {
            0 => break,
            b':' => {
                let class = class_named(text.get(at..at + len).unwrap_or(&[]));
                if class == 0 || byte_at(text, at + len + 1) != b']' {
                    break;
                }
                return Ok((class, at + len + 2));
            }
            _ => {}
        }
    }
    Err(ECTYPE)
}

/// Reads the list at `start` and returns the index after the closing bracket.
fn list(
    ast: &mut Ast,
    items: &mut Items,
    flags: i32,
    negated: bool,
    text: &[u8],
    start: usize,
) -> Result<usize, i32> {
    let mut at = start;
    loop {
        let (min, next) = character(text, at).ok_or(BADPAT)?;
        let following = byte_at(text, at + 1);
        match byte_at(text, at) {
            0 => return Err(EBRACK),
            b']' if at != start => return Ok(at + 1),
            // `[a-z--@]` is accepted as `[a-z]` or `[--@]`.
            b'-' if at != start
                && following != b']'
                && (following != b'-' || byte_at(text, at + 2) == b']') =>
            {
                return Err(ERANGE);
            }
            b'[' if matches!(following, b'.' | b'=') => return Err(ECOLLATE),
            b'[' if following == b':' => {
                let (class, next) = class_name(text, at + 2)?;
                at = next;
                if !negated {
                    items.add(0, CHAR_MAX, class)?;
                } else if items.excluded >= MAX_EXCLUDED {
                    return Err(SPACE);
                } else {
                    ast.classes.push(class)?;
                    items.excluded += 1;
                }
                continue;
            }
            _ => {}
        }
        let mut max = min;
        at = next;
        if byte_at(text, at) == b'-' && byte_at(text, at + 1) != b']' {
            // The order is that of the code points, not of a collation.
            (max, at) = match character(text, at + 1) {
                Some((max, end)) if end > at + 1 && min <= max => (max, end),
                _ => return Err(ERANGE),
            };
        }
        items.add(min as i32, max as i32, 0)?;
        // Case folding happens before the negation.
        if flags & ICASE != 0 {
            items.add_folded(min as i32, max as i32)?;
        }
    }
}

/// Heap sort by the first code point.
fn sort(list: &mut [Literal]) {
    fn sift(list: &mut [Literal], mut i: usize, n: usize) {
        let key = |list: &[Literal], i: usize| list.get(i).map_or(i32::MIN, |l| l.min);
        while let Some(mut next) = child(i, n) {
            if next + 1 < n && key(list, next) < key(list, next + 1) {
                next += 1;
            }
            if key(list, i) >= key(list, next) {
                return;
            }
            exchange(list, i, next);
            i = next;
        }
    }
    fn exchange(list: &mut [Literal], i: usize, j: usize) {
        if let Ok([a, b]) = list.get_disjoint_mut([i, j]) {
            core::mem::swap(a, b);
        }
    }
    let n = list.len();
    for i in (0..n / 2).rev() {
        sift(list, i, n);
    }
    for end in (1..n).rev() {
        exchange(list, 0, end);
        sift(list, 0, end);
    }
}

/// Parses the expression whose opening bracket is before `at`. All its items
/// share one position.
pub fn parse(
    ast: &mut Ast,
    position: &mut i32,
    flags: i32,
    text: &[u8],
    at: usize,
) -> Result<(NodeId, usize), i32> {
    let negated = byte_at(text, at) == b'^';
    let mut items = Items {
        list: Buf::new(),
        excluded: 0,
    };
    let classes = ast.classes.len();
    let end = list(
        ast,
        &mut items,
        flags,
        negated,
        text,
        at + usize::from(negated),
    )?;
    let excluded = Range::between(classes, ast.classes.len())?;
    if negated {
        if flags & NEWLINE != 0 {
            items.add(i32::from(b'\n'), i32::from(b'\n'), 0)?;
        }
        sort(&mut items.list);
        // The end of the last gap.
        items.add(CHAR_MAX + 1, CHAR_MAX + 1, 0)?;
    }
    let mut node = None;
    let mut undecided = 0;
    for item in items.list.iter() {
        let mut item = Literal {
            position: *position,
            excluded,
            ..*item
        };
        if negated {
            let found;
            (found, undecided) = gap(undecided, item.min, item.max);
            let Some((min, max)) = found else {
                continue;
            };
            (item.min, item.max) = (min, max);
        }
        let leaf = ast.add(Kind::Literal(item), 0)?;
        node = Some(ast.union(node, leaf)?);
    }
    *position += 1;
    Ok((node.ok_or(SPACE)?, end))
}
