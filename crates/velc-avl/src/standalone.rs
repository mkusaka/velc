#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Native x86-64 musl-compatible tsearch family; see LICENSE-MIT and README.
use core::{ffi::c_void, ptr::null_mut};
use velc_base::{caller, heap};
use vstd::prelude::*;
mod order;
mod tree;
use order::{Calls, Cmp, Heir, Key, Order, Reclaim, Visit};
use tree::{Cell, N, Slot, Tree};
#[cfg(verus_keep_ghost)]
use tree::{higher, near};
use vstd::raw_ptr::{PointsTo, ptr_mut_write, ptr_ref};
const _: () = {
    assert!(size_of::<Order>() == size_of::<Cmp>());
    assert!(align_of::<Order>() == align_of::<Cmp>());
};
verus! {
#[inline(always)]
fn side(c:i32)->(r:usize) ensures r==if c>0{1int}else{0int}
{if c>0{1}else{0}}
fn depth(d:usize)->(r:Option<usize>)
    ensures r.is_some()==(d<96),r.is_some() ==> r.unwrap() as int==d+1 && r.unwrap()<=96
{if d<96{Some(d+1)}else{None}}
fn balanced(l:i32,r:i32)->(p:bool)
    ensures p==(l as int<=r as int+1 && r as int<=l as int+1)
{(l as i64)-(r as i64)>=-1 && (l as i64)-(r as i64)<=1}
fn node_height(l:i32,r:i32)->(v:i32)
    requires 0<=l<96, 0<=r<96
    ensures v as int==1+if l>=r{l as int}else{r as int}
{if l>=r{l+1}else{r+1}}
spec fn hh(a:int,b:int)->int { 1+if a>=b{a}else{b} }
spec fn valid_children(m:int,o:int,short:int,a:int,b:int)->bool {
    &&& 0<=m && 0<=o && 0<=short && near(m,o)
    &&& hh(m,o)==short+2
    &&& m>o ==> (0<=a && 0<=b && near(a,b) && hh(a,b)==m)
}
spec fn repaired(twice:bool,x:int,y:int,root:int,m:int,o:int,short:int,a:int,b:int)->bool {
    if twice {
        &&& near(short,a) && x==hh(short,a)
        &&& near(b,o) && y==hh(b,o)
        &&& near(x,y) && root==hh(x,y)
    } else {
        &&& near(short,m) && x==hh(short,m)
        &&& near(x,o) && y==hh(x,o)
        &&& root==y
    }
}
proof fn local_rotation(m:int,o:int,short:int,a:int,b:int)
    requires valid_children(m,o,short,a,b)
    ensures repaired(m>o,if m>o{m}else{m+1},if m>o{m}else{m+2},
                     if m>o{m+1}else{m+2},m,o,short,a,b)
{
   if m>o {
      assert(m==o+1 && short==o);
      if a>=b {assert(a==m-1 && m-2<=b<=m-1);}
      else {assert(b==m-1 && m-2<=a<=m-1);}
   } else {
      assert(o==m || o==m+1);
      assert(short==o-1);
   }
}
// The same decision feeds the executable pointer rewrite below. The resulting
// tuple gives X, Y and replacement-root heights in the reference rotation.
#[allow(clippy::manual_range_contains)]
fn rotate_plan(m:i32,o:i32)->(p:Option<(bool,i32,i32,i32)>)
    ensures p.is_some()==(0<=m<=94 && 0<=o<=94),
        p.is_some() ==> {
            let (double,x,y,root)=p.unwrap();
            &&& double==(m>o)
            &&& forall|short:int,a:int,b:int| #[trigger] valid_children(m as int,o as int,short,a,b)
                   ==> repaired(double,x as int,y as int,root as int,m as int,o as int,short,a,b)
            &&& x as int==if double{m as int}else{m as int+1}
            &&& y as int==if double{m as int}else{m as int+2}
            &&& root as int==if double{m as int+1}else{m as int+2}
        }
{
 proof {
    assert forall|short:int,a:int,b:int| #[trigger] valid_children(m as int,o as int,short,a,b)
        implies repaired(m>o,if m>o{m as int}else{m as int+1},if m>o{m as int}else{m as int+2},if m>o{m as int+1}else{m as int+2},
                      m as int,o as int,short,a,b) by {local_rotation(m as int,o as int,short,a,b);}
 }
 if m<0||m>94||o<0||o>94{None}else if m>o{Some((true,m,m,m+1))}else{Some((false,m+1,m+2,m+2))}}

#[cfg(verus_keep_ghost)]
type Pairs = Seq<(N, Key)>;

spec fn keys(s: Pairs) -> Seq<Key> {
    Seq::new(s.len(), |i: int| s[i].1)
}

/// The keys go up from the left to the right, and none is there twice.
spec fn sorted(by: Order, s: Seq<Key>) -> bool {
    forall|i: int, j: int| 0 <= i < j < s.len() ==> by.rank(#[trigger] s[i]) < by.rank(#[trigger] s[j])
}

/// The first `i` keys come before this one, and the others after it.
spec fn parts(by: Order, s: Seq<Key>, i: int, key: Key) -> bool {
    &&& 0 <= i <= s.len()
    &&& forall|j: int| 0 <= j < i ==> by.rank(#[trigger] s[j]) < by.rank(key)
    &&& forall|j: int| i <= j < s.len() ==> by.rank(#[trigger] s[j]) > by.rank(key)
}

/// The slot names the root of the tree.
spec fn placed(cell: PointsTo<N>, slot: Slot, tree: Tree) -> bool {
    cell.ptr() == slot && cell.is_init() && tree.wf(cell.value())
}

/// The heights of the two trees below the root.
spec fn raw(t: Tree) -> int {
    1 + higher(t.below(0).height(), t.below(1).height())
}

/// The nodes of a tree, where `far` is the tree on side `d`.
spec fn line(d: int, near: Pairs, m: (N, Key), far: Pairs) -> Pairs {
    if d == 1 { near + seq![m] + far } else { far + seq![m] + near }
}

/// This is the height over two trees that are in balance.
spec fn over(h: i32, a: int, b: int) -> bool {
    near(a, b) && h == 1 + higher(a, b)
}

/// The single rotation: `y`, which is on side `d` of `x`, comes above it, and `mid`, which
/// was between them, below `x`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn turn(x: N, y: N, z: N, d: usize, nx: i32, ny: i32, Tracked(xc): Tracked<Cell>, Tracked(xb): Tracked<Map<int, Tree>>,
    Tracked(yc): Tracked<Cell>, Tracked(yb): Tracked<Map<int, Tree>>, Tracked(mid): Tracked<Tree>) -> (r: Tracked<Tree>)
    requires
        d <= 1, xc.valid(x), yc.valid(y), mid.wf(z), xb.dom().contains(1 - d), yb.dom().contains(d as int),
        xb[1 - d].wf(xc.link(1 - d)), yb[d as int].wf(yc.link(d as int)),
        over(nx, xb[1 - d].height(), mid.height()), over(ny, nx as int, yb[d as int].height()),
    ensures
        r@.wf(y), r@.height() == ny,
        r@.items() == line(d as int, line(d as int, xb[1 - d].items(), (x, xc.key.value()), mid.items()), (y, yc.key.value()),
            yb[d as int].items()),
{
    let o = 1 - d;
    let ghost (dd, oo) = (d as int, 1 - d as int);
    let ghost inner = line(dd, xb[oo].items(), (x, xc.key.value()), mid.items());
    let ghost f = yb[dd];
    let tracked (mut xc, mut yc, mut xb, mut yb) = (xc, yc, xb, yb);
    tree::set_child(x, d, z, Tracked(&mut xc));
    tree::set_child(y, o, x, Tracked(&mut yc));
    tree::set_height(x, nx, Tracked(&mut xc));
    tree::set_height(y, ny, Tracked(&mut yc));
    let tracked t;
    proof {
        xb.tracked_insert(dd, mid);
        let tracked xt = Tree::Fork { cell: xc, below: xb };
        assert(xt.wf(x));
        assert(xt.items() == inner) by { xt.listed(); }
        yb.tracked_insert(oo, xt);
        t = Tree::Fork { cell: yc, below: yb };
        assert(t.wf(y));
        assert(t.below(dd) == f);
        t.listed();
    }
    Tracked(t)
}

/// The double rotation: `z`, which was between `x` and `y`, comes above both.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn twist(x: N, y: N, z: N, d: usize, nx: i32, ny: i32, nz: i32, Tracked(xc): Tracked<Cell>,
    Tracked(xb): Tracked<Map<int, Tree>>, Tracked(yc): Tracked<Cell>, Tracked(yb): Tracked<Map<int, Tree>>,
    Tracked(mid): Tracked<Tree>) -> (r: Tracked<Tree>)
    requires
        d <= 1, xc.valid(x), yc.valid(y), mid is Fork, mid.wf(z), xb.dom().contains(1 - d), yb.dom().contains(d as int),
        xb[1 - d].wf(xc.link(1 - d)), yb[d as int].wf(yc.link(d as int)),
        over(nx, xb[1 - d].height(), mid.below(1 - d).height()), over(ny, mid.below(d as int).height(), yb[d as int].height()),
        over(nz, nx as int, ny as int),
    ensures
        r@.wf(z), r@.height() == nz,
        r@.items() == line(d as int, line(d as int, xb[1 - d].items(), (x, xc.key.value()), mid.below(1 - d).items()),
            (z, mid.cell().key.value()),
            line(d as int, mid.below(d as int).items(), (y, yc.key.value()), yb[d as int].items())),
{
    let o = 1 - d;
    let ghost (dd, oo) = (d as int, 1 - d as int);
    let ghost left = line(dd, xb[oo].items(), (x, xc.key.value()), mid.below(oo).items());
    let ghost right = line(dd, mid.below(dd).items(), (y, yc.key.value()), yb[dd].items());
    proof { mid.parted(z); }
    let tracked (mut xc, mut yc, mut xb, mut yb) = (xc, yc, xb, yb);
    let tracked (mut zc, mut zb) = mid.open();
    let tracked inner = zb.tracked_remove(oo);
    let tracked outer = zb.tracked_remove(dd);
    tree::set_child(x, d, tree::child(z, o, Tracked(&zc)), Tracked(&mut xc));
    tree::set_child(y, o, tree::child(z, d, Tracked(&zc)), Tracked(&mut yc));
    tree::set_child(z, o, x, Tracked(&mut zc));
    tree::set_child(z, d, y, Tracked(&mut zc));
    tree::set_height(z, nz, Tracked(&mut zc));
    tree::set_height(x, nx, Tracked(&mut xc));
    tree::set_height(y, ny, Tracked(&mut yc));
    let tracked t;
    proof {
        xb.tracked_insert(dd, inner);
        yb.tracked_insert(oo, outer);
        let tracked xt = Tree::Fork { cell: xc, below: xb };
        let tracked yt = Tree::Fork { cell: yc, below: yb };
        assert(xt.wf(x));
        assert(yt.wf(y));
        assert(xt.items() == left) by { xt.listed(); }
        assert(yt.items() == right) by { yt.listed(); }
        zb.tracked_insert(oo, xt);
        zb.tracked_insert(dd, yt);
        t = Tree::Fork { cell: zc, below: zb };
        assert(t.wf(z));
        t.listed();
    }
    Tracked(t)
}

/// The two ways to put a rotation back in one line.
proof fn regrouped(d: int, low: Pairs, x: (N, Key), a: Pairs, z: (N, Key), b: Pairs, y: (N, Key), f: Pairs)
    ensures
        line(d, line(d, low, x, a), y, f) == line(d, low, x, line(d, a, y, f)),
        line(d, line(d, low, x, a), z, line(d, b, y, f)) == line(d, low, x, line(d, line(d, a, z, b), y, f)),
{
    assert(line(d, line(d, low, x, a), y, f) =~= line(d, low, x, line(d, a, y, f)));
    assert(line(d, line(d, low, x, a), z, line(d, b, y, f)) =~= line(d, low, x, line(d, line(d, a, z, b), y, f)));
}

/// What `rotate_plan` needs to know of the higher tree.
proof fn measured(high: Tree, y: N, d: int, short: int)
    requires high.wf(y), high is Fork, d == 0 || d == 1, high.height() == short + 2, 0 <= short,
    ensures
        high.below(1 - d).wf(high.cell().link(1 - d)), high.below(d).wf(high.cell().link(d)),
        high.below(1 - d).height() >= 0, high.below(d).height() >= 0,
        high.below(1 - d) is Leaf ==> high.below(1 - d).height() == 0,
        ({
            let mid = high.below(1 - d);
            let (a, b) = if mid is Fork { (mid.below(1 - d).height(), mid.below(d).height()) } else { (0, 0) };
            valid_children(mid.height(), high.below(d).height(), short, a, b)
        }),
{
    high.parted(y);
    let mid = high.below(1 - d);
    mid.natural();
    high.below(d).natural();
    if mid is Fork {
        mid.parted(high.cell().link(1 - d));
        mid.below(0).natural();
        mid.below(1).natural();
        assert(near(mid.below(0).height(), mid.below(1).height()));
        assert(mid.height() == 1 + higher(mid.below(0).height(), mid.below(1).height()));
    }
}

/// Rotates a node whose tree on side `d` is higher by two than the other.
#[inline(always)]
fn rotate(slot: Slot, x: N, d: usize, prior: i32, Tracked(cell): Tracked<&mut PointsTo<N>>, Tracked(tree): Tracked<&mut Tree>)
    -> (r: bool)
    requires
        old(cell).ptr() == slot, old(cell).is_init(), old(tree).loose(x), d <= 1,
        old(tree).below(d as int).height() == old(tree).below(1 - d).height() + 2, old(tree).below(d as int).height() <= 93,
    ensures
        placed(*final(cell), slot, *final(tree)), final(tree).items() == old(tree).items(),
        r == (final(tree).height() != prior), raw(*old(tree)) - 1 <= final(tree).height() <= raw(*old(tree)),
{
    let ghost before = *tree;
    let o = 1 - d;
    let ghost (dd, oo) = (d as int, 1 - d as int);
    let tracked (mut xc, mut xb) = Tree::take(tree).open();
    let y = tree::child(x, d, Tracked(&xc));
    let ghost low = xb[oo];
    let tracked high = xb.tracked_remove(dd);
    let ghost was_high = high;
    proof {
        low.natural();
        before.below(dd).natural();
        assert(high.wf(y));
        measured(high, y, dd, low.height());
    }
    let tracked (mut yc, mut yb) = high.open();
    let z = tree::child(y, o, Tracked(&yc));
    let hf = tree::ht(tree::child(y, d, Tracked(&yc)), Tracked(yb.tracked_borrow(dd)));
    let tracked mid = yb.tracked_remove(oo);
    let hz = tree::ht(z, Tracked(&mid));
    let Some((twice, nx, ny, nr)) = rotate_plan(hz, hf) else {
        assert(false);
        return false;
    };
    let ghost f = yb[dd];
    let ghost (a, b) = (mid.below(oo).items(), mid.below(dd).items());
    let ghost (mx, my, mz) = ((x, xc.key.value()), (y, yc.key.value()), (z, mid.cell().key.value()));
    proof {
        before.listed();
        was_high.listed();
        regrouped(dd, low.items(), mx, mid.items(), mz, b, my, f.items());
        regrouped(dd, low.items(), mx, a, mz, b, my, f.items());
    }
    assert(before.items() == line(dd, low.items(), mx, line(dd, mid.items(), my, f.items())));
    if twice {
        proof { mid.listed(); }
        let Tracked(done) = twist(x, y, z, d, nx, ny, nr, Tracked(xc), Tracked(xb), Tracked(yc), Tracked(yb), Tracked(mid));
        ptr_mut_write(slot, Tracked(&mut *cell), z);
        proof { *tree = done; }
    } else {
        let Tracked(done) = turn(x, y, z, d, nx, ny, Tracked(xc), Tracked(xb), Tracked(yc), Tracked(yb), Tracked(mid));
        ptr_mut_write(slot, Tracked(&mut *cell), y);
        proof { *tree = done; }
    }
    nr != prior
}

/// Balances a node after a tree below it got higher or lower by one, and sets its height.
/// Returns whether that differs from the old one. The nodes and their order stay.
#[inline(never)]
fn repair(slot: Slot, Tracked(cell): Tracked<&mut PointsTo<N>>, Tracked(tree): Tracked<&mut Tree>) -> (r: bool)
    requires
        old(cell).ptr() == slot, old(cell).is_init(), old(tree).loose(old(cell).value()),
        old(tree).below(0).height() <= 93, old(tree).below(1).height() <= 93,
    ensures
        placed(*final(cell), slot, *final(tree)), final(tree).items() == old(tree).items(),
        r == (final(tree).height() != old(tree).cell().height.value()),
        raw(*old(tree)) - 1 <= final(tree).height() <= raw(*old(tree)),
        near(old(tree).below(0).height(), old(tree).below(1).height()) ==> final(tree).height() == raw(*old(tree)),
{
    let ghost before = *tree;
    let x = *ptr_ref(slot, Tracked(&*cell));
    let tracked (mut xc, mut xb) = Tree::take(tree).open();
    let l = tree::ht(tree::child(x, 0, Tracked(&xc)), Tracked(xb.tracked_borrow(0)));
    let r = tree::ht(tree::child(x, 1, Tracked(&xc)), Tracked(xb.tracked_borrow(1)));
    let prior = tree::stored(x, Tracked(&xc));
    proof {
        before.below(0).natural();
        before.below(1).natural();
        assert(before.below(0).wf(before.cell().link(0)) && before.below(1).wf(before.cell().link(1)));
    }
    if balanced(l, r) {
        let h = node_height(l, r);
        tree::set_height(x, h, Tracked(&mut xc));
        proof { *tree = Tree::Fork { cell: xc, below: xb }; }
        return h != prior;
    }
    let d = if r > l { 1usize } else { 0usize };
    proof { *tree = Tree::Fork { cell: xc, below: xb }; }
    rotate(slot, x, d, prior, Tracked(cell), Tracked(tree))
}

// The bound comes from tree::shallow, not from the comparator or the insertion order.
const ROUTE: usize = 91;

spec fn step(by: Order, key: Key, t: Tree, k: int, next: Tree) -> bool {
    &&& t is Fork && 0 <= k <= 1
    &&& t->Fork_below.dom().contains(k) && next == t.below(k)
    &&& by.total() ==> {
        let rank = by.rank(t.cell().key.value());
        by.rank(key) != rank && (k == 1 <==> by.rank(key) > rank)
    }
}

spec fn traced(by: Order, key: Key, path: Seq<u8>, trail: Seq<Tree>, n: int) -> bool {
    &&& 0 <= n <= path.len() && trail.len() == n + 1
    &&& forall|i: int| 0 <= i < n ==> step(by, key, #[trigger] trail[i], path[i] as int, trail[i + 1])
}

/// Follow the comparator once. A miss records the choices for insertion without calling it again.
#[inline(always)]
fn trace(key: Key, root: N, by: Order, path: &mut [u8], Tracked(tree): Tracked<&Tree>)
    -> (r: (N, usize, Ghost<Seq<Tree>>))
    requires tree.wf(root), 0 <= tree.height() <= ROUTE, old(path).len() == ROUTE,
        by.takes(key), by.takes_all(tree.items()),
    ensures
        r.0@.addr != 0 ==> exists|i: int| inserted(by, key, tree.items(), tree.items(), r.0, i),
        r.0@.addr == 0 ==> {
            let (n, trail) = (r.1 as int, r.2@);
            traced(by, key, final(path)@, trail, n) && trail[0] == *tree && trail[n] is Leaf
        },
{
    let mut x = root;
    let mut depth = 0;
    let ghost mut trail = seq![*tree];
    let ghost mut lo = 0int;
    let tracked mut here = tree;
    while x.addr() != 0
        invariant
            here.wf(x), 0 <= here.height(), depth + here.height() <= ROUTE, path.len() == ROUTE,
            traced(by, key, path@, trail, depth as int), trail[0] == *tree, trail[depth as int] == *here,
            0 <= lo && lo + here.items().len() <= tree.items().len(),
            here.items() == tree.items().subrange(lo, lo + here.items().len()),
            by.takes(key), by.takes_all(tree.items()),
        decreases here.height(),
    {
        let tracked cell = here.cell_ref();
        let ghost l = here.below(0).items().len();
        let ghost m = lo + l;
        proof { here.spread(); }
        assert(tree.items()[m] == (x, cell.key.value()));
        let c = by.compare(key, tree::key(x, Tracked(cell)), Ghost(x), Tracked(cell));
        if c == 0 {
            assert(inserted(by, key, tree.items(), tree.items(), x, m));
            return (x, depth, Ghost(trail));
        }
        let k = side(c);
        let ghost prior = *here;
        let ghost before = path@;
        let ghost seen = trail;
        proof {
            here.below(0).natural();
            here.below(1).natural();
        }
        x = tree::child(x, k, Tracked(cell));
        *caller::at_mut(path, depth) = k as u8;
        proof {
            here = here.below_ref(k as int);
            if k == 1 { lo = m + 1; }
            assert(here.items() =~= tree.items().subrange(lo, lo + here.items().len())) by {
                let from = if k == 1 { l + 1 } else { 0 };
                assert forall|j: int| 0 <= j < here.items().len() implies
                    here.items()[j] == prior.items()[from + j] by {}
            }
            assert(step(by, key, prior, k as int, *here));
            trail = trail.push(*here);
            assert forall|j: int| 0 <= j <= depth implies
                step(by, key, #[trigger] trail[j], path@[j] as int, trail[j + 1]) by {
                if j < depth {
                    assert(path@[j] == before[j] && trail[j] == seen[j] && trail[j + 1] == seen[j + 1]);
                    assert(step(by, key, seen[j], before[j] as int, seen[j + 1]));
                }
            }
        }
        depth += 1;
    }
    (x, depth, Ghost(trail))
}

/// Replay a miss and repair the same ancestors as recursive comparator-driven insertion.
#[cold]
fn insert(key: Key, slot: Slot, path: &[u8], at: usize, end: usize,
    Ghost(route): Ghost<(Order, int, Seq<Tree>)>,
    Tracked(cell): Tracked<&mut PointsTo<N>>, Tracked(tree): Tracked<&mut Tree>)
    -> (r: (N, bool, Ghost<int>))
    requires placed(*old(cell), slot, *old(tree)),
        traced(route.0, key, path@, route.2, route.1), at <= end == route.1,
        route.2[at as int] == *old(tree), route.2[route.1] is Leaf,
    ensures
        placed(*final(cell), slot, *final(tree)),
        r.1 == (final(tree).height() != old(tree).height()),
        old(tree).height() <= final(tree).height() <= old(tree).height() + 1,
        inserted(route.0, key, old(tree).items(), final(tree).items(), r.0, r.2@),
    decreases old(tree).height(),
{
    let ghost (by, n, trail) = route;
    let ghost before = *tree;
    let x = *ptr_ref(slot, Tracked(&*cell));
    // Arm can test the trace depth without waiting for a child-pointer load.
    let leaf = if cfg!(target_arch = "aarch64") { at == end } else { x.addr() == 0 };
    if leaf {
        let (p, Tracked(one)) = tree::new(key);
        if p.addr() != 0 {
            ptr_mut_write(slot, Tracked(&mut *cell), p);
            proof {
                let tracked mut below = Map::tracked_empty();
                below.tracked_insert(0, Tree::Leaf);
                below.tracked_insert(1, Tree::Leaf);
                *tree = Tree::Fork { cell: one.tracked_unwrap(), below };
                let (l, r) = (tree.below(0), tree.below(1));
                assert(l is Leaf && r is Leaf && l.height() == 0 && r.height() == 0);
                assert(l.wf(tree.cell().link(0)) && r.wf(tree.cell().link(1)));
                assert(tree.wf(p));
                assert(tree.items() =~= before.items().insert(0, (p, key)));
            }
        }
        return (p, p.addr() != 0, Ghost(0));
    }
    assert(at < n);
    assert(step(by, key, trail[at as int], path@[at as int] as int, trail[at + 1]));
    proof { tree::shallow(tree, x); }
    let tracked (mut xc, mut xb) = Tree::take(tree).open();
    proof { before.spread(); }
    let ghost here = before.below(0).items().len() as int;
    let k = *caller::at(path, at) as usize;
    assert(step(by, key, trail[at as int], k as int, trail[at + 1]));
    let ghost kk = k as int;
    let tracked mut under = xb.tracked_remove(kk);
    let tracked mut link = xc.links.tracked_remove(kk);
    proof {
        before.below(0).natural();
        before.below(1).natural();
    }
    let (p, changed, Ghost(i)) = insert(key, tree::link(x, k), path, at + 1, end, Ghost(route),
        Tracked(&mut link), Tracked(&mut under));
    proof {
        xc.links.tracked_insert(kk, link);
        xb.tracked_insert(kk, under);
        *tree = Tree::Fork { cell: xc, below: xb };
        joined(by, key, before, *tree, p, k == 1, i);
    }
    let changed = changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree));
    (p, changed, Ghost(if k == 1 { here + 1 + i } else { i }))
}

/// What `insert` did: a node `p` with an equal key was at `i`, or a new one is there now.
spec fn inserted(by: Order, key: Key, a: Pairs, b: Pairs, p: N, i: int) -> bool {
    if p@.addr == 0 {
        b == a
    } else if b.len() == a.len() {
        b == a && 0 <= i < a.len() && a[i].0 == p && (by.total() ==> by.rank(a[i].1) == by.rank(key))
    } else {
        &&& 0 <= i <= a.len() && b == a.insert(i, (p, key))
        &&& by.total() && sorted(by, keys(a)) ==> parts(by, keys(a), i, key) && sorted(by, keys(b))
    }
}

/// From a tree below a node to the node.
proof fn joined(by: Order, key: Key, a: Tree, b: Tree, p: N, right: bool, i: int)
    requires
        a is Fork, b is Fork, a->Fork_below.dom().contains(0), a->Fork_below.dom().contains(1),
        b->Fork_below.dom().contains(0), b->Fork_below.dom().contains(1),
        b.cell().at == a.cell().at, b.cell().key == a.cell().key,
        right ==> b.below(0) == a.below(0) && inserted(by, key, a.below(1).items(), b.below(1).items(), p, i),
        !right ==> b.below(1) == a.below(1) && inserted(by, key, a.below(0).items(), b.below(0).items(), p, i),
        by.total() ==> by.rank(key) != by.rank(a.cell().key.value())
            && (right <==> by.rank(key) > by.rank(a.cell().key.value())),
    ensures
        inserted(by, key, a.items(), b.items(), p, if right { a.below(0).items().len() + 1 + i } else { i }),
{
    let l = a.below(0).items();
    let m = (a.cell().at, a.cell().key.value());
    let r = a.below(1).items();
    let s = a.items();
    let at = if right { l.len() + 1 + i } else { i };
    assert(s == l + seq![m] + r);
    assert(keys(s) =~= keys(l) + seq![m.1] + keys(r));
    if p@.addr != 0 && b.items().len() != s.len() {
        assert(b.items() =~= s.insert(at, (p, key)));
        if by.total() && sorted(by, keys(s)) {
            assert(keys(s)[l.len() as int] == m.1);
            assert forall|x: int, y: int| 0 <= x < y < l.len() implies by.rank(#[trigger] keys(l)[x]) < by.rank(#[trigger] keys(l)[y]) by {
                assert(keys(s)[x] == keys(l)[x] && keys(s)[y] == keys(l)[y]);
            }
            assert forall|x: int, y: int| 0 <= x < y < r.len() implies by.rank(#[trigger] keys(r)[x]) < by.rank(#[trigger] keys(r)[y]) by {
                assert(keys(s)[l.len() + 1 + x] == keys(r)[x] && keys(s)[l.len() + 1 + y] == keys(r)[y]);
            }
            assert forall|j: int| 0 <= j < at implies by.rank(#[trigger] keys(s)[j]) < by.rank(key) by {
                if right {
                    if j > l.len() { assert(keys(s)[j] == keys(r)[j - l.len() - 1]); }
                } else { assert(keys(s)[j] == keys(l)[j]); }
            }
            assert forall|j: int| at <= j < s.len() implies by.rank(#[trigger] keys(s)[j]) > by.rank(key) by {
                if right { assert(keys(s)[j] == keys(r)[j - l.len() - 1]); }
                else if j < l.len() { assert(keys(s)[j] == keys(l)[j]); }
            }
            assert forall|x: int, y: int| 0 <= x < y < b.items().len() implies
                by.rank(#[trigger] keys(b.items())[x]) < by.rank(#[trigger] keys(b.items())[y]) by {
                let old = |n: int| if n < at { n } else { n - 1 };
                if x != at { assert(keys(b.items())[x] == keys(s)[old(x)]); }
                if y != at { assert(keys(b.items())[y] == keys(s)[old(y)]); }
            }
        }
    } else if p@.addr != 0 {
        assert(s[at].0 == p);
        assert(b.items() =~= s);
    }
}

/// The node with this key, or null.
fn find(key: Key, root: N, by: Order, Tracked(tree): Tracked<&Tree>) -> (r: (N, Ghost<int>))
    requires tree.wf(root), by.takes(key), by.takes_all(tree.items()),
    ensures
        r.0@.addr != 0 ==> 0 <= r.1@ < tree.items().len() && tree.items()[r.1@].0 == r.0
            && (by.total() ==> by.rank(tree.items()[r.1@].1) == by.rank(key)),
        r.0@.addr == 0 && by.total() && sorted(by, keys(tree.items())) ==> parts(by, keys(tree.items()), r.1@, key),
{
    let mut x = root;
    let tracked mut here = tree;
    let ghost mut lo = 0int;
    let ghost all = tree.items();
    proof { tree.natural(); }
    while x.addr() != 0
        invariant
            here.wf(x), here.height() >= 0, 0 <= lo, lo + here.items().len() <= all.len(), all == tree.items(),
            here.items() == all.subrange(lo, lo + here.items().len()), by.takes(key), by.takes_all(all),
            by.total() && sorted(by, keys(all)) ==> {
                &&& forall|j: int| 0 <= j < lo ==> by.rank(#[trigger] keys(all)[j]) < by.rank(key)
                &&& forall|j: int| lo + here.items().len() <= j < all.len() ==> by.rank(#[trigger] keys(all)[j]) > by.rank(key)
            },
        decreases here.height(),
    {
        let tracked cell = here.cell_ref();
        let ghost l = here.below(0).items().len();
        let ghost m = lo + l;
        assert(all[m] == here.items()[l as int]);
        assert(all[m] == (x, cell.key.value()));
        let c = by.compare(key, tree::key(x, Tracked(cell)), Ghost(x), Tracked(cell));
        if c == 0 {
            return (x, Ghost(m));
        }
        let k = side(c);
        x = tree::child(x, k, Tracked(cell));
        proof {
            here.below(0).natural();
            here.below(1).natural();
            let whole = here.items();
            here = here.below_ref(k as int);
            assert(keys(all)[m] == all[m].1);
            if k == 1 { lo = m + 1; }
            assert(here.items() =~= all.subrange(lo, lo + here.items().len())) by {
                let from = if k == 1 { l + 1 } else { 0 };
                assert forall|j: int| 0 <= j < here.items().len() implies here.items()[j] == all[lo + j] by {
                    assert(here.items()[j] == whole[from + j]);
                }
            }
        }
    }
    (x, Ghost(lo))
}

/// Takes the last node out of the tree. Returns its key, and whether the tree got lower.
fn detach_max(slot: Slot, Tracked(cell): Tracked<&mut PointsTo<N>>, Tracked(tree): Tracked<&mut Tree>) -> (r: (Key, bool))
    requires placed(*old(cell), slot, *old(tree)), *old(tree) is Fork,
    ensures
        placed(*final(cell), slot, *final(tree)),
        r.1 == (final(tree).height() != old(tree).height()),
        old(tree).height() - 1 <= final(tree).height() <= old(tree).height(),
        old(tree).items().len() > 0, r.0 == old(tree).items().last().1,
        keys(final(tree).items()) == keys(old(tree).items()).drop_last(),
    decreases old(tree).height(),
{
    let ghost before = *tree;
    let x = *ptr_ref(slot, Tracked(&*cell));
    proof { tree::shallow(tree, x); }
    let tracked (mut xc, mut xb) = Tree::take(tree).open();
    let ghost m = seq![(x, xc.key.value())];
    proof {
        before.parted(x);
        before.listed();
        before.below(0).natural();
        before.below(1).natural();
    }
    if tree::child(x, 1, Tracked(&xc)).addr() == 0 {
        let k = tree::key(x, Tracked(&xc));
        ptr_mut_write(slot, Tracked(&mut *cell), tree::child(x, 0, Tracked(&xc)));
        proof {
            *tree = xb.tracked_remove(0);
            assert(before.items() =~= tree.items() + m);
            assert(keys(tree.items()) =~= keys(before.items()).drop_last());
        }
        tree::discard(x, Tracked(xc));
        return (k, true);
    }
    let tracked mut under = xb.tracked_remove(1);
    let tracked mut link = xc.links.tracked_remove(1);
    let (k, changed) = detach_max(tree::link(x, 1), Tracked(&mut link), Tracked(&mut under));
    proof {
        xc.links.tracked_insert(1, link);
        let ghost now = under.items();
        xb.tracked_insert(1, under);
        *tree = Tree::Fork { cell: xc, below: xb };
        let l = before.below(0).items();
        let r = before.below(1).items();
        assert(before.items() == l + m + r);
        assert(tree.items() == l + m + now);
        assert(keys(now).len() == now.len() && keys(r).len() == r.len());
        assert(keys(now).len() == r.len() - 1);
        assert forall|j: int| 0 <= j < now.len() implies (#[trigger] now[j]).1 == r[j].1 by {
            assert(keys(now)[j] == keys(r).drop_last()[j]);
            assert(keys(now)[j] == now[j].1 && keys(r)[j] == r[j].1);
        }
        assert(keys(tree.items()) =~= keys(before.items()).drop_last());
    }
    (k, changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree)))
}

/// What `erase` did: the key at `i` is gone, or it was not there and the result is null.
spec fn erased(by: Order, key: Key, a: Seq<Key>, b: Seq<Key>, p: N, i: int) -> bool {
    if p@.addr == 0 {
        b == a && (by.total() && sorted(by, a) ==> parts(by, a, i, key))
    } else {
        &&& 0 <= i < a.len() && b == a.remove(i)
        &&& by.total() ==> by.rank(a[i]) == by.rank(key)
        &&& sorted(by, a) ==> sorted(by, b)
    }
}

/// From a tree below a node to the node.
proof fn thinned(by: Order, key: Key, a: Tree, b: Tree, p: N, right: bool, i: int)
    requires
        a is Fork, b is Fork, a->Fork_below.dom().contains(0), a->Fork_below.dom().contains(1),
        b->Fork_below.dom().contains(0), b->Fork_below.dom().contains(1),
        b.cell().at == a.cell().at, b.cell().key == a.cell().key,
        right ==> b.below(0) == a.below(0) && erased(by, key, keys(a.below(1).items()), keys(b.below(1).items()), p, i),
        !right ==> b.below(1) == a.below(1) && erased(by, key, keys(a.below(0).items()), keys(b.below(0).items()), p, i),
        by.total() ==> by.rank(key) != by.rank(a.cell().key.value())
            && (right <==> by.rank(key) > by.rank(a.cell().key.value())),
    ensures
        erased(by, key, keys(a.items()), keys(b.items()), p, if right { a.below(0).items().len() + 1 + i } else { i }),
{
    let l = keys(a.below(0).items());
    let m = a.cell().key.value();
    let r = keys(a.below(1).items());
    let s = keys(a.items());
    let t = keys(b.items());
    let at = if right { l.len() + 1 + i } else { i };
    assert(s =~= l + seq![m] + r);
    assert(t =~= keys(b.below(0).items()) + seq![m] + keys(b.below(1).items()));
    if p@.addr != 0 {
        assert(t =~= s.remove(at));
        thinner(by, s, at);
    } else {
        assert(t =~= s);
        if by.total() && sorted(by, s) {
            assert(s[l.len() as int] == m);
            assert forall|x: int, y: int| 0 <= x < y < l.len() implies by.rank(#[trigger] l[x]) < by.rank(#[trigger] l[y]) by {
                assert(s[x] == l[x] && s[y] == l[y]);
            }
            assert forall|x: int, y: int| 0 <= x < y < r.len() implies by.rank(#[trigger] r[x]) < by.rank(#[trigger] r[y]) by {
                assert(s[l.len() + 1 + x] == r[x] && s[l.len() + 1 + y] == r[y]);
            }
            assert forall|j: int| 0 <= j < at implies by.rank(#[trigger] s[j]) < by.rank(key) by {
                if right {
                    if j > l.len() { assert(s[j] == r[j - l.len() - 1]); }
                } else { assert(s[j] == l[j]); }
            }
            assert forall|j: int| at <= j < s.len() implies by.rank(#[trigger] s[j]) > by.rank(key) by {
                if right { assert(s[j] == r[j - l.len() - 1]); }
                else if j < l.len() { assert(s[j] == l[j]); }
            }
        }
    }
}

proof fn thinner(by: Order, s: Seq<Key>, i: int)
    requires 0 <= i < s.len(),
    ensures sorted(by, s) ==> sorted(by, s.remove(i)),
{
    let old = |n: int| if n < i { n } else { n + 1 };
    if sorted(by, s) {
        assert forall|x: int, y: int| 0 <= x < y < s.remove(i).len() implies
            by.rank(#[trigger] s.remove(i)[x]) < by.rank(#[trigger] s.remove(i)[y]) by {
            assert(s.remove(i)[x] == s[old(x)] && s.remove(i)[y] == s[old(y)]);
        }
    }
}

/// Takes the key out of the tree. Returns the node above it, whether the tree got lower,
/// and the place of the key. Null means that it was not there.
fn erase(key: Key, slot: Slot, parent: N, by: Order, Tracked(cell): Tracked<&mut PointsTo<N>>,
    Tracked(tree): Tracked<&mut Tree>) -> (r: (N, bool, Ghost<int>))
    requires placed(*old(cell), slot, *old(tree)), *old(tree) is Fork ==> parent@.addr != 0,
        by.takes(key), by.takes_all(old(tree).items()),
    ensures
        placed(*final(cell), slot, *final(tree)),
        r.1 == (final(tree).height() != old(tree).height()),
        old(tree).height() - 1 <= final(tree).height() <= old(tree).height(),
        erased(by, key, keys(old(tree).items()), keys(final(tree).items()), r.0, r.2@),
    decreases old(tree).height(),
{
    let ghost before = *tree;
    let x = *ptr_ref(slot, Tracked(&*cell));
    if x.addr() == 0 {
        return (x, false, Ghost(0));
    }
    proof { tree::shallow(tree, x); }
    let tracked (mut xc, mut xb) = Tree::take(tree).open();
    proof { before.spread(); }
    let c = by.compare(key, tree::key(x, Tracked(&xc)), Ghost(x), Tracked(&xc));
    let ghost here = before.below(0).items().len() as int;
    let ghost m = seq![(x, xc.key.value())];
    let ghost l = before.below(0).items();
    let ghost r = before.below(1).items();
    proof {
        before.parted(x);
        before.listed();
        before.below(0).natural();
        before.below(1).natural();
        assert(before.items() == l + m + r);
    }
    if c != 0 {
        let k = side(c);
        let ghost kk = k as int;
        let tracked mut under = xb.tracked_remove(kk);
        let tracked mut link = xc.links.tracked_remove(kk);
        let (p, changed, Ghost(i)) = erase(key, tree::link(x, k), x, by, Tracked(&mut link), Tracked(&mut under));
        proof {
            xc.links.tracked_insert(kk, link);
            xb.tracked_insert(kk, under);
            *tree = Tree::Fork { cell: xc, below: xb };
            thinned(by, key, before, *tree, p, k == 1, i);
        }
        let changed = changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree));
        return (p, changed, Ghost(if k == 1 { here + 1 + i } else { i }));
    }
    assert(keys(before.items())[here] == xc.key.value());
    proof { thinner(by, keys(before.items()), here); }
    if tree::child(x, 0, Tracked(&xc)).addr() == 0 {
        ptr_mut_write(slot, Tracked(&mut *cell), tree::child(x, 1, Tracked(&xc)));
        proof {
            *tree = xb.tracked_remove(1);
            assert(tree.items() == r && l.len() == 0);
            assert(keys(tree.items()) =~= keys(before.items()).remove(here));
        }
        tree::discard(x, Tracked(xc));
        return (parent, true, Ghost(here));
    }
    // The node of the last key on the left goes, and its key comes here.
    let tracked mut under = xb.tracked_remove(0);
    let tracked mut link = xc.links.tracked_remove(0);
    assert(under.wf(link.value()) && under is Fork);
    let (k, changed) = detach_max(tree::link(x, 0), Tracked(&mut link), Tracked(&mut under));
    proof { xc.links.tracked_insert(0, link); }
    tree::set_key(x, k, Tracked(&mut xc));
    proof {
        let ghost now = under.items();
        xb.tracked_insert(0, under);
        *tree = Tree::Fork { cell: xc, below: xb };
        assert(tree.items() == now + seq![(x, k)] + r);
        assert(keys(now).len() == now.len() && keys(l).len() == l.len());
        assert(keys(now).len() == l.len() - 1);
        assert forall|j: int| 0 <= j < now.len() implies (#[trigger] now[j]).1 == l[j].1 by {
            assert(keys(now)[j] == keys(l).drop_last()[j]);
            assert(keys(now)[j] == now[j].1 && keys(l)[j] == l[j].1);
        }
        assert(keys(tree.items()) =~= keys(before.items()).remove(here));
    }
    (parent, changed && repair(slot, Tracked(&mut *cell), Tracked(&mut *tree)), Ghost(here))
}

