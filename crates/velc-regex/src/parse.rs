//! The parser for basic and extended expressions, with TRE's extensions.
//!
//! ```text
//! BRE: Regex  = Branch | '^' | '$' | '^$' | '^' Branch | Branch '$' | ...
//!      Atom   = char | quoted | '.' | Bracket | Atom Dup | '\(' Branch '\)' | '\' digit
//!      Dup    = '*' | '\{' n '\}' | '\{' n ',\}' | '\{' n ',' m '\}'
//! ERE: Regex  = Branch | Regex '|' Branch
//!      Atom   = char | quoted | '.' | Bracket | Atom Dup | '(' Regex ')' | '^' | '$'
//!      Dup    = '*' | '+' | '?' | '{' n '}' | '{' n ',}' | '{' n ',' m '}'
//! ```
//! Extensions: `\+ \? \|` in a BRE, `\< \> \b \B`, `\xHH \x{HHHH}`, the class
//! macros `\w \W \s \S \d \D`, the C escapes `\t \n \r \f \a \e`, an unknown
//! escape as the character itself, empty branches, and repeated repetitions.
use crate::{
    BADBR, BADPAT, BADRPT, EBRACE, EESCAPE, EPAREN, EXTENDED, ICASE, NEWLINE, SPACE,
    ast::{ASSERTION, Ast, BACKREF, CHAR_MAX, NodeId},
    bounds::accum,
    bracket,
    buffer::Stack,
    chars::{byte_at, character, is_lower, is_upper, lower, upper},
    tnfa::{BEGIN_LINE, BEGIN_WORD, END_LINE, END_WORD, INSIDE_WORD, WORD_EDGE},
};

pub struct Parser<'a> {
    pub ast: &'a mut Ast,
    pub flags: i32,
    /// Where the current subexpression or branch begins.
    start: usize,
    /// The next free automaton state.
    pub position: i32,
    /// The highest back reference, or -1.
    pub max_backref: i32,
    /// References match any string, and only the whole match is marked.
    pub relaxed: bool,
    /// In a subexpression or a pattern with alternatives.
    loose: bool,
}

/// What an open parenthesis saves.
#[derive(Clone, Copy)]
struct Outer {
    union: Option<NodeId>,
    branch: Option<NodeId>,
    id: i32,
}

/// The text that a macro stands for.
fn expansion(c: u8) -> Option<&'static [u8]> {
    Some(match c {
        b't' => b"\t",
        b'n' => b"\n",
        b'r' => b"\r",
        b'f' => b"\x0c",
        b'a' => b"\x07",
        b'e' => b"\x1b",
        b'w' => b"[[:alnum:]_]",
        b'W' => b"[^[:alnum:]_]",
        b's' => b"[[:space:]]",
        b'S' => b"[^[:space:]]",
        b'd' => b"[[:digit:]]",
        b'D' => b"[^[:digit:]]",
        _ => return None,
    })
}

/// The number at `at`, if there is one, and the index after it.
fn count(text: &[u8], mut at: usize) -> Result<(Option<i32>, usize), i32> {
    let mut n = None;
    while let digit @ b'0'..=b'9' = byte_at(text, at) {
        n = Some(accum(n.unwrap_or(0), u32::from(digit - b'0')).ok_or(BADBR)?);
        at += 1;
    }
    Ok((n.map(|n| n as i32), at))
}

/// The limits of the interval whose brace is before `at`.
fn interval(text: &[u8], at: usize, ere: bool) -> Result<(i32, i32, usize), i32> {
    let (min, mut at) = count(text, at)?;
    let min = min.ok_or(BADBR)?;
    let mut max = Some(min);
    if byte_at(text, at) == b',' {
        (max, at) = count(text, at + 1)?;
    }
    if !ere {
        if byte_at(text, at) != b'\\' {
            return Err(BADBR);
        }
        at += 1;
    }
    if byte_at(text, at) != b'}' || max.is_some_and(|max| max < min) {
        return Err(BADBR);
    }
    Ok((min, max.unwrap_or(-1), at + 1))
}

fn hex(c: u8) -> Option<i32> {
    char::from(c).to_digit(16).map(|d| d as i32)
}

/// The code of a `\x` escape whose digits begin at `at`.
fn hex_escape(text: &[u8], mut at: usize) -> Result<(i32, usize), i32> {
    let braces = byte_at(text, at) == b'{';
    let digits = if braces { 8 } else { 2 };
    at += usize::from(braces);
    let mut code = 0;
    for _ in 0..digits {
        if code > CHAR_MAX {
            break;
        }
        let Some(d) = hex(byte_at(text, at)) else {
            break;
        };
        code = 16 * code + d;
        at += 1;
    }
    if braces {
        if byte_at(text, at) != b'}' {
            return Err(EBRACE);
        }
        at += 1;
    }
    Ok((code, at))
}

