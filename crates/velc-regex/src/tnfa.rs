//! The compiled form: a nondeterministic automaton whose transitions read one
//! character, check assertions and set tags.
use crate::{
    ESUBREG, NOSUB, SPACE,
    ast::{Ast, Kind, NodeId},
    buffer::{Buf, Range},
    expand,
    parse::Parser,
    positions::Positions,
    tags::{self, Layout},
};

// Assertion bits of a transition.
pub const BEGIN_LINE: u32 = 1;
pub const END_LINE: u32 = 2;
/// The character must be in `Transition::class`.
pub const CLASS: u32 = 4;
/// The character must be in none of `Transition::excluded`.
pub const NOT_CLASSES: u32 = 8;
pub const BEGIN_WORD: u32 = 16;
pub const END_WORD: u32 = 32;
pub const WORD_EDGE: u32 = 64;
pub const INSIDE_WORD: u32 = 128;
/// Not a character but the text of a subexpression is matched.
pub const BACK_REFERENCE: u32 = 256;

#[derive(Clone, Copy)]
pub struct Transition {
    pub min: u32,
    pub max: u32,
    pub target: u32,
    pub assertions: u32,
    /// In `Tnfa::tags`.
    pub tags: Range,
    pub class: usize,
    /// In `Tnfa::classes`.
    pub excluded: Range,
    pub backref: u32,
}

#[derive(Clone, Copy)]
pub struct Entry {
    pub state: u32,
    pub assertions: u32,
    pub tags: Range,
}

pub struct Tnfa {
    transitions: Buf<Transition>,
    /// The transitions of each state, in order of preference.
    states: Buf<Range>,
    /// Where a match can begin.
    pub entries: Buf<Entry>,
    /// The ASCII characters that a match can begin with; all of them if it
    /// can be empty.
    first: [bool; 128],
    pub accepting: u32,
    pub tags: Buf<u32>,
    pub classes: Buf<usize>,
    pub layout: Layout,
    pub backrefs: bool,
    pub flags: i32,
}

impl Tnfa {
    #[inline(always)]
    pub fn leaving(&self, state: u32) -> &[Transition] {
        self.states
            .get(state as usize)
            .map_or(&[], |range| range.of(&self.transitions))
    }

    fn note_first(&mut self, state: u32) {
        if state == self.accepting {
            self.first = [true; 128];
            return;
        }
        let Some(range) = self.states.get(state as usize) else {
            return;
        };
        for t in range.of(&self.transitions) {
            let end = t.max.min(127) as usize + 1;
            if let Some(some) = self.first.get_mut(t.min as usize..end) {
                for set in some {
                    *set = true;
                }
            }
        }
    }

    /// Whether a match can begin with the character `c`.
    #[inline(always)]
    pub fn begins(&self, c: u32) -> bool {
        self.first.get(c as usize).is_none_or(|set| *set)
    }

    pub fn states(&self) -> usize {
        self.states.len()
    }

    /// Compiles `pattern`. `count` is called with the number of subexpressions
    /// as soon as it is known.
    // The type of `regcomp` names `Tnfa`. As a `pub` function this one would be
    // reachable from other crates, and all that it calls a symbol of the object.
    pub(crate) fn compile(
        pattern: &[u8],
        flags: i32,
        relaxed: bool,
        count: impl FnOnce(usize),
    ) -> Result<Tnfa, i32> {
        let mut ast = Ast::new();
        let mut parser = Parser::new(&mut ast, flags);
        parser.relaxed = relaxed;
        let (root, submatches) = parser.parse(pattern)?;
        let (mut position, max_backref) = (parser.position, parser.max_backref);
        count(submatches as usize - 1);
        if max_backref >= submatches {
            return Err(ESUBREG);
        }
        let backrefs = max_backref >= 0 && !relaxed;
        let submatches = if relaxed { 1 } else { submatches };
        let mut layout = if backrefs || relaxed || flags & NOSUB == 0 {
            tags::assign(&mut ast, root, submatches)?
        } else {
            Layout::new()
        };
        expand::expand(&mut ast, &mut layout, root, &mut position)?;
        let end = ast.literal(0, 0, position)?;
        let root = ast.cat(Some(root), end)?;
        let mut positions = Positions::new();
        positions.compute(&mut ast, root)?;

        let states = Buf::filled(position as usize + 1, Range::EMPTY)?;
        let mut tnfa = Tnfa {
            transitions: Buf::new(),
            states,
            entries: Buf::new(),
            first: [false; 128],
            accepting: position as u32,
            tags: Buf::new(),
            classes: Buf::new(),
            layout,
            backrefs,
            flags,
        };
        tnfa.connect(&ast, root, &mut positions)?;
        for from in ast.get(root)?.first.of(&positions.all) {
            tnfa.entries.push(Entry {
                state: from.state as u32,
                assertions: from.assertions,
                tags: from.tags,
            })?;
            tnfa.note_first(from.state as u32);
        }
        tnfa.tags = positions.tags;
        tnfa.classes = ast.classes;
        Ok(tnfa)
    }

