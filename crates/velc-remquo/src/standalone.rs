#![no_std]
//! Exact integer shift division with the pinned remainder/quotient ABI.
#[cfg(target_arch = "aarch64")]
use crate::arch::fp;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::arch::global_asm;
use vstd::prelude::*;

verus! {
#[allow(unused_imports)]
use vstd::bits::*;
#[allow(unused_imports)]
use vstd::arithmetic::{div_mod::*,power2::*};

proof fn add_low(x:int,b:int,m:int)
    requires m>0
    ensures (x+b)%m==(x%m+b)%m
{
    let z=x%m+b;
    lemma_fundamental_div_mod(x,m);
    lemma_fundamental_div_mod(z,m);
    let a=x/m;
    let c=z/m;
    assert(a*m==m*a && c*m==m*c) by(nonlinear_arith);
    assert(x+b==(a+c)*m+z%m) by(nonlinear_arith)
        requires x==a*m+x%m, z==x%m+b, z==c*m+z%m;
    lemma_fundamental_div_mod_converse(x+b,m,a+c,z%m);
}
#[inline(always)]
fn quotient(x:u64,y:u64,shift:u32)->(out:(u64,u32))
    requires y>0, x<0x20000000000000, y<0x20000000000000,
        x<y*2, shift<=2098
    ensures out.0<y, out.1<0x80000000,
      out.0 as int == (x as int*pow2(shift as nat) as int)%y as int,
      out.1 as int == ((x as int*pow2(shift as nat) as int)/y as int)%2147483648
{
    // The caller contracts unary normalization to produce a nonzero divisor.
    // Keep the check in Rust, so code generation never introduces a host panic call.
    if y==0 {return (0,0);}
    let (mut r,mut q)=if x>=y {(x-y,1u32)}else{(x,0u32)};
    let mut completed=0u32;
    let ghost mut total=q as int;
    proof {
        lemma_pow2(0);
        vstd::arithmetic::power::lemma_pow0(2);
        lemma_small_mod(total as nat,2147483648nat);
        assert(total*y as int+r as int==x as int) by(nonlinear_arith)
          requires (total==1 && r as int==x as int-y as int) || (total==0 && r==x);
    }
    while completed<shift
      invariant
        y>0, x<0x20000000000000, y<0x20000000000000,
        r<y, q<0x80000000, completed<=shift,
        q as int==total%2147483648,
        0<=total, total*y as int+r as int==x as int*pow2(completed as nat) as int
      decreases shift-completed
    {
        let ghost old=total;
        let ghost rr=r;
        let ghost qq=q;
        let ghost done=completed;
        let n=if shift-completed>=11 {11u32}else{shift-completed};
        assert(0<n<=11);
        let scale=1u64<<n;
        assert(scale<=2048 && (n==1 ==> scale==2)) by(bit_vector) requires n<=11,scale==1u64<<n;
        assert(1<=u64::MAX>>n && r<=u64::MAX>>n) by(bit_vector) requires r<0x20000000000000,n<=11;
        proof { lemma_u64_mul_pow2_le_max_iff_max_shr(r,n as u64,u64::MAX);
            lemma_u64_mul_pow2_le_max_iff_max_shr(1,n as u64,u64::MAX);
            lemma_u64_shl_is_mul(r,n as u64); lemma_u64_shl_is_mul(1,n as u64); }
        let v=r<<n;
        assert(v==r<<(n as u64) && scale==1u64<<(n as u64)) by(bit_vector)
            requires v==r<<n,scale==1u64<<n;
        assert(v as int==r as int*scale as int && scale as int==pow2(n as nat) as int);
        let digit;
        if n==1 {
            digit=if v>=y {1}else{0};
            r=if digit==1 {v-y}else{v};
            assert(v<2*y) by(nonlinear_arith)
                requires rr<y, v as int==rr as int*scale as int, scale==2;
            assert(v as int==digit as int*y as int+r as int) by(nonlinear_arith)
                requires (digit==0 && r==v) || (digit==1 && r as int==v as int-y as int);
        } else {
            digit=v/y;
            r=v%y;
            proof { lemma_fundamental_div_mod(v as int,y as int); }
            assert(v as int==digit as int*y as int+r as int) by(nonlinear_arith)
                requires v as int==y as int*digit as int+r as int;
        }
        assert(scale>0) by(bit_vector) requires n<=11,scale==1u64<<n;
        assert((v as int) < y as int*scale as int) by(nonlinear_arith)
            requires v as int==rr as int*scale as int, rr<y, scale>0;
        if digit>=scale {
            assert(v as int >= y as int*scale as int) by(nonlinear_arith)
              requires v as int==digit as int*y as int+r as int,digit>=scale,y>0,0<=r as int;
            assert(false);
        }
        assert(q as int*scale as int+(digit as int)<0x80000000000) by(nonlinear_arith)
          requires q<0x80000000,scale<=2048,digit<scale;
        let t=q as u64*scale+digit;
        let low=t&0x7fffffff;
        assert(low<0x80000000) by(bit_vector) requires low==t&0x7fffffff;
        q=low as u32;
        assert(q as u64==t%2147483648u64) by(bit_vector) requires q==(t&0x7fffffff) as u32;
        proof {
          total=old*scale as int+digit as int;
          lemma_mul_mod_noop_left(old,scale as int,2147483648);
          add_low(old*scale as int,digit as int,2147483648);
          add_low(qq as int*scale as int,digit as int,2147483648);
          lemma_pow2_adds(done as nat,n as nat);
        }
        assert(total*y as int+r as int==(old*y as int+rr as int)*scale as int) by(nonlinear_arith)
          requires total==old*scale as int+digit as int,
             v as int==digit as int*y as int+r as int, v as int==rr as int*scale as int;
        assert((x as int*pow2(done as nat) as int)*scale as int==x as int*(pow2(done as nat) as int*scale as int)) by(nonlinear_arith);
        completed+=n;
    }
    proof {
      lemma_fundamental_div_mod_converse(x as int*pow2(shift as nat) as int,y as int,total,r as int);
    }
    (r,q)
}

#[inline(always)]
fn normalize(x:u64,p:u32)->(out:(u64,u32))
    requires 0<x, p==23||p==52, x<0x20000000000000,
      x<2*(1u64<<p)
    ensures out.1<=p, (1u64<<p)<=out.0<2*(1u64<<p),
        out.0==x<<out.1, out.0>>out.1==x
{
    let h=1u64<<p;
    assert(h==0x800000 || h==0x10000000000000) by(bit_vector) requires p==23||p==52, h==1u64<<p;
    let lz=x.leading_zeros();
    let proposed=lz.saturating_sub(63-p);
    if proposed<=p {
        let n=x<<proposed;
        if h<=n && n<2*h && (n>>proposed)==x {return(n,proposed);}
    }
    let mut n=x;
    let mut shift=0u32;
    assert(x<<0u32==x && x>>0u32==x) by(bit_vector);
    while n<h
        invariant 0<x, p==23||p==52, h==1u64<<p, h<=0x10000000000000,
         n<2*h, shift<=p, n==x<<shift, n>>shift==x
        decreases p-shift
    {
        assert(shift<p) by(bit_vector) requires n<h, h==1u64<<p,n>>shift==x,x>0,p==23||p==52,shift<=p;
        let ghost prev=n;
        let ghost ps=shift;
        n<<=1u32;shift+=1;
        assert(n<2*h) by(bit_vector) requires prev<h,h<=0x10000000000000,n==prev<<1u32;
        assert(n==x<<shift && n>>shift==x) by(bit_vector)
          requires ps<52, prev<=0x10000000000000, prev==x<<ps, prev>>ps==x,
                   n==prev<<1u32, shift==ps.wrapping_add(1);
    }
    (n,shift)
}

#[inline(always)]
fn qsign(q:u32,inc:bool,n:bool)->(r:i32)
    requires q<0x80000000
    ensures (if n {-(r as int)}else{r as int})==(q as int+if inc {1int}else{0int})%2147483648
{
    let a=q+inc as u32;
    let b=a&0x7fffffff;
    assert(b<0x80000000 && b==a%2147483648) by(bit_vector) requires b==a&0x7fffffff;
    if n {-(b as i32)}else{b as i32}
}

#[inline(always)]
fn pack(n:u64,e:i32,p:u32)->(r:u64)
    requires p==23||p==52, -(p as int)+1<=e<=2046,
      (1u64<<p)<=n < 2*(1u64<<p)
    ensures if e>0 {r>>p==e as u64 && ((r&(1u64<<p).wrapping_sub(1)) | (1u64<<p)) == n}
            else {r==n>>((1-e) as u32) && r < (1u64<<p)}
{
    if e>0 {
        let frac=n-(1u64<<p);
        let r=frac|((e as u64)<<p);
        assert(r>>p==e as u64 && (r&(1u64<<p).wrapping_sub(1)) | (1u64<<p) == n) by(bit_vector)
          requires e>0,e<=2046,p==23||p==52, (1u64<<p)<=n,
          n < (1u64<<p)*2, frac==n.wrapping_sub(1u64<<p), r==frac|((e as u64)<<p);
        r
    } else {
        let s=(1-e) as u32;
        let r=n>>s;
        assert(r < (1u64<<p)) by(bit_vector)
          requires p==23||p==52,0<s<=p,n<2*(1u64<<p),r==n>>s;
        r
    }
}
}

