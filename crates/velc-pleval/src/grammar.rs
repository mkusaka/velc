//! Bounded slice evaluator for ordinary gettext plural expressions.
//! No raw pointer reads, errno writes, catalog lookup, or exported symbol.
use super::value::{BinOp, Literal, binary, decimal_step, finish_literal};
use vstd::prelude::*;

verus! {

pub enum Reject {
    Syntax,
    Depth,
    ReservedLiteral,
    Overflow,
    Arithmetic,
}

pub struct Parsed {
    pub value: u64,
    pub at: usize,
    pub reductions: usize,
}

pub open spec fn bounded(r: Result<Parsed, Reject>, start: usize, len: usize) -> bool {
    match r {
        Ok(p) => start < p.at && p.at <= len && p.reductions <= (p.at - start) as int,
        Err(_) => true,
    }
}

spec fn space(b: u8) -> bool { b == b' ' || b'\t' <= b <= b'\r' }
spec fn digit(b: u8) -> bool { b'0' <= b <= b'9' }

#[allow(clippy::manual_range_contains)]
fn skip(s: &[u8], start: usize) -> (end: usize)
    requires start <= s.len(),
    ensures start <= end <= s.len(),
        end < s.len() ==> !space(s[end as int]),
        forall|j:int| start <= j < end ==> space(#[trigger] s[j]),
{
    let mut i = start;
    while i < s.len()
        invariant start <= i <= s.len(),
                  forall|j:int| start <= j < i ==> space(#[trigger] s[j]),
        decreases s.len() - i
    {
        let c = s[i];
        if !(c == b' ' || (c >= b'\t' && c <= b'\r')) { return i; }
        i += 1;
    }
    i
}

fn take(s: &[u8], at: usize, token: u8) -> (r: Option<usize>)
    ensures r.is_some() == (at < s.len() && s[at as int] == token),
        r.is_some() ==> r.unwrap() as int == at as int + 1 && r.unwrap() <= s.len(),
{
    if at < s.len() && s[at] == token { Some(at + 1) } else { None }
}

spec fn numeric_prefix(s: Seq<u8>, start: int, end: int) -> int
    decreases end - start
{
    if start >= end { 0 } else {
        10 * numeric_prefix(s, start, end - 1) + s[end - 1] as int - b'0' as int
    }
}

fn decimal(s: &[u8], start: usize) -> (r: Result<Parsed, Reject>)
    requires start < s.len(), digit(s[start as int]),
    ensures bounded(r, start, s.len()),
{
    let mut end = start;
    let mut acc = Some(0u64);
    while end < s.len() && s[end] >= b'0' && s[end] <= b'9'
        invariant start <= end <= s.len(),
                  start < s.len(), digit(s[start as int]),
                  end < s.len() || start < end,
                  0 <= numeric_prefix(s@, start as int, end as int),
                  acc.is_some() == (numeric_prefix(s@, start as int, end as int) <= u64::MAX as int),
                  acc.is_some() ==> acc.unwrap() as int == numeric_prefix(s@, start as int, end as int),
        decreases s.len() - end
    {
        let c = s[end];
        reveal_with_fuel(numeric_prefix, 2);
        acc = decimal_step(acc, c - b'0');
        end += 1;
    }
    assert(start < end);
    match finish_literal(acc) {
        Literal::Value(value) => Ok(Parsed { value, at: skip(s, end), reductions: 0 }),
        Literal::ReservedMax => Err(Reject::ReservedLiteral),
        Literal::Overflow => Err(Reject::Overflow),
    }
}

spec fn rank(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::Equal | BinOp::NotEqual => 3,
        BinOp::GreaterEqual | BinOp::LessEqual | BinOp::Greater | BinOp::Less => 4,
        BinOp::Add | BinOp::Subtract => 5,
        BinOp::Multiply | BinOp::Remainder | BinOp::Divide => 6,
    }
}

fn precedence(op: BinOp) -> (r: u8)
    ensures r == rank(op), 1 <= r <= 6,
{
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::Equal | BinOp::NotEqual => 3,
        BinOp::GreaterEqual | BinOp::LessEqual | BinOp::Greater | BinOp::Less => 4,
        BinOp::Add | BinOp::Subtract => 5,
        BinOp::Multiply | BinOp::Remainder | BinOp::Divide => 6,
    }
}

fn operator(s: &[u8], at: usize) -> (t: Option<(BinOp, usize)>)
    ensures t.is_some() ==> at < t.unwrap().1 <= s.len()
        && t.unwrap().1 as int <= at as int + 2,
{
    if at >= s.len() { return None; }
    let after = at + 1;
    let next = if after < s.len() { s[after] } else { 0 };
    let (op, wide) = match (s[at], next) {
        (b'|', b'|') => (BinOp::Or, true),
        (b'&', b'&') => (BinOp::And, true),
        (b'=', b'=') => (BinOp::Equal, true),
        (b'!', b'=') => (BinOp::NotEqual, true),
        (b'>', b'=') => (BinOp::GreaterEqual, true),
        (b'<', b'=') => (BinOp::LessEqual, true),
        (b'>', _) => (BinOp::Greater, false),
        (b'<', _) => (BinOp::Less, false),
        (b'+', _) => (BinOp::Add, false),
        (b'-', _) => (BinOp::Subtract, false),
        (b'*', _) => (BinOp::Multiply, false),
        (b'%', _) => (BinOp::Remainder, false),
        (b'/', _) => (BinOp::Divide, false),
        _ => return None,
    };
    if wide {
        assert(after < s.len());
        Some((op, after + 1))
    } else {
        Some((op, after))
    }
}

#[allow(clippy::manual_range_contains)]
fn primary(s: &[u8], start: usize, n: u64, fuel: u8) -> (r: Result<Parsed, Reject>)
    requires start <= s.len(),
    ensures bounded(r, start, s.len()),
    decreases fuel,
{
    if fuel == 0 { return Err(Reject::Depth); }
    let i = skip(s, start);
    if i >= s.len() { return Err(Reject::Syntax); }
    let b = s[i];
    if b >= b'0' && b <= b'9' {
        decimal(s, i)
    } else if b == b'n' {
        Ok(Parsed { value: n, at: skip(s, i + 1), reductions: 0 })
    } else if b == b'(' {
        match expr(s, i + 1, n, fuel - 1) {
            Ok(p) => match take(s, p.at, b')') {
                Some(end) => Ok(Parsed { value: p.value, at: skip(s, end), reductions: p.reductions }),
                None => Err(Reject::Syntax),
            },
            Err(e) => Err(e),
        }
    } else if b == b'!' {
        match primary(s, i + 1, n, fuel - 1) {
            Ok(p) => Ok(Parsed { value: (p.value == 0) as u64, at: p.at, reductions: p.reductions + 1 }),
            Err(e) => Err(e),
        }
    } else {
        Err(Reject::Syntax)
    }
}

#[allow(clippy::question_mark)] // Explicit Verus Result branches.
fn bin(s: &[u8], start: usize, n: u64, floor: u8, fuel: u8) -> (r: Result<Parsed, Reject>)
    requires start <= s.len(),
    ensures bounded(r, start, s.len()),
    decreases fuel,
{
    if fuel == 0 { return Err(Reject::Depth); }
    let mut p = match primary(s, start, n, fuel - 1) {
        Ok(t) => t, Err(e) => return Err(e),
    };
    loop
        invariant start < p.at <= s.len(), p.reductions <= (p.at - start) as int,
                  fuel > 0,
        decreases s.len() - p.at
    {
        let (op, after) = match operator(s, p.at) {
            Some(t) => t, None => return Ok(p),
        };
        let rank = precedence(op);
        if rank <= floor { return Ok(p); }
        let q = match bin(s, after, n, rank, fuel - 1) {
            Ok(t) => t, Err(e) => return Err(e),
        };
        // The right operand has already been evaluated: && and || use
        // that value, rather than short-circuiting the recursive parser.
        let value = match binary(op, p.value, q.value) {
            Some(v) => v, None => return Err(Reject::Arithmetic),
        };
        p = Parsed { value, at: q.at, reductions: p.reductions + q.reductions + 1 };
    }
}

fn select(a: Parsed, yes: Parsed, no: Parsed, _start: usize) -> (r: Parsed)
    requires _start < a.at < yes.at < no.at,
             a.reductions <= (a.at - _start) as int,
             yes.reductions < (yes.at - a.at) as int,
             no.reductions < (no.at - yes.at) as int,
    ensures r.value == if a.value == 0 { no.value } else { yes.value },
            r.at == no.at,
            r.reductions as int == a.reductions as int + yes.reductions as int + no.reductions as int + 1,
            r.reductions <= (r.at - _start) as int,
{
    Parsed {
        value: if a.value == 0 { no.value } else { yes.value },
        at: no.at,
        reductions: a.reductions + yes.reductions + no.reductions + 1,
    }
}

#[allow(clippy::question_mark)] // Explicit Verus Result branches.
fn expr(s: &[u8], start: usize, n: u64, fuel: u8) -> (r: Result<Parsed, Reject>)
    requires start <= s.len(),
    ensures bounded(r, start, s.len()),
    decreases fuel,
{
    if fuel == 0 { return Err(Reject::Depth); }
    let a = match bin(s, start, n, 0, fuel - 1) {
        Ok(t) => t, Err(e) => return Err(e),
    };
    let after_question = match take(s, a.at, b'?') {
        Some(end) => end, None => return Ok(a),
    };
    let yes = match expr(s, after_question, n, fuel - 1) {
        Ok(t) => t, Err(e) => return Err(e),
    };
    let after_colon = match take(s, yes.at, b':') {
        Some(end) => end, None => return Err(Reject::Syntax),
    };
    let no = match expr(s, after_colon, n, fuel - 1) {
        Ok(t) => t, Err(e) => return Err(e),
    };
    Ok(select(a, yes, no, start))
}

pub fn evaluate(s: &[u8], n: u64) -> (r: Result<Parsed, Reject>)
    ensures bounded(r, 0, s.len()),
            match r { Ok(p) => s[(p.at - 1) as int] == b';', Err(_) => true },
{
    match expr(s, 0, n, 100) {
        Ok(p) => match take(s, p.at, b';') {
            Some(end) => Ok(Parsed { value: p.value, at: end, reductions: p.reductions }),
            None => Err(Reject::Syntax),
        },
        Err(e) => Err(e),
    }
}
}