/// Shows the caller each node: once if there is nothing below it, and otherwise before,
/// between and after the trees below it.
fn walk(x: N, act: Calls, d: usize, Tracked(tree): Tracked<&Tree>)
    requires tree.wf(x), d <= 96,
    decreases tree.height(),
{
    if x.addr() == 0 {
        return;
    }
    let tracked cell = tree.cell_ref();
    proof {
        tree.below(0).natural();
        tree.below(1).natural();
    }
    if tree::stored(x, Tracked(cell)) == 1 {
        act.visit(x, 3, d as i32, Tracked(cell));
        return;
    }
    let Some(next) = depth(d) else {
        return;
    };
    act.visit(x, 0, d as i32, Tracked(cell));
    walk(tree::child(x, 0, Tracked(cell)), act, next, Tracked(tree.below_ref(0)));
    act.visit(x, 1, d as i32, Tracked(cell));
    walk(tree::child(x, 1, Tracked(cell)), act, next, Tracked(tree.below_ref(1)));
    act.visit(x, 2, d as i32, Tracked(cell));
}

/// Frees all nodes.
fn destroy(x: N, heir: Heir, Tracked(tree): Tracked<Tree>)
    requires tree.wf(x), heir.takes_all(tree.items()),
    decreases tree.height(),
{
    if x.addr() == 0 {
        return;
    }
    proof {
        tree.below(0).natural();
        tree.below(1).natural();
        tree.spread();
    }
    let tracked (mut cell, mut below) = tree.open();
    destroy(tree::child(x, 0, Tracked(&cell)), heir, Tracked(below.tracked_remove(0)));
    destroy(tree::child(x, 1, Tracked(&cell)), heir, Tracked(below.tracked_remove(1)));
    let key = tree::key(x, Tracked(&cell));
    heir.take(key, Tracked(&mut cell.key));
    tree::discard(x, Tracked(cell));
}

