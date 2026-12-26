//! Bounded POSIX wide positional argument planning. Plan validation completes
//! before the format can write any output or consume caller argument storage.
#![allow(clippy::manual_range_contains)]
use super::*;
use vstd::prelude::*;
const NL_ARGMAX: usize = 9;
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Kind {
    Empty = 0,
    Int,
    Word,
    Double,
    Extended,
    Pointer,
    Bytes,
    Wide,
    Count8,
    Count16,
    Count32,
    Count64,
}
#[derive(Clone, Copy)]
enum Value {
    Empty,
    Int(i32),
    Word(u64),
    Double(u64),
    Extended(super::Significand, u16),
    Pointer(*const u8),
}
verus! {
fn position_slot(n:u8)->(r:Option<usize>)
 ensures r.is_some()==(1<=n<=9),
   r.is_some() ==> r.unwrap() as int==n as int-1 && r.unwrap()<9
{if n>=1 && n<=9{Some((n-1) as usize)}else{None}}
fn position_mode(old:u8,index:u8)->(r:Option<u8>)
 requires old<=2
 ensures r.is_some()==(old==0 || old==if index==0{1u8}else{2u8}),
   r.is_some() ==> r.unwrap()==if index==0{1u8}else{2u8}
{let want=if index==0{1}else{2};if old==0||old==want{Some(want)}else{None}}
/// All pointers, which come last, are read in the same way.
fn position_type_admits(old:u8,new:u8)->(r:bool)
 ensures r==(old==0||old==new||(old>=5&&new>=5))
{old==0||old==new||(old>=5&&new>=5)}
}
pub(super) struct Plan {
    kinds: [Kind; NL_ARGMAX],
    high: usize,
    mode: u8,
}
impl Plan {
    fn add(&mut self, pos: u8, kind: Kind) -> Res {
        self.mode = position_mode(self.mode, pos).ok_or(EINVAL)?;
        if pos != 0 {
            let i = position_slot(pos).ok_or(EINVAL)?;
            let old = self.kinds.get_mut(i).ok_or(EINVAL)?;
            if !position_type_admits(*old as u8, kind as u8) {
                return Err(EINVAL);
            }
            *old = kind;
            self.high = self.high.max(i + 1);
        }
        Ok(())
    }
    fn add_spec(&mut self, s: &Directive) -> Res {
        if let Field::Star(i) = s.width {
            self.add(i, Kind::Int)?;
        }
        if let Some(Field::Star(i)) = s.prec {
            self.add(i, Kind::Int)?;
        }
        let ty = s.arg_kind()?;
        if ty == Kind::Empty {
            if s.index != 0 {
                return Err(EINVAL);
            }
        } else {
            self.add(s.index, ty)?;
        }
        Ok(())
    }
}
pub(super) struct Access<'a> {
    seq: &'a mut VaList,
    stored: Option<[Value; NL_ARGMAX]>,
}
impl<'a> Access<'a> {
    /// The reference checks a format up to the first conversion that takes an
    /// argument before it writes anything.
    fn sequential(fmt: *const i32, seq: &'a mut VaList) -> Result<Self, i32> {
        let mut s = Source(fmt);
        while let Some(d) = s.next_directive()? {
            if d.arg_kind()? != Kind::Empty {
                break;
            }
            if d.index != 0 {
                return Err(EINVAL);
            }
        }
        Ok(Self { seq, stored: None })
    }
    pub(super) fn new(fmt: *const i32, seq: &'a mut VaList) -> Result<Self, i32> {
        if unsafe { wcschr(fmt, i32::from(b'$')) }.is_null() {
            return Self::sequential(fmt, seq);
        }
        let mut plan = Plan {
            kinds: [Kind::Empty; NL_ARGMAX],
            high: 0,
            mode: 0,
        };
        let mut s = Source(fmt);
        // Avoid a preflight error changing normal sequential formatting merely
        // because its literal text happened to contain a dollar sign.
        let mut seen_pos = false;
        loop {
            let d = match s.next_directive() {
                Ok(Some(d)) => d,
                Ok(None) => break,
                Err(e) if seen_pos => return Err(e),
                Err(_) => break,
            };
            seen_pos |=
                d.index != 0 || d.width.is_indexed() || d.prec.is_some_and(Field::is_indexed);
            if let Err(e) = plan.add_spec(&d) {
                if seen_pos {
                    return Err(e);
                }
                break;
            }
        }
        if !seen_pos {
            return Self::sequential(fmt, seq);
        }
        let mut a = Self { seq, stored: None };
        let used = plan.kinds.get(..plan.high).ok_or(EINVAL)?;
        if plan.mode != 2 || used.contains(&Kind::Empty) {
            return Err(EINVAL);
        }
        let mut values = [Value::Empty; NL_ARGMAX];
        for (slot, &k) in values.iter_mut().zip(used) {
            *slot = match k {
                Kind::Int => Value::Int(a.seq.int()?),
                Kind::Word => Value::Word(a.seq.word()?),
                Kind::Double => Value::Double(a.seq.double_bits()?),
                Kind::Extended => {
                    let (sig, se) = a.seq.long_double_bits();
                    Value::Extended(sig, se)
                }
                Kind::Pointer
                | Kind::Bytes
                | Kind::Wide
                | Kind::Count8
                | Kind::Count16
                | Kind::Count32
                | Kind::Count64 => Value::Pointer(a.seq.pointer()?),
                Kind::Empty => return Err(EINVAL),
            };
        }
        a.stored = Some(values);
        Ok(a)
    }
    fn argument(&self, index: u8) -> Result<Option<Value>, i32> {
        match &self.stored {
            None if index == 0 => Ok(None),
            Some(v) => Ok(Some(
                *v.get(position_slot(index).ok_or(EINVAL)?).ok_or(EINVAL)?,
            )),
            _ => Err(EINVAL),
        }
    }
    pub(super) fn int(&mut self, pos: u8) -> Result<i32, i32> {
        match self.argument(pos)? {
            None => self.seq.int(),
            Some(Value::Int(v)) => Ok(v),
            _ => Err(EINVAL),
        }
    }
    pub(super) fn word(&mut self, pos: u8) -> Result<u64, i32> {
        match self.argument(pos)? {
            None => self.seq.word(),
            Some(Value::Word(v)) => Ok(v),
            _ => Err(EINVAL),
        }
    }
    pub(super) fn double_bits(&mut self, pos: u8) -> Result<u64, i32> {
        match self.argument(pos)? {
            None => self.seq.double_bits(),
            Some(Value::Double(v)) => Ok(v),
            _ => Err(EINVAL),
        }
    }
    pub(super) fn long_double_bits(&mut self, pos: u8) -> Result<(super::Significand, u16), i32> {
        match self.argument(pos)? {
            None => Ok(self.seq.long_double_bits()),
            Some(Value::Extended(sig, se)) => Ok((sig, se)),
            _ => Err(EINVAL),
        }
    }
    pub(super) fn pointer(&mut self, pos: u8) -> Result<*const u8, i32> {
        match self.argument(pos)? {
            None => self.seq.pointer(),
            Some(Value::Pointer(v)) => Ok(v),
            _ => Err(EINVAL),
        }
    }
}
unsafe extern "C" {
    fn wcschr(s: *const i32, c: i32) -> *const i32;
}
