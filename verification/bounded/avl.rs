//! `tsearch`, `tfind` and `tdelete`. `repair`, the step that they repeat on the
//! way to the root, is checked on subtrees of any height, so that result does
//! not depend on a bound. The descent is checked on small trees only. Verus proves both
//! for all trees; here the code runs without that proof.
use super::*;
use crate::tree::{Cell, Node};
use core::{ffi::c_int, ptr};

unsafe extern "C" {
    #[link_name = "malloc"]
    fn block(n: usize) -> *mut c_void;
}

/// `tree::new` with an allocator that may fail.
fn new_or_not(key: Key) -> (N, Tracked<Option<Cell>>) {
    if kani::any() {
        return (ptr::null_mut(), Tracked::assume_new());
    }
    let child = [ptr::null_mut(); 2];
    // SAFETY: a new node.
    unsafe {
        let x = block(size_of::<Node>()).cast::<Node>();
        x.write(Node {
            key,
            child,
            height: 1,
        });
        (x, Tracked::assume_new())
    }
}

/// The addresses of `tree.rs` as places of the struct, which the solver needs far less
/// time for than for sums of numbers.
fn link_place(x: N, k: usize) -> Slot {
    // SAFETY: a node of the harness.
    unsafe { (&raw mut (*x).child).cast::<N>().add(k) }
}
fn stored_place(x: N, _: Tracked<&Cell>) -> i32 {
    // SAFETY: a node of the harness.
    unsafe { (*x).height }
}
fn set_height_place(x: N, v: i32, _: Tracked<&mut Cell>) {
    // SAFETY: a node of the harness.
    unsafe { (*x).height = v }
}

fn ht(x: N) -> i32 {
    if x.is_null() {
        return 0;
    }
    // SAFETY: a node of the harness.
    unsafe { (*x).height }
}

/// Keys are numbers in the place of pointers.
unsafe extern "C" fn order(a: *const c_void, b: *const c_void) -> c_int {
    a.addr() as c_int - b.addr() as c_int
}

/// Checks the keys in `low..high` below `x` and returns the height of `x` and
/// the set of its keys.
unsafe fn check(x: N, low: usize, high: usize, levels: usize) -> (i32, u32) {
    if x.is_null() {
        return (0, 0);
    }
    assert!(levels != 0);
    // SAFETY: a node of the tree.
    unsafe {
        let key = (*x).key.addr();
        assert!(low <= key && key < high);
        let (l, left) = check((*x).child[0], low, key, levels - 1);
        let (r, right) = check((*x).child[1], key + 1, high, levels - 1);
        assert!(l - r <= 1 && r - l <= 1);
        assert!((*x).height == 1 + l.max(r));
        ((*x).height, left | right | 1 << key)
    }
}

/// Any balanced tree of up to `levels` levels with keys in `low..high`.
unsafe fn any_tree(low: usize, high: usize, levels: u32) -> N {
    if levels == 0 || kani::any() {
        return ptr::null_mut();
    }
    let middle = low + (high - low) / 2;
    // SAFETY: a new node.
    unsafe {
        let left = any_tree(low, middle, levels - 1);
        let right = any_tree(middle + 1, high, levels - 1);
        let (l, r) = (ht(left), ht(right));
        kani::assume(l - r <= 1 && r - l <= 1);
        let x = block(size_of::<Node>()).cast::<Node>();
        x.write(Node {
            key: ptr::without_provenance(middle),
            child: [left, right],
            height: 1 + l.max(r),
        });
        x
    }
}

/// Every key of every tree of up to two levels.
#[kani::proof]
#[kani::stub(crate::tree::link, link_place)]
#[kani::stub(crate::tree::stored, stored_place)]
#[kani::stub(crate::tree::set_height, set_height_place)]
#[kani::unwind(4)]
fn delete_from_any_tree() {
    // SAFETY: a tree of these functions.
    unsafe {
        let mut root = any_tree(0, 3, 2);
        let (_, set) = check(root, 0, 3, 2);
        let k = kani::any_where(|k: &usize| *k < 3);
        let done = tdelete(ptr::without_provenance(k), &mut root, order);
        assert!(done.is_null() || set >> k & 1 != 0);
        assert!(check(root, 0, 3, 2).1 == set & !(1 << k));
    }
}

/// A new key at any place of every tree of up to two levels, and a known key,
/// with an allocator that may fail.
#[kani::proof]
#[kani::stub(crate::tree::link, link_place)]
#[kani::stub(crate::tree::stored, stored_place)]
#[kani::stub(crate::tree::set_height, set_height_place)]
#[kani::stub(crate::tree::new, new_or_not)]
#[kani::unwind(4)]
fn insert_into_any_tree() {
    // SAFETY: a tree of these functions.
    unsafe {
        let mut root = any_tree(0, 3, 2);
        // Odd keys, so that an even one goes to any empty place.
        for x in [root, child(root, 0), child(root, 1)] {
            if !x.is_null() {
                (*x).key = ptr::without_provenance((*x).key.addr() * 2 + 1);
            }
        }
        let (_, set) = check(root, 0, 7, 2);
        let k = kani::any_where(|k: &usize| *k < 7);
        let key = ptr::without_provenance::<c_void>(k);
        let known = set >> k & 1 != 0;
        let found = tfind(key, &root, order);
        assert!(found.is_null() != known);
        let node = tsearch(key.cast(), &mut root, Order(order));
        if node.is_null() {
            assert!(!known && check(root, 0, 7, 2).1 == set);
        } else {
            assert!((*node).key == key.cast() && (!known || node == found));
            assert!(check(root, 0, 7, 3).1 == set | 1 << k);
        }
    }
}