/// # Safety
/// As for `tree::kept`; `slot` may be null.
#[inline(always)]
unsafe fn search(key: Key, slot: Slot, by: Order) -> (r: N)
    requires slot@.addr == 0 || tree::seated(slot, 8), by.takes(key),
    ensures slot@.addr == 0 ==> r@.addr == 0,
{
    if slot.addr() == 0 {
        return null_mut();
    }
    let (Tracked(mut cell), Tracked(mut tree)) = unsafe { tree::kept(slot, Ghost(by)) };
    let root = *ptr_ref(slot, Tracked(&cell));
    proof { tree::shallow(&mut tree, root); }
    let mut path = [0u8; ROUTE];
    let (hit, end, Ghost(trail)) = trace(key, root, by, &mut path, Tracked(&tree));
    if hit.addr() != 0 {
        return hit;
    }
    insert(key, slot, &path, 0, end, Ghost((by, end as int, trail)), Tracked(&mut cell), Tracked(&mut tree)).0
}

/// # Safety
/// As for `tree::kept`; `slot` may be null.
#[inline(always)]
unsafe fn delete(key: Key, slot: Slot, by: Order) -> N
    requires slot@.addr == 0 || tree::seated(slot, 8), by.takes(key),
{
    if slot.addr() == 0 {
        return null_mut();
    }
    let (Tracked(mut cell), Tracked(mut tree)) = unsafe { tree::kept(slot, Ghost(by)) };
    let root = *ptr_ref(slot, Tracked(&cell));
    erase(key, slot, root, by, Tracked(&mut cell), Tracked(&mut tree)).0
}

