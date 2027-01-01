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

#[inline(always)]
fn word_right(p:*const i32,q:*const i32,pos:usize,n:usize,m:usize,k:usize,memo:usize,pivot_word:i32,split_known:bool,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Counted<usize>)
    requires ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),k<m<=b.len(),memo<=m,pivot_word==b[k as int],
        split_known ==> a[pos+k]==pivot_word,
        section(words(a,n as int),words(b,m as int),pos as int,0,memo as int)
    ensures k<=r.value<=m,section(words(a,n as int),words(b,m as int),pos as int,k as int,r.value as int),
        r.value<m ==> words(a,n as int)[pos+r.value]!=words(b,m as int)[r.value as int],
        0<=r.pairs@,r.pairs@==r.value-(if memo>k {memo as int}else{k as int})+(if r.value<m {1int}else{0int})
{
    let ghost h=words(a,n as int);
    let ghost v=words(b,m as int);
    let _=n;
    let mut j=if memo>k {memo}else{k};
    let ghost start=j as int;
    // The split word is constant across starts; charge its check once.
    if j==k {
        if !split_known {
            let x=load(p,pos+k,Tracked(ma),Ghost(a));
            if x!=pivot_word {
                proof{assert(h[pos+k]==x as int);assert(v[k as int]==pivot_word as int);}
                return Counted{value:k,pairs:Ghost(1int)};
            }
        }
        proof{assert(section(h,v,pos as int,k as int,k+1));}
        j+=1;
    }
    while j<m
        invariant ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),m<=b.len(),
            h==words(a,n as int),v==words(b,m as int),k<=start<=j<=m,
            start==(if memo>k {memo as int}else{k as int}),section(h,v,pos as int,k as int,j as int)
        decreases m-j
    {
        let x=load(p,pos+j,Tracked(ma),Ghost(a));
        let y=load(q,j,Tracked(mb),Ghost(b));
        if x!=y {
            proof{assert(h[pos+j]==x as int);assert(v[j as int]==y as int);}
            return Counted{value:j,pairs:Ghost(j-start+1)};
        }
        proof{assert(section(h,v,pos as int,k as int,j+1));}
        j+=1;
    }
    Counted{value:j,pairs:Ghost(j-start)}
}

#[inline(always)]
fn word_left(p:*const i32,q:*const i32,pos:usize,n:usize,m:usize,k:usize,memo:usize,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>,Tracked(mb):Tracked<&Extent<i32>>,Ghost(b):Ghost<Seq<i32>>)->(r:Counted<bool>)
    requires ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),k<m<=b.len(),memo<=m,
        section(words(a,n as int),words(b,m as int),pos as int,0,memo as int),
        section(words(a,n as int),words(b,m as int),pos as int,k as int,m as int)
    ensures r.value==occurs(words(a,n as int),words(b,m as int),pos as int),
        0<=r.pairs@<=(if k>memo {k as int-memo}else{0int})
{
    let ghost h=words(a,n as int);
    let ghost v=words(b,m as int);
    let _=(n,m);
    let mut j=k;
    while j>memo
        invariant ma.shows(p,a),mb.shows(q,b),pos+m<=n<=a.len(),m<=b.len(),
            h==words(a,n as int),v==words(b,m as int),j<=k<m,j>=memo||j==k,
            section(h,v,pos as int,j as int,m as int),section(h,v,pos as int,0,memo as int)
        decreases j
    {
        j-=1;
        let x=load(p,pos+j,Tracked(ma),Ghost(a));
        let y=load(q,j,Tracked(mb),Ghost(b));
        if x!=y {
            proof{if occurs(h,v,pos as int) {assert(h[pos+j]==v[j as int]);}}
            return Counted{value:false,pairs:Ghost(k as int-j)};
        }
        proof{assert(section(h,v,pos as int,j as int,m as int));}
    }
    proof{assert(section(h,v,pos as int,0,m as int));}
    Counted{value:true,pairs:Ghost(k as int-j)}
}

#[inline(always)]
fn seek_split(p:*const i32,from:usize,top:usize,k:usize,key:i32,
    Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:usize)
    requires ma.shows(p,a),from<=top,top+k<a.len(),top+k<=usize::MAX,top<usize::MAX
    ensures from<=r<=top+1,r<=top ==> a[r+k]==key,
        forall|i:int|from<=i<r ==> #[trigger] a[i+k]!=key
{
    let mut j=from;
    while j<=top
        invariant ma.shows(p,a),from<=j<=top+1,top+k<a.len(),top+k<=usize::MAX,top<usize::MAX,
            forall|i:int|from<=i<j ==> #[trigger] a[i+k]!=key
        decreases top+1-j
    {
        let word=load(p,j+k,Tracked(ma),Ghost(a));
        if word==key {return j;}
        j+=1;
    }
    j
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
    let pivot_word=load(q,w.k,Tracked(mb),Ghost(b));
    let ghost setup=w.pairs@+plan.pairs@;
    let ghost mut work=0int;
    let mut pos=from;
    let mut memo=0usize;
    while pos<=n-m
        invariant ma.shows(p,a),mb.shows(q,b),n<=a.len(),m<=b.len(),0<m<=n,
            h==words(a,n as int),v==words(b,m as int),pos<=n,
            chosen(v,w),step_ok(v,w,step as int),periodic==full(v,w),pivot_word as int==v[w.k as int],
            memo<=m,pos+memo<=n,excluded(h,v,pos as int),
            section(h,v,pos as int,0,memo as int),!periodic ==> memo==0,
            0<=setup<=5*m,0<=work<=3*pos+memo_credit(w.k as int,memo as int)
        decreases n-pos
    {
        let split_known=memo==0;
        if split_known {
            let next=seek_split(p,pos,n-m,w.k,pivot_word,Tracked(ma),Ghost(a));
            proof{
                assert forall|j:int|0<=j<next implies !#[trigger] occurs(h,v,j) by {
                    if j>=pos && occurs(h,v,j) {assert(h[j+w.k]==v[w.k as int]);}
                }
                work=work+next-pos;
            }
            pos=next;
            if pos>n-m {
                proof{exhausted(h,v,pos as int);}
                return (None,Ghost(setup+work));
            }
        }
        let ghost acc=work;
        let ghost saved=memo as int;
        let scan=word_right(p,q,pos,n,m,w.k,memo,pivot_word,split_known,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b));
        let j=scan.value;
        proof{work=work+scan.pairs@;}
        if j<m {
            proof{
                right_skip(h,v,pos as int,w,j as int);
                assert(scan.pairs@==j+1-w.k-memo_credit(w.k as int,saved));
            }
            pos+=j+1-w.k;
            memo=0;
        } else {
            let trial=word_left(p,q,pos,n,m,w.k,memo,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b));
            proof{work=work+trial.pairs@;assert(scan.pairs@+trial.pairs@<=m-saved);}
            if trial.value {
                proof{assert(memo_credit(w.k as int,saved)<=saved);}
                return (Some(pos),Ghost(setup+work));
            }
            proof{left_skip(h,v,pos as int,w,step as int);}
            if periodic {
                proof{
                    remember(h,v,pos as int,w);
                    match_charge(m as int,w.k as int,saved,step as int,true);
                }
                memo=m-step;
            } else {
                proof{match_charge(m as int,w.k as int,saved,step as int,false);}
                memo=0;
            }
            proof{
                assert(work<=acc+3*(step as int)+memo_credit(w.k as int,memo as int)-memo_credit(w.k as int,saved));
            }
            pos+=step;
        }
    }
    proof{exhausted(h,v,pos as int);}
    (None,Ghost(setup+work))
}
}