    /// Adds the transitions of the tree: from the ends of one part to the
    /// beginnings of what can follow it.
    fn connect(&mut self, ast: &Ast, root: NodeId, positions: &mut Positions) -> Result<(), i32> {
        // Every state gets room for as many transitions as it can have.
        links(ast, root, |last, first| {
            for from in last.of(&positions.all) {
                let state = self.states.get_mut(from.state as usize).ok_or(SPACE)?;
                state.len = state.len.checked_add(first.len).ok_or(SPACE)?;
            }
            Ok(())
        })?;
        let mut total = 0u32;
        for state in self.states.iter_mut() {
            let room = state.len;
            *state = Range {
                start: total,
                len: 0,
            };
            total = total.checked_add(room).ok_or(SPACE)?;
        }
        let unused = Transition {
            min: 0,
            max: 0,
            target: 0,
            assertions: 0,
            tags: Range::EMPTY,
            class: 0,
            excluded: Range::EMPTY,
            backref: 0,
        };
        self.transitions = Buf::filled(total as usize, unused)?;
        links(ast, root, |last, first| {
            for i in last.indices() {
                let mut previous = -1;
                for j in first.indices() {
                    let (Some(&from), Some(&to)) = (positions.all.get(i), positions.all.get(j))
                    else {
                        return Err(SPACE);
                    };
                    // The items of a bracket expression are one state.
                    if to.state == previous {
                        continue;
                    }
                    previous = to.state;
                    let class = if from.class != 0 { CLASS } else { 0 };
                    let excluded = if from.excluded.len != 0 {
                        NOT_CLASSES
                    } else {
                        0
                    };
                    let backref = if from.backref != 0 { BACK_REFERENCE } else { 0 };
                    let new = Transition {
                        min: from.min as u32,
                        max: from.max as u32,
                        target: to.state as u32,
                        assertions: from.assertions | to.assertions | class | excluded | backref,
                        tags: joined(&mut positions.tags, from.tags, to.tags)?,
                        class: from.class,
                        excluded: from.excluded,
                        backref: from.backref,
                    };
                    let state = self.states.get_mut(from.state as usize).ok_or(SPACE)?;
                    let slot = self.transitions.get_mut(state.indices().end).ok_or(SPACE)?;
                    *slot = new;
                    state.len += 1;
                }
            }
            Ok(())
        })
    }
}

/// The tags of `one` and those of `two` that are not among them.
fn joined(pool: &mut Buf<u32>, one: Range, two: Range) -> Result<Range, i32> {
    if two.len == 0 {
        return Ok(one);
    }
    if one.len == 0 {
        return Ok(two);
    }
    let start = pool.len();
    for i in one.indices().chain(two.indices()) {
        let Some(&tag) = pool.get(i) else {
            return Err(SPACE);
        };
        let known = two.indices().contains(&i) && one.of(pool).contains(&tag);
        if !known {
            pool.push(tag)?;
        }
    }
    Range::between(start, pool.len())
}

/// Calls `link` with the last positions of every part and the first positions
/// of what follows it, in the order that decides between equal paths.
fn links(
    ast: &Ast,
    root: NodeId,
    mut link: impl FnMut(Range, Range) -> Result<(), i32>,
) -> Result<(), i32> {
    let mut stack = Buf::new();
    stack.push(root)?;
    while let Some(node) = stack.pop() {
        match ast.get(node)?.kind {
            Kind::Literal(_) => {}
            Kind::Union(left, right) => {
                stack.push(right)?;
                stack.push(left)?;
            }
            Kind::Cat(left, right) => {
                link(ast.get(left)?.last, ast.get(right)?.first)?;
                stack.push(right)?;
                stack.push(left)?;
            }
            Kind::Iter { arg, max, .. } => {
                if max < 0 {
                    let arg = ast.get(arg)?;
                    link(arg.last, arg.first)?;
                }
                stack.push(arg)?;
            }
        }
    }
    Ok(())
}