/// # Safety
/// As for `tree::lent`; `slot` may be null.
#[inline(always)]
unsafe fn look(key: Key, slot: *const N, by: Order) -> N
    requires slot@.addr == 0 || tree::seated(slot as *mut N, 8), by.takes(key),
{
    if slot.addr() == 0 {
        return null_mut();
    }
    let (Tracked(cell), Tracked(tree)) = unsafe { tree::lent(slot, Ghost(by)) };
    find(key, *ptr_ref(slot, Tracked(cell)), by, Tracked(tree)).0
}

/// # Safety
/// As for `tree::seen`.
#[inline(always)]
unsafe fn show(root: N, act: Calls)
    requires root@.addr == 0 || tree::seated(root, tree::NODE as int),
{
    walk(root, act, 0, unsafe { tree::seen(root) })
}

/// # Safety
/// As for `tree::given`.
#[inline(always)]
unsafe fn release(root: N, heir: Heir)
    requires root@.addr == 0 || tree::seated(root, tree::NODE as int),
{
    destroy(root, heir, unsafe { tree::given(root, Ghost(heir)) })
}

/// # Safety
/// `slot` is null, or aligned and has null or the root that this family left there, and
/// nobody else uses the tree during the call. `comp` takes this key and each of the tree, and
/// does not unwind.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
unsafe extern "C" fn tsearch(key: Key, slot: Slot, comp: Order) -> (r: N)
    requires slot@.addr == 0 || tree::seated(slot, 8), comp.takes(key),
    ensures slot@.addr == 0 ==> r@.addr == 0,
{
    // SAFETY: the contract.
    unsafe { search(key, slot, comp) }
}
}

