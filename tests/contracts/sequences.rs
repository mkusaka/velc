//! Sequences of calls of the C library beside a small model of what C and musl promise. It is a
//! program of its own for run.py and uses only the public interface. A number of the tape that is
//! zero makes a step do nothing, so a failure shrinks to the steps that it needs.
#![no_std]
#![allow(static_mut_refs, clippy::missing_safety_doc)]

use core::cmp::Ordering;
use core::ffi::{c_int, c_void};
use pbt::*;

const NULL: *mut u8 = core::ptr::null_mut();

unsafe extern "C" {
    fn calloc(n: usize, size: usize) -> *mut u8;
    fn realloc(p: *mut u8, n: usize) -> *mut u8;
    fn aligned_alloc(align: usize, n: usize) -> *mut u8;
    fn malloc_usable_size(p: *mut u8) -> usize;
    fn setenv(name: *const u8, value: *const u8, overwrite: c_int) -> c_int;
    fn putenv(text: *mut u8) -> c_int;
    fn unsetenv(name: *const u8) -> c_int;
    fn clearenv() -> c_int;
    fn getenv(name: *const u8) -> *mut u8;
    static mut environ: *mut *mut u8;
    fn tsearch(key: *const u8, root: *mut *mut Node, cmp: Compare) -> *mut Node;
    fn tfind(key: *const u8, root: *const *mut Node, cmp: Compare) -> *mut Node;
    fn tdelete(key: *const u8, root: *mut *mut Node, cmp: Compare) -> *mut Node;
    fn twalk(root: *const Node, action: unsafe extern "C" fn(*const Node, c_int, c_int));
    fn tdestroy(root: *mut Node, free: unsafe extern "C" fn(*mut u8));
    fn hcreate_r(n: usize, table: *mut Table) -> c_int;
    fn hsearch_r(item: Entry, action: c_int, found: *mut *mut Entry, table: *mut Table) -> c_int;
    fn hdestroy_r(table: *mut Table);
    fn lsearch(key: *const c_void, base: *mut c_void, n: *mut usize, size: usize, cmp: CompareAny) -> *mut c_void;
    fn lfind(key: *const c_void, base: *const c_void, n: *mut usize, size: usize, cmp: CompareAny) -> *mut c_void;
    fn insque(item: *mut Link, after: *mut Link);
    fn remque(item: *mut Link);
    fn execl(path: *const u8, first: *const u8, ...) -> c_int;
    fn setrlimit(what: c_int, limits: *const [u64; 2]) -> c_int;
}
type Compare = unsafe extern "C" fn(*const u8, *const u8) -> c_int;
type CompareAny = unsafe extern "C" fn(*const c_void, *const c_void) -> c_int;

/// A block, and the byte that it is full of.
#[derive(Clone, Copy)]
struct Block {
    at: *mut u8,
    n: usize,
    salt: u8,
}

impl Block {
    fn byte(self, i: usize) -> u8 {
        self.salt ^ i as u8 ^ (i >> 8) as u8
    }
    unsafe fn write(self) {
        for i in 0..self.n {
            unsafe { self.at.add(i).write(self.byte(i)) };
        }
    }
    unsafe fn holds(self, n: usize) -> bool {
        (0..n).all(|i| unsafe { self.at.add(i).read() == self.byte(i) })
    }
}

fn block_size(d: &mut Draw) -> usize {
    match d.raw() % 8 {
        0 => 0,
        1..=4 => d.size(1, 200),
        5 => d.size(200, 5000),
        // Around the size from which a block is a mapping of its own.
        6 => d.size(120_000, 140_000),
        _ => usize::MAX - d.size(0, 1 << 20),
    }
}
const HUGE: usize = 1 << 40;