impl<'a> Parser<'a> {
    pub fn new(ast: &'a mut Ast, flags: i32) -> Self {
        Self {
            ast,
            flags,
            start: 0,
            position: 0,
            max_backref: -1,
            relaxed: false,
            loose: false,
        }
    }

    fn ere(&self) -> bool {
        self.flags & EXTENDED != 0
    }

    fn next_position(&mut self) -> i32 {
        self.position += 1;
        self.position - 1
    }

    fn assertion(&mut self, bits: u32) -> Result<NodeId, i32> {
        // After a reference the backtracker sees another character before it.
        // Of an optional part with an assertion the automaton knows one way to skip it, and a
        // part is optional here that is not with the reference itself.
        if self.relaxed
            && (self.loose || bits > END_LINE || bits == BEGIN_LINE && self.flags & NEWLINE != 0)
        {
            return self.ast.empty();
        }
        self.ast.literal(ASSERTION, bits as i32, -1)
    }

    /// One atom that is not a subexpression, and the index after it.
    fn atom(&mut self, text: &[u8], at: usize) -> Result<(NodeId, usize), i32> {
        let ere = self.ere();
        match byte_at(text, at) {
            b'[' => bracket::parse(self.ast, &mut self.position, self.flags, text, at + 1),
            b'\\' => self.escape(text, at),
            b'.' if self.flags & NEWLINE != 0 => {
                let first = self.next_position();
                let before = self.ast.literal(0, i32::from(b'\n') - 1, first)?;
                let second = self.next_position();
                let after = self.ast.literal(i32::from(b'\n') + 1, CHAR_MAX, second)?;
                Ok((self.ast.union(Some(before), after)?, at + 1))
            }
            b'.' => {
                let position = self.next_position();
                Ok((self.ast.literal(0, CHAR_MAX, position)?, at + 1))
            }
            b'^' if ere || at == self.start => Ok((self.assertion(BEGIN_LINE)?, at + 1)),
            b'$' if ere || ends_branch(text, at + 1) => Ok((self.assertion(END_LINE)?, at + 1)),
            // There is nothing to repeat.
            b'*' | b'{' | b'+' | b'?' if ere => Err(BADRPT),
            b'|' if ere => Ok((self.ast.empty()?, at)),
            0 => Ok((self.ast.empty()?, at)),
            _ => self.character(text, at),
        }
    }

    fn escape(&mut self, text: &[u8], at: usize) -> Result<(NodeId, usize), i32> {
        let c = byte_at(text, at + 1);
        if let Some(text) = expansion(c) {
            return Ok((self.atom(text, 0)?.0, at + 2));
        }
        let bits = match c {
            0 => return Err(EESCAPE),
            b'b' => WORD_EDGE,
            b'B' => INSIDE_WORD,
            b'<' => BEGIN_WORD,
            b'>' => END_WORD,
            b'x' => {
                let (code, at) = hex_escape(text, at + 2)?;
                let position = self.next_position();
                return Ok((self.ast.literal(code, code, position)?, at));
            }
            // There is nothing to repeat.
            b'{' | b'+' | b'?' if !self.ere() => return Err(BADRPT),
            // An empty branch; the caller reads the bar.
            b'|' if !self.ere() => return Ok((self.ast.empty()?, at)),
            b'1'..=b'9' if !self.ere() => {
                let number = i32::from(c - b'0');
                let position = self.next_position();
                self.max_backref = self.max_backref.max(number);
                if self.relaxed {
                    let any = self.ast.literal(0, CHAR_MAX, position)?;
                    return Ok((self.ast.iter(any, 0, -1)?, at + 2));
                }
                return Ok((self.ast.literal(BACKREF, number, position)?, at + 2));
            }
            _ => return self.character(text, at + 1),
        };
        Ok((self.assertion(bits)?, at + 2))
    }

    fn character(&mut self, text: &[u8], at: usize) -> Result<(NodeId, usize), i32> {
        let (c, next) = character(text, at).ok_or(BADPAT)?;
        let position = self.next_position();
        // Only one opposite-case character is supported.
        let node = if self.flags & ICASE != 0 && (is_upper(c) || is_lower(c)) {
            let (big, small) = (upper(c) as i32, lower(c) as i32);
            let big = self.ast.literal(big, big, position)?;
            let small = self.ast.literal(small, small, position)?;
            self.ast.union(Some(big), small)?
        } else {
            self.ast.literal(c as i32, c as i32, position)?
        };
        Ok((node, next))
    }

