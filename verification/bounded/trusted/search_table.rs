use super::*;

#[repr(align(16))]
struct AlignedEntries([Entry; 4]);

static mut BASE: *mut Entry = core::ptr::null_mut();
static mut FAIL: bool = false;
static mut SEEN: (usize, usize) = (0, 0);

unsafe extern "C" fn local_calloc(n: usize, width: usize) -> *mut c_void {
    unsafe {
        SEEN = (n, width);
        if FAIL || n > 4 || width != 16 { return null_mut(); }
        let base = BASE;
        for i in 0..n {
            base.add(i).write(Entry { key: null_mut(), data: null_mut() });
        }
        base.cast()
    }
}

#[kani::proof]
#[kani::stub(calloc, local_calloc)]
#[kani::unwind(6)]
fn check_zeroed() {
    let mut byte = 0u8;
    let marker = (&raw mut byte).cast::<c_char>();
    let mut entries = AlignedEntries([Entry { key: marker, data: marker.cast() }; 4]);
    let base = entries.0.as_mut_ptr();
    let fail = kani::any();
    let n = kani::any_where(|n: &usize| *n > 0 && *n <= 4);
    let i = kani::any_where(|i: &usize| *i < entries.0.len());
    unsafe { BASE = base; FAIL = fail; }
    let expected = if fail { null_mut() } else { base };
    let want = if !fail && i < n { null_mut() } else { marker };
    let (r, _) = zeroed(n);
    let seen = unsafe { SEEN };
    let entry = entries.0[i];
    ensures!(zeroed);
}

#[kani::proof]
fn check_field() {
    let mut slot = core::mem::MaybeUninit::<Hdata>::uninit();
    let h = slot.as_mut_ptr();
    let (p, _) = unsafe { field(h) };
    ensures!(field);
}

#[kani::proof]
fn check_kept() {
    let mut slot = Hdata { tab: core::ptr::null_mut(), unused: kani::any() };
    let h = core::ptr::from_mut(&mut slot);
    let (p, _, _) = unsafe { kept(h) };
    ensures!(kept);
}

fn key_string<const N: usize>() {
    let mut bytes: [u8; N] = kani::any();
    for b in &bytes[..N - 1] {
        kani::assume(*b != 0);
    }
    bytes[N - 1] = 0;
    let before = bytes;
    let i = kani::any_where(|i: &usize| *i < N);
    let text = key(bytes.as_mut_ptr().cast(), Tracked::assume_new());
    let n = text.byte_len();
    ensures!(key);
}

#[kani::proof]
#[kani::unwind(6)]
fn check_key() {
    key_string::<1>();
    key_string::<2>();
    key_string::<3>();
    key_string::<4>();
}