check!(allocator_steps, 3000, |d| {
    let mut blocks = [Block { at: NULL, n: 0, salt: 0 }; 10];
    for step in 0..60 {
        let what = d.raw() % 7;
        if what == 0 {
            continue;
        }
        let k = d.size(0, 9);
        let old = blocks[k];
        if what == 6 {
            ensure!(old.holds(old.n));
            c::release(old.at);
            blocks[k].at = NULL;
            blocks[k].n = 0;
            continue;
        }
        let n = block_size(d);
        put_errno(0);
        let mut align = 16;
        let new = if what == 5 {
            // Growing, shrinking, from nothing; to nothing is another function in musl.
            let n = n.max(1);
            let p = core::hint::black_box(realloc(old.at, n));
            ensure!(p.is_null() || Block { at: p, ..old }.holds(old.n.min(n)));
            if p.is_null() {
                ensure!(n > HUGE && errno_now() == 12 && old.holds(old.n));
                continue;
            }
            Block { at: p, n, salt: step as u8 }
        } else {
            ensure!(old.holds(old.n));
            c::release(old.at);
            let (p, n) = match what {
                1 | 2 => (c::malloc(n), n),
                3 => {
                    let one = d.size(1, 9);
                    let p = calloc(n / one, one);
                    let n = n / one * one;
                    ensure!(p.is_null() || n > HUGE || (0..n).all(|i| *p.add(i) == 0));
                    (p, n)
                }
                _ => {
                    align = 1 << d.size(0, 16);
                    let n = n / align * align;
                    (aligned_alloc(align, n), n)
                }
            };
            let p = core::hint::black_box(p);
            blocks[k].at = NULL;
            blocks[k].n = 0;
            if p.is_null() {
                ensure!(n > HUGE && errno_now() == 12);
                continue;
            }
            Block { at: p, n, salt: step as u8 }
        };
        ensure!(new.n <= HUGE && new.at.addr() % align.max(16) == 0 && malloc_usable_size(new.at) >= new.n);
        for (i, b) in blocks.iter().enumerate() {
            let apart = new.at.addr() + new.n.max(1) <= b.at.addr() || b.at.addr() + b.n.max(1) <= new.at.addr();
            ensure!(i == k || b.at.is_null() || apart);
        }
        new.write();
        blocks[k] = new;
    }
    for b in blocks {
        ensure!(b.holds(b.n));
        c::release(b.at);
    }
});

const NAMES: [&[u8]; 4] = [b"A\0", b"AB\0", b"B\0", b"PATH_LIKE\0"];

unsafe fn text<'a>(p: *const u8) -> &'a [u8] {
    unsafe { core::ffi::CStr::from_ptr(p.cast()).to_bytes() }
}

check!(environment_steps, 5000, |d| {
    // Strings given to putenv belong to the environment as they are.
    static mut GIVEN: [[u8; 32]; 60] = [[0; 32]; 60];
    // The value of each name: where it must be, if the program gave the string, and its bytes.
    let mut model: [Option<(*mut u8, [u8; 8])>; 4] = [None; 4];
    ensure!(clearenv() == 0);
    for step in 0..60 {
        let what = d.raw() % 8;
        if what == 0 {
            continue;
        }
        let k = d.size(0, 3);
        let name = NAMES[k];
        let mut value = [0; 8];
        let long = d.size(0, 7);
        value[..long].fill(b'0' + (step % 70) as u8);
        match what {
            1..=3 => {
                let overwrite = d.bool();
                ensure!(setenv(name.as_ptr(), value.as_ptr(), overwrite as c_int) == 0);
                if overwrite || model[k].is_none() {
                    model[k] = Some((NULL, value));
                }
                // The library has a copy.
                value.fill(b'?');
            }
            4 => {
                let given = &mut GIVEN[step];
                let n = name.len() - 1;
                given[..n].copy_from_slice(&name[..n]);
                given[n] = b'=';
                given[n + 1..n + 9].copy_from_slice(&value);
                ensure!(putenv(given.as_mut_ptr()) == 0);
                model[k] = Some((given.as_mut_ptr().add(n + 1), value));
            }
            5 => {
                // As in musl, a text without a value takes the name away.
                ensure!(if d.bool() { putenv(name.as_ptr().cast_mut()) } else { unsetenv(name.as_ptr()) } == 0);
                model[k] = None;
            }
            6 => {
                for bad in [c"", c"A=", c"=A"] {
                    put_errno(0);
                    ensure!(setenv(bad.as_ptr().cast(), value.as_ptr(), 1) == -1 && errno_now() == 22);
                    put_errno(0);
                    ensure!(unsetenv(bad.as_ptr().cast()) == -1 && errno_now() == 22);
                }
            }
            _ => {
                // Clearing is rare enough to leave something to look at.
                if d.raw() % 4 == 3 {
                    ensure!(clearenv() == 0);
                    model = [None; 4];
                }
            }
        }
        for (k, m) in model.iter().enumerate() {
            let p = getenv(NAMES[k].as_ptr());
            ensure!(p.is_null() == m.is_none());
            if let Some((at, value)) = m {
                ensure!(text(p) == text(value.as_ptr()) && (at.is_null() || *at == p));
            }
        }
        let mut n = 0;
        while !environ.is_null() && !(*environ.add(n)).is_null() {
            n += 1;
        }
        ensure!(n == model.iter().flatten().count());
    }
});