    /// Applies the repetitions at `at` to `node`.
    fn repetitions(
        &mut self,
        text: &[u8],
        mut at: usize,
        mut node: NodeId,
    ) -> Result<(NodeId, usize), i32> {
        let ere = self.ere();
        loop {
            let (min, max);
            match (byte_at(text, at), byte_at(text, at + 1)) {
                // `*` after a leading `^` of a BRE is a character.
                (b'*', _) if !ere && at == self.start + 1 && byte_at(text, self.start) == b'^' => {
                    return Ok((node, at));
                }
                (b'*', _) => (min, max, at) = (0, -1, at + 1),
                (b'+', _) if ere => (min, max, at) = (1, -1, at + 1),
                (b'?', _) if ere => (min, max, at) = (0, 1, at + 1),
                (b'{', _) if ere => (min, max, at) = interval(text, at + 1, ere)?,
                (b'\\', b'+') if !ere => (min, max, at) = (1, -1, at + 2),
                (b'\\', b'?') if !ere => (min, max, at) = (0, 1, at + 2),
                (b'\\', b'{') if !ere => (min, max, at) = interval(text, at + 2, ere)?,
                _ => return Ok((node, at)),
            }
            node = if max == 0 {
                self.ast.empty()?
            } else {
                self.ast.iter(node, min, max)?
            };
        }
    }

    /// Makes `node` the subexpression `id`.
    fn mark(&mut self, mut node: NodeId, id: i32) -> Result<NodeId, i32> {
        if self.relaxed && id != 0 {
            return Ok(node);
        }
        if self.ast.get(node)?.submatch >= 0 {
            let empty = self.ast.empty()?;
            node = self.ast.cat(Some(empty), node)?;
        }
        let marked = self.ast.node(node)?;
        marked.submatch = id;
        marked.submatches += 1;
        Ok(node)
    }

    /// Parses the whole pattern and returns the tree and the number of
    /// subexpressions, including the pattern itself.
    pub fn parse(&mut self, text: &[u8]) -> Result<(NodeId, i32), i32> {
        let ere = self.ere();
        let bar = text.iter().any(|&c| c == b'|');
        let mut stack = Stack::above(1);
        let (mut union, mut branch) = (None, None);
        let (mut id, mut ids, mut depth) = (0, 1, 0u32);
        let mut at = 0;
        loop {
            let opens = if ere {
                byte_at(text, at) == b'('
            } else {
                byte_at(text, at) == b'\\' && byte_at(text, at + 1) == b'('
            };
            if opens {
                stack.push(Outer { union, branch, id }, 3)?;
                (union, branch) = (None, None);
                id = ids;
                ids += 1;
                depth += 1;
                at += if ere { 1 } else { 2 };
                self.start = at;
                continue;
            }
            let closes = if ere {
                byte_at(text, at) == b')' && depth > 0
            } else {
                byte_at(text, at) == b'\\' && byte_at(text, at + 1) == b')'
            };
            self.loose = bar || depth > 0;
            let mut node;
            if closes {
                node = self.ast.empty()?;
            } else {
                (node, at) = self.atom(text, at)?;
            }
            loop {
                (node, at) = self.repetitions(text, at, node)?;
                let joined = self.ast.cat(branch, node)?;
                branch = Some(joined);
                let (bar, close) = match (byte_at(text, at), byte_at(text, at + 1)) {
                    (0, _) => (false, 0),
                    (b'|', _) if ere => (true, 1),
                    (b')', _) if ere && depth > 0 => (false, 1),
                    (b'\\', b'|') if !ere => (true, 2),
                    (b'\\', b')') if !ere => (false, 2),
                    _ => break,
                };
                let whole = self.ast.union(union, joined)?;
                at += close;
                if bar {
                    (union, branch) = (Some(whole), None);
                    self.start = at;
                    break;
                }
                if close == 0 {
                    if depth > 0 {
                        return Err(EPAREN);
                    }
                    return Ok((self.mark(whole, id)?, ids));
                }
                if depth == 0 {
                    return Err(EPAREN);
                }
                depth -= 1;
                node = self.mark(whole, id)?;
                let outer = stack.pop().ok_or(SPACE)?;
                (union, branch, id) = (outer.union, outer.branch, outer.id);
            }
        }
    }
}

/// Whether a BRE branch ends at `at`, so that a `$` before it is an anchor.
fn ends_branch(text: &[u8], at: usize) -> bool {
    match byte_at(text, at) {
        0 => true,
        b'\\' => matches!(byte_at(text, at + 1), b')' | b'|'),
        _ => false,
    }
}