#[inline(always)]
fn unpack(x: u64, p: u32) -> (u64, i32) {
    let h = 1u64 << p;
    let e = (x >> p) as i32;
    if e == 0 {
        let (n, s) = normalize(x, p);
        (n, 1 - s as i32)
    } else {
        ((x & (h - 1)) | h, e)
    }
}
#[inline(always)]
fn split(x: u64, y: u64, p: u32, emax: u64) -> (u8, u64, u32) {
    let sign = 1u64 << (p + if p == 52 { 11 } else { 8 });
    let xb = x & (sign - 1);
    let yb = y & (sign - 1);
    if yb == 0 || yb > (emax << p) || xb >= (emax << p) {
        return (1, 0, 0);
    }
    if xb == 0 {
        return (0, x, 0);
    }
    let (a, ex) = unpack(xb, p);
    let (b, ey) = unpack(yb, p);
    if ex < ey {
        return if ex + 1 == ey { (3, xb, 0) } else { (0, x, 0) };
    }
    let (r, q) = quotient(a, b, (ex - ey) as u32);
    if r == 0 {
        return (0, x & sign, q);
    }
    let (n, s) = normalize(r, p);
    let e = ey - s as i32;
    let bits = pack(n, e, p);
    (
        if e == ey {
            2
        } else if e + 1 == ey {
            3
        } else {
            4
        },
        bits,
        q,
    )
}