#[repr(C)]
struct Node {
    key: *const u8,
}
const fn key(k: usize) -> *const u8 {
    core::ptr::without_provenance(k + 1)
}
unsafe extern "C" fn by_address(a: *const u8, b: *const u8) -> c_int {
    match a.cmp(&b) {
        Ordering::Less => -7,
        Ordering::Equal => 0,
        Ordering::Greater => 9,
    }
}
static mut VISITS: ([usize; 32], usize, c_int) = ([0; 32], 0, 0);
unsafe extern "C" fn visit(node: *const Node, order: c_int, depth: c_int) {
    // postorder and leaf are the visits in the order of the keys.
    unsafe {
        VISITS.2 = VISITS.2.max(depth);
        if order == 1 || order == 3 {
            VISITS.0[VISITS.1 % 32] = (*node).key.addr() - 1;
            VISITS.1 += 1;
        }
    }
}
unsafe extern "C" fn count_key(k: *mut u8) {
    unsafe { VISITS.0[VISITS.1 % 32] = k.addr() - 1 };
    unsafe { VISITS.1 += 1 };
}

check!(tree_steps, 5000, |d| {
    let mut root = core::ptr::null_mut();
    let mut there = [false; 32];
    for _ in 0..200 {
        let what = d.raw() % 5;
        if what == 0 {
            continue;
        }
        let k = d.size(0, 31);
        match what {
            1 | 2 => {
                let node = tsearch(key(k), &mut root, by_address);
                ensure!(!node.is_null() && (*node).key == key(k));
                there[k] = true;
            }
            3 => {
                let parent = tdelete(key(k), &mut root, by_address);
                ensure!(parent.is_null() != there[k]);
                there[k] = false;
            }
            _ => {
                let node = tfind(key(k), &root, by_address);
                ensure!(node.is_null() != there[k] && (node.is_null() || (*node).key == key(k)));
            }
        }
        VISITS = ([0; 32], 0, 0);
        twalk(root, visit);
        let n = there.iter().filter(|x| **x).count();
        ensure!(VISITS.1 == n && root.is_null() == (n == 0));
        ensure!((0..32).filter(|k| there[*k]).eq(VISITS.0[..n].iter().copied()));
        // An AVL tree of 32 keys has at most 6 levels, one of 12 keys at most 4.
        ensure!(VISITS.2 <= if n >= 20 { 5 } else if n >= 12 { 4 } else { 3 } && (n != 1 || VISITS.2 == 0));
    }
    VISITS = ([0; 32], 0, 0);
    tdestroy(root, count_key);
    let mut freed = [false; 32];
    for k in &VISITS.0[..VISITS.1.min(32)] {
        ensure!(!freed[*k]);
        freed[*k] = true;
    }
    ensure!(freed == there);
});

#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    key: *const u8,
    data: *mut u8,
}
#[repr(C)]
struct Table([usize; 2]);

check!(table_steps, 5000, |d| {
    let mut table = Table([0; 2]);
    ensure!(hcreate_r(d.size(0, 40), &mut table) != 0);
    // Two copies of each key: the text counts, not the place.
    let names: [[[u8; 4]; 40]; 2] = core::array::from_fn(|_| core::array::from_fn(|k| [b'k', b'0' + k as u8 / 10, b'0' + k as u8 % 10, 0]));
    let mut model = [None; 40];
    for step in 0..150 {
        let what = d.raw() % 4;
        if what == 0 {
            continue;
        }
        let k = d.size(0, 39);
        let item = Entry { key: names[d.size(0, 1)][k].as_ptr(), data: core::ptr::without_provenance_mut(step + 1) };
        let mut found = core::ptr::null_mut();
        let r = hsearch_r(item, (what < 3) as c_int, &mut found, &mut table);
        if what < 3 {
            ensure!(r != 0);
            // Entering a key that is there finds the old entry.
            model[k].get_or_insert(step + 1);
        }
        ensure!((r != 0) == model[k].is_some() && found.is_null() == (r == 0));
        ensure!(found.is_null() || text((*found).key) == &names[0][k][..3] && Some((*found).data.addr()) == model[k]);
    }
    for (k, m) in model.iter().enumerate() {
        let mut found = core::ptr::null_mut();
        let r = hsearch_r(Entry { key: names[0][k].as_ptr(), data: NULL }, 0, &mut found, &mut table);
        ensure!((r != 0) == m.is_some() && (r == 0 || Some((*found).data.addr()) == *m));
    }
    hdestroy_r(&mut table);
});

unsafe extern "C" fn by_first_byte(a: *const c_void, b: *const c_void) -> c_int {
    unsafe { *a.cast::<u8>() as c_int - *b.cast::<u8>() as c_int }
}

unsafe extern "C" fn unwanted(_: *const c_void, _: *const c_void) -> c_int {
    put_errno(-1);
    0
}