unsafe fn child(x: N, side: usize) -> N {
    if x.is_null() {
        x
    } else {
        // SAFETY: a node of the tree.
        unsafe { (*x).child[side] }
    }
}

/// A subtree that `repair` may not look into, of any height that fits.
fn opaque(name: usize, height: i32) -> Node {
    Node {
        key: ptr::without_provenance(name),
        child: [ptr::null_mut(); 2],
        height,
    }
}

/// A node whose subtrees have any heights that differ by up to two, as after
/// one insertion or deletion below it. The rotation keeps the order of the
/// keys and of the subtrees, balances all three nodes, sets their heights, and
/// says whether the height of the place changed.
#[kani::proof]
#[kani::stub(crate::tree::link, link_place)]
#[kani::stub(crate::tree::stored, stored_place)]
#[kani::stub(crate::tree::set_height, set_height_place)]
fn repair_any_node() {
    // In the order of the keys: a X b Z c Y d, where the higher child of X is
    // on side `d` and mirrored if that is the left one.
    let heights: [i32; 4] = kani::any();
    kani::assume(heights.iter().all(|h| 0 <= *h && *h <= 90));
    let mut sub: [Node; 4] = [
        opaque(10, heights[0]),
        opaque(11, heights[1]),
        opaque(12, heights[2]),
        opaque(13, heights[3]),
    ];
    let part = sub.as_mut_ptr();
    // SAFETY: the nodes live to the end.
    unsafe {
        let tree = |i: usize| {
            if heights[i] == 0 {
                ptr::null_mut()
            } else {
                part.add(i)
            }
        };
        let side = usize::from(kani::any::<bool>());
        let pair = |near: N, far: N| if side == 1 { [near, far] } else { [far, near] };
        let up = |l: i32, r: i32| 1 + l.max(r);
        let near = |l: i32, r: i32| l - r <= 1 && r - l <= 1;
        // The inner grandchild is a node or empty.
        let has_z: bool = kani::any();
        kani::assume(has_z || heights[1] == 0 && heights[2] == 0);
        let mut z = opaque(2, up(heights[1], heights[2]));
        z.child = pair(tree(1), tree(2));
        let z_height = if has_z { z.height } else { 0 };
        let z_node = if has_z { &raw mut z } else { ptr::null_mut() };
        kani::assume(!has_z || near(heights[1], heights[2]));
        let mut y = opaque(3, up(z_height, heights[3]));
        y.child = pair(z_node, tree(3));
        kani::assume(near(z_height, heights[3]));
        let y_height = y.height;
        kani::assume(y_height - heights[0] <= 2 && heights[0] - y_height <= 1);
        let prior = kani::any_where(|h: &i32| 1 <= *h && *h <= 95);
        let mut x = opaque(1, prior);
        x.child = pair(tree(0), &raw mut y);
        let mut root = &raw mut x;

        let changed = repair(&mut root, Tracked::assume_new(), Tracked::assume_new());

        // The names from the left to the right, down to the subtrees.
        let expected = [
            tree(0).cast_const(),
            &raw const x,
            tree(1),
            z_node,
            tree(2),
            &raw const y,
            tree(3),
        ];
        let mut found = [ptr::null::<Node>(); 7];
        let mut count = 0;
        let mut put = |n: N| {
            if !n.is_null() {
                found[count] = n;
                count += 1;
            }
        };
        let inner = |n: N| !n.is_null() && (*n).key.addr() < 10;
        let near_child = |n: N| (*n).child[1 - side];
        let far_child = |n: N| (*n).child[side];
        let good = |n: N| {
            let (l, r) = (ht((*n).child[0]), ht((*n).child[1]));
            near(l, r) && (*n).height == up(l, r)
        };
        assert!(good(root));
        for (child, last) in [(near_child(root), false), (far_child(root), true)] {
            if last {
                put(root);
            }
            if inner(child) {
                assert!(good(child));
                for (below, last) in [(near_child(child), false), (far_child(child), true)] {
                    if last {
                        put(child);
                    }
                    if inner(below) {
                        assert!(good(below));
                        put(near_child(below));
                        put(below);
                        put(far_child(below));
                    } else {
                        put(below);
                    }
                }
            } else {
                put(child);
            }
        }
        let mut at = 0;
        for n in expected {
            if !n.is_null() {
                assert!(found[at] == n);
                at += 1;
            }
        }
        assert!(at == count);
        assert!(changed == ((*root).height != prior));
        for (i, h) in heights.iter().enumerate() {
            assert!(sub[i].height == *h);
        }
    }
}