#[cfg(target_arch = "x86_64")]
macro_rules! wrap {
 ($t:ty,$u:ty,$p:expr,$max:expr,$mv:literal,$greg:literal,$greg1:literal,$mul:literal,$div:literal,$sub:literal,$add:literal,$cmp:literal,
  $remquo:ident,$remainder:ident,$inner:ident) => {
    #[inline(always)] fn $inner(x:$t,y:$t)->($t,i32) {
        let (xk,yk):($u,$u);
        unsafe{asm!(concat!($mv," ",$greg," , {x}"),concat!($mv," ", $greg1," , {y}"),
          r0=lateout(reg)xk,r1=lateout(reg)yk,x=in(xmm_reg)x,y=in(xmm_reg)y,
          options(nostack,nomem,preserves_flags,pure));}
        let (route,bits,q)=split(xk as u64,yk as u64,$p,$max);
        let signed=(xk^yk)>>(<$u>::BITS-1)!=0;
        if route==0 {return(<$t>::from_bits(bits as $u),qsign(q,false,signed));}
        if route==1 {
            let mut z=x;
            unsafe{asm!(concat!($mul," {z}, {y}"),concat!($div," {z}, {z}"),z=inout(xmm_reg)z,y=in(xmm_reg)y,
              options(nostack,nomem,preserves_flags));}
            return(z,0);
        }
        let mut r=<$t>::from_bits(bits as $u);
        let yy=<$t>::from_bits(yk&(<$u>::MAX>>1));
        let inc=if route==2 {true} else if route==3 {
            let (gt,eq):(u8,u8);
            unsafe{asm!(concat!($add," {t}, {t}"),concat!($cmp," {t}, {y}"),"seta {gt}","sete {eq}",
              t=inout(xmm_reg)r=>_,y=in(xmm_reg)yy,gt=lateout(reg_byte)gt,eq=lateout(reg_byte)eq,options(nostack,nomem));}
            gt!=0||(eq!=0&&(q&1)!=0)
        } else{false};
        if inc {unsafe{asm!(concat!($sub," {r}, {y}"),r=inout(xmm_reg)r,y=in(xmm_reg)yy,
             options(nostack,nomem,preserves_flags));}}
        (if xk>>(<$u>::BITS-1)!=0{-r}else{r},qsign(q,inc,signed))
    }
    /// # Safety
    /// The caller must supply a pointer writable for one C int.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn $remquo(x:$t,y:$t,q:*mut i32)->$t{
        unsafe{q.write_volatile(0);}
        let (f,i)=$inner(x,y);
        unsafe{q.write(i);}
        f
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn $remainder(x:$t,y:$t)->$t{$inner(x,y).0}
 };
}