// Arrays that C cannot have, and no table. musl looks at the elements and at the table.
check!(search_refuses, 5000, |d| {
    let size = d.size(1, isize::MAX as usize);
    let n = d.size(isize::MAX as usize / size + 1, usize::MAX);
    let at = d.place(0, 8, 8);
    let mut count = n;
    d.remember();
    put_errno(0);
    ensure!(lfind(at.cast(), at.cast(), &mut count, size, unwanted).is_null() && errno_now() == 75 && count == n);
    // One element more is too many here.
    count = n - d.size(0, 1);
    let before = count;
    put_errno(0);
    ensure!(lsearch(at.cast(), at.cast(), &mut count, size, unwanted).is_null() && errno_now() == 75 && count == before);
    let mut table = Table([0; 2]);
    let mut found = at.cast::<Entry>();
    put_errno(0);
    let r = hsearch_r(Entry { key: c"key".as_ptr().cast(), data: NULL }, d.bool() as c_int, &mut found, &mut table);
    ensure!(r == 0 && found.is_null() && errno_now() == 22 && d.kept(at, 0));
});

// Elements of any size at the end of the readable bytes; the second byte tells who wrote it.
check!(array_steps, 5000, |d| {
    let size = d.size(2, 40);
    let most = 30;
    let base = d.place(0, size * most, 1);
    let mut model = [(0u8, 0u8); 30];
    let mut n = 0;
    for step in 0..most {
        let what = d.raw() % 4;
        if what == 0 {
            continue;
        }
        let element = d.place(1, size, 1);
        element.write_bytes(step as u8, size);
        element.write(d.size(0, 40) as u8);
        let at = model[..n].iter().position(|m| m.0 == *element);
        let mut count = n;
        d.remember();
        let r = if what < 3 {
            lsearch(element.cast(), base.cast(), &mut count, size, by_first_byte)
        } else {
            lfind(element.cast(), base.cast(), &mut count, size, by_first_byte)
        };
        let added = what < 3 && at.is_none();
        ensure!(count == n + added as usize);
        ensure!(r.cast::<u8>() == if added { base.add(n * size) } else { at.map_or(NULL, |i| base.add(i * size)) });
        ensure!(d.kept(base.add(n * size), if added { size } else { 0 }));
        if added {
            ensure!((0..size).all(|i| *base.add(n * size + i) == *element.add(i)));
            model[n] = (*element, step as u8);
            n += 1;
        }
    }
});

#[repr(C)]
#[derive(Clone, Copy)]
struct Link {
    next: *mut Link,
    prev: *mut Link,
    more: usize,
}

// Two lists, each an array of the numbers of its links in their order.
check!(queue_steps, 5000, |d| {
    const N: usize = 9;
    let none = core::ptr::null_mut();
    let mut links = [Link { next: none, prev: none, more: 77 }; N];
    let at = links.as_mut_ptr();
    let mut lists = [[0usize; N]; 2];
    let mut long = [0; 2];
    for _ in 0..100 {
        let what = d.raw() % 3;
        if what == 0 {
            continue;
        }
        let l = d.size(0, 1);
        let k = d.size(0, N - 1);
        let place = lists.iter().zip(long).enumerate().find_map(|(l, (list, n))| list[..n].iter().position(|x| *x == k).map(|i| (l, i)));
        match place {
            None if what == 1 => {
                // Behind a link of the list, or as the first of an empty one.
                let i = if long[l] == 0 { 0 } else { d.size(1, long[l]) };
                insque(at.add(k), if i == 0 { none } else { at.add(lists[l][i - 1]) });
                lists[l].copy_within(i..N - 1, i + 1);
                lists[l][i] = k;
                long[l] += 1;
            }
            Some((l, i)) if what == 2 => {
                remque(at.add(k));
                lists[l].copy_within(i + 1.., i);
                long[l] -= 1;
            }
            _ => {}
        }
        for (list, n) in lists.iter().zip(long) {
            for i in 0..n {
                let link = *at.add(list[i]);
                ensure!(link.more == 77);
                ensure!(link.prev == if i == 0 { none } else { at.add(list[i - 1]) });
                ensure!(link.next == if i + 1 == n { none } else { at.add(list[i + 1]) });
            }
        }
    }
});

// A long list needs memory of its own. musl has it on the stack instead, so this is not compared.
check!(exec_no_memory, 20, |d| {
    let many = d.size(0, 1) == 1;
    let pid = c::fork();
    if pid == 0 {
        // RLIMIT_AS
        if setrlimit(9, &[0, 0]) != 0 {
            c::_exit(100);
        }
        put_errno(0);
        let (p, x) = (c"/proc/self/nothing".as_ptr().cast::<u8>(), c"x".as_ptr().cast::<u8>());
        let end = core::ptr::null::<u8>();
        let r = if many {
            execl(p, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, x, end)
        } else {
            execl(p, x, x, x, end)
        };
        c::_exit(if r == -1 { errno_now() } else { 101 });
    }
    let mut status = -1;
    ensure!(c::waitpid(pid, &mut status, 0) == pid);
    ensure!(status == (if many { 12 } else { 2 }) << 8);
});