/// # Safety
/// As for `tsearch`, but others may read the tree too.
#[unsafe(no_mangle)]
unsafe extern "C" fn tfind(key: *const c_void, slot: *const N, comp: Cmp) -> N {
    // SAFETY: the contract.
    unsafe { look(key.cast(), slot, Order(comp)) }
}

/// # Safety
/// As for `tsearch`.
#[unsafe(no_mangle)]
unsafe extern "C" fn tdelete(key: *const c_void, slot: Slot, comp: Cmp) -> N {
    // SAFETY: the contract.
    unsafe { delete(key.cast(), slot, Order(comp)) }
}

/// # Safety
/// `root` is null or a node of a tree that nobody changes during the call. `act` takes
/// a node and does not unwind.
#[unsafe(no_mangle)]
unsafe extern "C" fn twalk(root: N, act: Visit) {
    // SAFETY: the contract.
    unsafe { show(root, Calls(act)) }
}

/// # Safety
/// `root` is null or the root of a tree that nobody uses any more. `reclaim` takes each key
/// of the tree and does not unwind.
#[unsafe(no_mangle)]
unsafe extern "C" fn tdestroy(root: N, reclaim: Option<Reclaim>) {
    // SAFETY: the contract.
    unsafe { release(root, Heir(reclaim)) }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/avl.rs"]
mod bounded;
