//! Bounded POSIX wide positional argument planning. Plan validation completes
//! before the format can write any output or consume caller argument storage.
#![allow(clippy::collapsible_if, clippy::manual_range_contains)]
use super::super::super::caller::{at, at_mut};
use super::*;
unsafe extern "C" {
    fn wcschr(s: *const i32, c: i32) -> *const i32;
}
verus! {
const NL_ARGMAX:usize=9;
impl Kind {
    /// The kinds that are pointers come last.
    #[inline(always)]
    pub(super) fn code(self)->(r:u8)
        ensures r==0 <==> self is Empty,
    {
        match self {
            Kind::Empty=>0,
            Kind::Int=>1,
            Kind::Word=>2,
            Kind::Double=>3,
            Kind::Extended=>4,
            Kind::Pointer=>5,
            Kind::Bytes=>6,
            Kind::Wide=>7,
            Kind::Count8=>8,
            Kind::Count16=>9,
            Kind::Count32=>10,
            Kind::Count64=>11,
        }
    }
}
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

struct Plan {
    kinds:[Kind;NL_ARGMAX],
    high:usize,
    mode:u8,
}
impl Plan {
    spec fn fits(self)->bool {self.high<=NL_ARGMAX && self.mode<=2}
    fn add(&mut self,pos:u8,kind:Kind)->(r:Res)
        requires old(self).fits(),
        ensures final(self).fits(),
    {
        self.mode=match position_mode(self.mode,pos) {Some(m)=>m,None=>return Err(EINVAL)};
        if pos==0 {return Ok(());}
        let Some(i)=position_slot(pos) else {return Err(EINVAL);};
        if !position_type_admits(self.kinds[i].code(),kind.code()) {return Err(EINVAL);}
        self.kinds[i]=kind;
        if self.high<i+1 {self.high=i+1;}
        Ok(())
    }
    fn add_spec(&mut self,s:&Directive)->(r:Res)
        requires old(self).fits(),
        ensures final(self).fits(),
    {
        if let Field::Star(i)=s.width {self.add(i,Kind::Int)?;}
        if let Some(Field::Star(i))=s.prec {self.add(i,Kind::Int)?;}
        let ty=s.arg_kind()?;
        if ty.code()==0 {
            return if s.index!=0 {Err(EINVAL)} else {Ok(())};
        }
        self.add(s.index,ty)
    }
    /// Every argument up to the last one has a kind.
    fn complete(&self)->(r:bool)
        requires self.fits(),
        ensures r==forall |i:int| 0<=i<self.high ==> !(#[trigger] self.kinds[i] is Empty),
    {
        let mut i=0;
        while i<self.high
            invariant i<=self.high<=NL_ARGMAX,forall |j:int| 0<=j<i ==> !(#[trigger] self.kinds[j] is Empty),
            decreases self.high-i,
        {
            if at(&self.kinds,i).code()==0 {return false;}
            i+=1;
        }
        true
    }
}
/// The arguments, in their order or by position.
pub(super) struct Access<'a> {
    seq:&'a mut Args,
    stored:Option<[Value;NL_ARGMAX]>,
}
/// Only such a format can have positions.
#[verifier::external_body]
fn has_dollar(fmt:&Text<'_,i32>)->bool {
    // SAFETY: a string that ends.
    !unsafe{wcschr(fmt.place(),i32::from(b'$'))}.is_null()
}
/// The reference checks a format up to the first conversion that takes an
/// argument before it writes anything.
fn sequential(fmt:&Text<'_,i32>)->Res {
    let mut s=Source(fmt.again());
    loop
        decreases s.left(),
    {
        let Some(d)=s.next_directive()? else {return Ok(());};
        if d.arg_kind()?.code()!=0 {return Ok(());}
        if d.index!=0 {return Err(EINVAL);}
    }
}
/// The kinds of the arguments, or none if the format has no positions.
fn positions(fmt:&Text<'_,i32>)->(r:Result<Option<Plan>,i32>)
    ensures r matches Ok(Some(plan)) ==> plan.fits(),
{
    let mut plan=Plan{kinds:[Kind::Empty;NL_ARGMAX],high:0,mode:0};
    let mut s=Source(fmt.again());
    // Avoid a preflight error changing normal sequential formatting merely
    // because its literal text happened to contain a dollar sign.
    let mut seen=false;
    loop
        invariant plan.fits(),
        decreases s.left(),
    {
        let d=match s.next_directive() {
            Ok(Some(d))=>d,
            Ok(None)=>break,
            Err(e)=>{
                if seen {return Err(e);}
                break;
            }
        };
        if d.index!=0 || d.width.is_indexed() {seen=true;}
        if let Some(f)=d.prec {
            if f.is_indexed() {seen=true;}
        }
        if let Err(e)=plan.add_spec(&d) {
            if seen {return Err(e);}
            break;
        }
    }
    if !seen {return Ok(None);}
    if plan.mode!=2 || !plan.complete() {return Err(EINVAL);}
    Ok(Some(plan))
}
/// # Safety
/// The format names the kinds of the arguments that the program gave.
impl<'a> Access<'a> {
    pub(super) unsafe fn new(fmt:&Text<'_,i32>,seq:&'a mut Args)->Result<Self,i32> {
        let plan=if has_dollar(fmt) {positions(fmt)?} else {None};
        let Some(plan)=plan else {
            sequential(fmt)?;
            return Ok(Self{seq,stored:None});
        };
        let mut values=[Value::Empty;NL_ARGMAX];
        let mut i=0;
        while i<plan.high
            invariant plan.fits(),
            decreases plan.high-i,
        {
            let value=match *at(&plan.kinds,i) {
                Kind::Int=>Value::Int(unsafe{seq.int()}?),
                Kind::Word=>Value::Word(unsafe{seq.word()}?),
                Kind::Double=>Value::Double(unsafe{seq.double_bits()}?),
                Kind::Extended=>{
                    let (sig,se)=unsafe{seq.long_double_bits()};
                    Value::Extended(sig,se)
                }
                Kind::Empty=>return Err(EINVAL),
                _=>Value::Pointer(unsafe{seq.pointer()}?),
            };
            *at_mut(&mut values,i)=value;
            i+=1;
        }
        Ok(Self{seq,stored:Some(values)})
    }
    /// The argument at a position, or none if they are taken in their order.
    fn argument(&self,index:u8)->Result<Option<Value>,i32> {
        match &self.stored {
            None=>if index==0 {Ok(None)} else {Err(EINVAL)},
            Some(v)=>match position_slot(index) {Some(i)=>Ok(Some(v[i])),None=>Err(EINVAL)},
        }
    }
    pub(super) unsafe fn int(&mut self,pos:u8)->Result<i32,i32> {
        match self.argument(pos)? {
            None=>unsafe{self.seq.int()},
            Some(Value::Int(v))=>Ok(v),
            _=>Err(EINVAL),
        }
    }
    pub(super) unsafe fn word(&mut self,pos:u8)->Result<u64,i32> {
        match self.argument(pos)? {
            None=>unsafe{self.seq.word()},
            Some(Value::Word(v))=>Ok(v),
            _=>Err(EINVAL),
        }
    }
    pub(super) unsafe fn double_bits(&mut self,pos:u8)->Result<u64,i32> {
        match self.argument(pos)? {
            None=>unsafe{self.seq.double_bits()},
            Some(Value::Double(v))=>Ok(v),
            _=>Err(EINVAL),
        }
    }
    pub(super) unsafe fn long_double_bits(&mut self,pos:u8)->Result<(Significand,u16),i32> {
        match self.argument(pos)? {
            None=>Ok(unsafe{self.seq.long_double_bits()}),
            Some(Value::Extended(sig,se))=>Ok((sig,se)),
            _=>Err(EINVAL),
        }
    }
    pub(super) unsafe fn pointer(&mut self,pos:u8)->Result<*const u8,i32> {
        match self.argument(pos)? {
            None=>unsafe{self.seq.pointer()},
            Some(Value::Pointer(v))=>Ok(v),
            _=>Err(EINVAL),
        }
    }
}
// The verifier adds an impl to each enum. Behind the others it changes no symbol.
#[derive(Clone,Copy)]
pub(super) enum Kind {
    Empty,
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
#[derive(Clone,Copy)]
enum Value {
    Empty,
    Int(i32),
    Word(u64),
    Double(u64),
    Extended(Significand,u16),
    Pointer(*const u8),
}
}
