//! Word observations for the shared Two-Way factorization and skip proofs.
#![allow(clippy::too_many_arguments)]
use super::*;
use crate::extent::load;

verus! {
pub(in super::super) open spec fn words(raw:Seq<i32>,n:int)->Seq<int> {
    Seq::new(n as nat, |i:int| raw[i] as int)
}

#[inline(never)]
fn critical_words(s:*const i32,m:usize,rev:bool,Tracked(mem):Tracked<&Extent<i32>>,Ghost(raw):Ghost<Seq<i32>>)->(r:Counted<(usize,usize)>)
    requires mem.shows(s,raw),0<m<=raw.len()
    ensures factor(orient(words(raw,m as int),rev),r.value.0 as int,r.value.1 as int),0<=r.pairs@<=2*m
{
    let ghost v=orient(words(raw,m as int),rev);
    let (mut k,mut j,mut r,mut p)=(0usize,1usize,0usize,1usize);
    let ghost mut pairs=0int;
    proof {
        assert forall |i:int| #[trigger] interior(v,0,1,0,1,i) by {}
        assert forall |i:int| #[trigger] prior(v,0,i) by {}
        assert forall |i:int| #[trigger] block_win(v,0,1,i) by {}
        assert(same(v,0,0,1));
        assert(active(v,0,1,0,1));
    }
    while j+r<m
        invariant mem.shows(s,raw),0<m<=raw.len(),v==orient(words(raw,m as int),rev),
            active(v,k as int,j as int,r as int,p as int),0<=pairs<=k+j+r-1
        decreases m-k,m-(j+r)
    {
        let ghost prev=(k as int)+(j as int)+(r as int);
        let a=load(s,k+r,Tracked(mem),Ghost(raw));
        let b=load(s,j+r,Tracked(mem),Ghost(raw));
        proof {pairs=pairs+1;assert(v[k+r]==if rev {255-a as int}else{a as int});assert(v[j+r]==if rev {255-b as int}else{b as int});}
        if a==b {
            proof{repeat_or_extend(v,k as int,j as int,r as int,p as int);}
            if r+1==p {j+=p;r=0;} else {r+=1;}
        } else if (a>b)!=rev {
            proof{first_wins(v,k as int,j as int,r as int,p as int);}
            j+=r+1;
            p=j-k;
            r=0;
        } else {
            proof{second_wins(v,k as int,j as int,r as int,p as int);}
            k=j;
            j+=1;
            r=0;
            p=1;
        }
        proof{assert(prev+1<=k+j+r);}
    }
    proof{finish(v,k as int,j as int,r as int,p as int);}
    Counted{value:(k,p),pairs:Ghost(pairs)}
}

#[inline(always)]
fn word_pivot(s:*const i32,m:usize,Tracked(mem):Tracked<&Extent<i32>>,Ghost(raw):Ghost<Seq<i32>>)->(w:Pivot)
    requires mem.shows(s,raw),0<m<=raw.len()
    ensures chosen(words(raw,m as int),w),0<=w.pairs@<=4*m
{
    let a=critical_words(s,m,false,Tracked(mem),Ghost(raw));
    let b=critical_words(s,m,true,Tracked(mem),Ghost(raw));
    let (k,p)=a.value;
    let (l,q)=b.value;
    let forward=Ghost(k as int);
    let backward=Ghost(l as int);
    let ghost pairs=a.pairs@+b.pairs@;
    if k>=l {Pivot{k,p,forward,backward,pairs:Ghost(pairs)}}
    else {Pivot{k:l,p:q,forward,backward,pairs:Ghost(pairs)}}
}

#[inline(always)]
fn word_plan(s:*const i32,m:usize,w:&Pivot,Tracked(mem):Tracked<&Extent<i32>>,Ghost(raw):Ghost<Seq<i32>>)->(r:Counted<(usize,bool)>)
    requires mem.shows(s,raw),m<=raw.len(),chosen(words(raw,m as int),*w)
    ensures step_ok(words(raw,m as int),*w,r.value.0 as int),r.value.1==full(words(raw,m as int),*w),0<=r.pairs@<=w.k
{
    let ghost v=words(raw,m as int);
    let mut t=0usize;
    while t<w.k
        invariant mem.shows(s,raw),m<=raw.len(),v==words(raw,m as int),chosen(v,*w),t<=w.k,same(v,0,w.p as int,t as int)
        decreases w.k-t
    {
        let a=load(s,t,Tracked(mem),Ghost(raw));
        let b=load(s,w.p+t,Tracked(mem),Ghost(raw));
        if a!=b {
            proof{if full(v,*w) {assert(v[0+t]==v[w.p+t]);}}
            return Counted{value:(far_step(m,w.k,w.p),false),pairs:Ghost(t+1)};
        }
        proof{match_more(v,0,w.p as int,t as int);}
        t+=1;
    }
    Counted{value:(w.p,true),pairs:Ghost(t as int)}
}

/// The caller has already bounded both C strings and excluded earlier starts.
#[inline(never)]
pub(in super::super) fn find_words(p:*const i32,q:*const i32,n:usize,m:usize,from:usize,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)
    ->(r:(Option<usize>,Ghost<int>))
    requires ma.shows(p,a),mb.shows(q,b),from<=n<=a.len(),0<m<=b.len(),
        n<=isize::MAX as int/4,m<=isize::MAX as int/4,excluded(words(a,n as int),words(b,m as int),from as int)
    ensures answer(words(a,n as int),words(b,m as int),r.0),0<=r.1@<=3*n+5*m
{
    let ghost h=words(a,n as int);
    let ghost v=words(b,m as int);
    if m>n {proof{exhausted(h,v,from as int);}return (None,Ghost(0int));}
    let w=word_pivot(q,m,Tracked(mb),Ghost(b));
    let plan=word_plan(q,m,&w,Tracked(mb),Ghost(b));
    let (step,periodic)=plan.value;
    let ghost setup=w.pairs@+plan.pairs@;
    let ghost mut work=0int;
    let mut pos=from;
    let mut memo=0usize;
    while pos<=n-m
        invariant ma.shows(p,a),mb.shows(q,b),n<=a.len(),m<=b.len(),0<m<=n,
            h==words(a,n as int),v==words(b,m as int),pos<=n,
            chosen(v,w),step_ok(v,w,step as int),periodic==full(v,w),
            memo<=m,pos+memo<=n,excluded(h,v,pos as int),
            section(h,v,pos as int,0,memo as int),!periodic ==> memo==0,
            0<=setup<=5*m,0<=work<=3*pos+memo_credit(w.k as int,memo as int)
        decreases n-pos
    {
        let ghost acc=work;
        let start=if memo>w.k {memo}else{w.k};
        let mut j=start;
        while j<m
            invariant ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),m<=b.len(),
                h==words(a,n as int),v==words(b,m as int),w.k<=start<=j<=m,
                section(h,v,pos as int,w.k as int,j as int),work==acc+j-start
            decreases m-j
        {
            let x=load(p,pos+j,Tracked(ma),Ghost(a));
            let y=load(q,j,Tracked(mb),Ghost(b));
            if x!=y {proof{assert(h[pos+j]!=v[j as int]);}break;}
            proof{work=work+1;assert(section(h,v,pos as int,w.k as int,j+1));}
            j+=1;
        }
        if j<m {
            proof{work=work+1;right_skip(h,v,pos as int,w,j as int);}
            pos+=j+1-w.k;
            memo=0;
        } else {
            let mut k=w.k;
            let mut hit=true;
            while k>memo
                invariant ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),m<=b.len(),
                    h==words(a,n as int),v==words(b,m as int),k<=w.k<m,k>=memo||k==w.k,
                    section(h,v,pos as int,k as int,m as int),section(h,v,pos as int,0,memo as int),
                    work==acc+m-start+w.k-k,hit
                decreases k
            {
                k-=1;
                let x=load(p,pos+k,Tracked(ma),Ghost(a));
                let y=load(q,k,Tracked(mb),Ghost(b));
                proof{work=work+1;}
                if x!=y {proof{assert(!occurs(h,v,pos as int));}hit=false;break;}
                proof{assert(section(h,v,pos as int,k as int,m as int));}
            }
            if hit {
                proof{assert(section(h,v,pos as int,0,m as int));assert(occurs(h,v,pos as int));}
                return (Some(pos),Ghost(setup+work));
            }
            proof{
                left_skip(h,v,pos as int,w,step as int);
                match_charge(m as int,w.k as int,memo as int,step as int,periodic);
            }
            if periodic {
                proof{remember(h,v,pos as int,w);}
                memo=m-step;
            } else {memo=0;}
            pos+=step;
        }
    }
    proof{exhausted(h,v,pos as int);}
    (None,Ghost(setup+work))
}
}