#[cfg(target_arch = "x86_64")]
wrap!(
    f64, u64, 52, 2047, "movq", "{r0}", "{r1}", "mulsd", "divsd", "subsd", "addsd", "comisd",
    remquo, remainder, do64
);
#[cfg(target_arch = "x86_64")]
wrap!(
    f32, u32, 23, 255, "movd", "{r0:e}", "{r1:e}", "mulss", "divss", "subss", "addss", "comiss",
    remquof, remainderf, do32
);
#[cfg(target_arch = "aarch64")]
macro_rules! wrap {
    ($t:ty, $u:ty, $p:expr, $max:expr, $mul:ident, $div:ident, $sub:ident, $add:ident,
     $gt:ident, $eq:ident, $remquo:ident, $remainder:ident, $inner:ident) => {
        #[inline(always)]
        fn $inner(x: $t, y: $t) -> ($t, i32) {
            let (xk, yk): ($u, $u) = (x.to_bits(), y.to_bits());
            let (route, bits, q) = split(xk as u64, yk as u64, $p, $max);
            let signed = (xk ^ yk) >> (<$u>::BITS - 1) != 0;
            if route == 0 {
                return (<$t>::from_bits(bits as $u), qsign(q, false, signed));
            }
            if route == 1 {
                let z = fp::$mul(x, y);
                return (fp::$div(z, z), 0);
            }
            let mut r = <$t>::from_bits(bits as $u);
            let yy = <$t>::from_bits(yk & (<$u>::MAX >> 1));
            let inc = if route == 2 {
                true
            } else if route == 3 {
                let t = fp::$add(r, r);
                fp::$gt(t, yy) || (fp::$eq(t, yy) && (q & 1) != 0)
            } else {
                false
            };
            if inc {
                r = fp::$sub(r, yy);
            }
            (
                if xk >> (<$u>::BITS - 1) != 0 { -r } else { r },
                qsign(q, inc, signed),
            )
        }
        /// # Safety
        /// The caller must supply a pointer writable for one C int.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $remquo(x: $t, y: $t, q: *mut i32) -> $t {
            unsafe { q.write_volatile(0) };
            let (f, i) = $inner(x, y);
            unsafe { q.write(i) };
            f
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn $remainder(x: $t, y: $t) -> $t {
            $inner(x, y).0
        }
    };
}
#[cfg(target_arch = "aarch64")]
wrap!(
    f64, u64, 52, 2047, mul64, div64, sub64, add64, gt64, eq64, remquo, remainder, do64
);
#[cfg(target_arch = "aarch64")]
wrap!(
    f32, u32, 23, 255, mul32, div32, sub32, add32, gt32, eq32, remquof, remainderf, do32
);
global_asm!(
    ".weak drem",
    ".set drem, remainder",
    ".weak dremf",
    ".set dremf, remainderf"
);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
