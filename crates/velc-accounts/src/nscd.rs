//! Client of the name service cache daemon, asked after the local files.
//!
//! The protocol is version 2 with 32-bit words in the byte order of the
//! daemon. Nothing the daemon sends is trusted: lengths, terminators and the
//! identity of the answer are checked before a record is returned.
use super::*;

const VERSION: i32 = 2;
const LOGIN_NAME_MAX: usize = 256;

#[repr(C)]
struct Address {
    family: u16,
    path: [u8; 21],
}
#[repr(C)]
struct Vector {
    base: *const c_void,
    len: usize,
}
/// The native `struct msghdr` of a 64-bit target.
#[repr(C)]
struct Message {
    name: *const c_void,
    name_len: u32,
    vectors: *const Vector,
    count: usize,
    control: *const c_void,
    control_len: usize,
    flags: i32,
}
const _: () =
    assert!(core::mem::size_of::<Address>() == 24 && core::mem::size_of::<Message>() == 56);

unsafe extern "C" {
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
    fn connect(fd: i32, address: *const Address, len: u32) -> i32;
    fn sendmsg(fd: i32, message: *const Message, flags: i32) -> isize;
    fn close(fd: i32) -> i32;
    fn fdopen(fd: i32, mode: *const c_char) -> *mut c_void;
    fn fread(out: *mut c_void, size: usize, count: usize, file: *mut c_void) -> usize;
    fn calloc(count: usize, size: usize) -> *mut c_void;
}

verus! {
const EIO: i32 = 5;
const ENOMEM: i32 = 12;

/// A length field as C converts it to `size_t`.
pub fn length(n: i32) -> (r: usize)
    ensures n >= 0 ==> r == n, n < 0 ==> r as int == n as int + usize::MAX as int + 1,
{
    if n >= 0 { n as usize } else { usize::MAX - (-(n as i64 + 1)) as usize }
}

/// The start of each of five adjacent strings and their total size.
pub fn passwd_layout(n: [i32; 5]) -> (r: Result<([u64; 5], u64), i32>)
    ensures
        r.is_ok() ==> {
            let (at, total) = r.unwrap();
            &&& forall|i: int| 0 <= i < 5 ==> #[trigger] n[i] > 0
            &&& at[0] == 0
            &&& at[1] == at[0] + n[0]
            &&& at[2] == at[1] + n[1]
            &&& at[3] == at[2] + n[2]
            &&& at[4] == at[3] + n[3]
            &&& total == at[4] + n[4]
        },
        r.is_err() ==> exists|i: int| 0 <= i < 5 && #[trigger] n[i] <= 0,
{
    let [a, b, c, d, e] = n;
    assert(n[0] == a && n[1] == b && n[2] == c && n[3] == d && n[4] == e);
    if a == 0 || b == 0 || c == 0 || d == 0 || e == 0 {
        return Err(EIO);
    }
    if a < 0 || b < 0 || c < 0 || d < 0 || e < 0 {
        return Err(ENOMEM);
    }
    let one = a as u64;
    let two = one + b as u64;
    let three = two + c as u64;
    let four = three + d as u64;
    Ok(([0, one, two, three, four], four + e as u64))
}

/// Converts one word from the byte order of the daemon.
fn ordered(word: u32, swap: bool) -> (r: u32)
    ensures !swap ==> r == word,
        swap ==> r == (word << 24 | (word & 0xff00) << 8 | (word >> 8) & 0xff00 | word >> 24),
{
    if swap { word << 24 | (word & 0xff00) << 8 | (word >> 8) & 0xff00 | word >> 24 } else { word }
}
}

/// The answer to one request, positioned after its fixed part.
pub(super) struct Reply<const N: usize> {
    file: *mut c_void,
    pub(super) words: [i32; N],
    pub(super) swap: bool,
}
impl<const N: usize> Drop for Reply<N> {
    fn drop(&mut self) {
        // SAFETY: the reply owns its stream.
        unsafe { fclose(self.file) };
    }
}
impl<const N: usize> Reply<N> {
    fn new(file: *mut c_void, swap: bool) -> Self {
        let mut words = [0; N];
        if let Some(version) = words.first_mut() {
            *version = VERSION;
        }
        Self { file, words, swap }
    }
    /// Reads exactly `bytes`. The errno value of a failure is `Err`.
    ///
    /// # Safety
    /// `out` has room for `bytes`.
    pub(super) unsafe fn read(&mut self, out: *mut c_void, bytes: usize) -> Result<(), i32> {
        // SAFETY: as stated above; the stream is live.
        unsafe {
            if fread(out, bytes, 1, self.file) != 0 {
                Ok(())
            } else if ferror(self.file) != 0 {
                Err(errno())
            } else {
                Err(EIO)
            }
        }
    }
    fn failed(&self) -> bool {
        // SAFETY: the stream is live.
        unsafe { ferror(self.file) != 0 }
    }
    /// Closes the stream after a failure. As in musl, the close can replace the
    /// error: a socket with unread data gives ESPIPE.
    fn abandon(self, e: i32) -> i32 {
        set_errno(e);
        drop(self);
        errno()
    }
    pub(super) fn word(&mut self) -> Result<u32, i32> {
        let mut word = 0u32;
        // SAFETY: `word` has four bytes.
        unsafe { self.read((&raw mut word).cast(), 4)? };
        Ok(ordered(word, self.swap))
    }
    pub(super) fn field(&self, at: usize) -> i32 {
        self.words.get(at).copied().unwrap_or(0)
    }
}

/// Sends a request. Without a daemon the answer is "not found" and errno is
/// left as it was; other failures return their errno value.
pub(super) fn query<const N: usize>(kind: i32, key: &CStr) -> Result<Reply<N>, i32> {
    static ADDRESS: Address = Address {
        family: 1,
        path: *b"/var/run/nscd/socket\0",
    };
    let saved = errno();
    let mut swap = false;
    loop {
        // SAFETY: plain values, and a descriptor that is closed once.
        let file = unsafe {
            // SOCK_STREAM | SOCK_CLOEXEC
            let fd = socket(1, 0x80001, 0);
            if fd < 0 {
                let e = errno();
                if e != 97 {
                    return Err(e);
                }
                // No local sockets at all: an empty answer.
                let f = fopen(c"/dev/null".as_ptr(), c"re".as_ptr());
                if f.is_null() {
                    return Err(errno());
                }
                set_errno(saved);
                return Ok(Reply::new(f, swap));
            }
            let f = fdopen(fd, c"r".as_ptr());
            if f.is_null() {
                close(fd);
                return Err(errno());
            }
            // musl compares the length after the conversion, as a signed
            // number. So the second try happens only for some long keys.
            let len = key.count_bytes().min(LOGIN_NAME_MAX) as u32 + 1;
            let len = ordered(len, swap);
            if len as i32 > LOGIN_NAME_MAX as i32 {
                return Ok(Reply::new(f, swap));
            }
            if connect(fd, &raw const ADDRESS, 24) < 0 {
                let e = errno();
                if matches!(e, 2 | 13 | 111) {
                    set_errno(saved);
                    return Ok(Reply::new(f, swap));
                }
                fclose(f);
                return Err(e);
            }
            let header = [
                ordered(VERSION as u32, swap),
                ordered(kind as u32, swap),
                len,
            ];
            let vectors = [
                Vector {
                    base: header.as_ptr().cast(),
                    len: 12,
                },
                Vector {
                    base: key.as_ptr().cast(),
                    len: key.count_bytes() + 1,
                },
            ];
            let message = Message {
                name: ptr::null(),
                name_len: 0,
                vectors: vectors.as_ptr(),
                count: 2,
                control: ptr::null(),
                control_len: 0,
                flags: 0,
            };
            // MSG_NOSIGNAL
            if sendmsg(fd, &raw const message, 0x4000) < 0 {
                let e = errno();
                fclose(f);
                return Err(e);
            }
            f
        };
        let mut reply = Reply::<N>::new(file, swap);
        let mut words = [0u32; N];
        // SAFETY: `words` has this size.
        if let Err(e) = unsafe { reply.read(words.as_mut_ptr().cast(), 4 * N) } {
            // A daemon of the other byte order sees a wrong version and
            // hangs up. Try once more in its order.
            if reply.failed() || swap {
                return Err(reply.abandon(e));
            }
            swap = true;
            continue;
        }
        reply.words = words.map(|n| ordered(n, swap) as i32);
        if reply.field(0) != VERSION {
            return Err(reply.abandon(EIO));
        }
        return Ok(reply);
    }
}

/// Calls `with` with the key of a query, which is a name or a decimal number.
fn keyed<T>(q: &Query<'_>, with: impl FnOnce(&CStr, bool) -> T) -> Option<T> {
    match q {
        // The slice came from a C string.
        // SAFETY: every caller builds `Name` with `CStr::to_bytes`.
        Query::Name(name) => Some(with(unsafe { CStr::from_ptr(name.as_ptr().cast()) }, true)),
        Query::Id(id) => {
            let mut text = [0u8; 11];
            let mut rest = *id;
            let mut start = 10;
            for (i, at) in text.iter_mut().enumerate().take(10).rev() {
                *at = b'0' + (rest % 10) as u8;
                start = i;
                rest /= 10;
                if rest == 0 {
                    break;
                }
            }
            let key = text.get(start..)?;
            // SAFETY: the last byte of `text` is still zero.
            Some(with(unsafe { CStr::from_ptr(key.as_ptr().cast()) }, false))
        }
        Query::Any => None,
    }
}

/// An allocation that is freed unless it is taken.
struct Owned(*mut c_void);
impl Owned {
    fn new(bytes: usize) -> Result<Self, i32> {
        // SAFETY: no requirement.
        let p = unsafe { malloc(bytes) };
        if p.is_null() {
            Err(errno())
        } else {
            Ok(Self(p))
        }
    }
    fn take(mut self) -> *mut c_void {
        core::mem::replace(&mut self.0, ptr::null_mut())
    }
}
impl Drop for Owned {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: owned, or null.
        unsafe { free(self.0) };
    }
}

pub(super) fn passwd(q: &Query<'_>) -> Result<Option<(Pw, usize, usize)>, i32> {
    let Some(reply) = keyed(q, |key, name| query::<9>(i32::from(!name), key)) else {
        return Ok(None);
    };
    let mut reply = reply?;
    let [_, found, name, password, uid, gid, gecos, dir, shell] = reply.words;
    if found == 0 {
        return Ok(None);
    }
    let ([_, password, gecos, dir, shell], total) =
        passwd_layout([name, password, gecos, dir, shell])?;
    let [password, gecos, dir, shell, total] =
        [password, gecos, dir, shell, total].map(|n| n as usize);
    let line = Owned::new(total)?;
    let start = line.0.cast::<u8>();
    // SAFETY: the allocation has `total` bytes, all of them written by a
    // successful read, and every offset is below `total`.
    unsafe {
        reply.read(line.0, total)?;
        for end in [password, gecos, dir, total] {
            if start.add(end - 1).read() != 0 {
                return Err(EIO);
            }
        }
        let name = CStr::from_ptr(start.cast()).to_bytes();
        if !q.matches(name, uid as u32) {
            return Err(EIO);
        }
    }
    let p: Ch = line.take().cast();
    // SAFETY: as above.
    Ok(Some(unsafe {
        (
            Pw {
                name: p,
                password: p.add(password),
                uid: uid as u32,
                gid: gid as u32,
                gecos: p.add(gecos),
                dir: p.add(dir),
                shell: p.add(shell),
            },
            total,
            total,
        )
    }))
}

/// `members` is the member count of the last group in the local file: the
/// reentrant functions require room for at least that many.
pub(super) fn group(
    q: &Query<'_>,
    members: usize,
) -> Result<Option<(Gr, usize, usize, usize)>, i32> {
    let Some(reply) = keyed(q, |key, name| query::<6>(3 - i32::from(name), key)) else {
        return Ok(None);
    };
    let mut reply = reply?;
    let [_, found, name, password, gid, count] = reply.words;
    if found == 0 {
        return Ok(None);
    }
    if name == 0 || password == 0 {
        return Err(EIO);
    }
    if !(0..i32::MAX).contains(&count) {
        return Err(ENOMEM);
    }
    let count = count as usize;
    let names = length(name).checked_add(length(password)).ok_or(ENOMEM)?;
    let mut total = names;
    for _ in 0..count {
        total = total.checked_add(reply.word()? as usize).ok_or(ENOMEM)?;
    }
    let line = Owned::new(total)?;
    let start = line.0.cast::<u8>();
    // SAFETY: the allocation has `total` bytes.
    unsafe { reply.read(line.0, total)? };
    let slots = Owned::new((count + 1) * core::mem::size_of::<Ch>())?;
    let list = slots.0.cast::<Ch>();
    // SAFETY: the read wrote all `total` bytes, `names <= total`, and only
    // the slots 0 to `count` are written.
    unsafe {
        let mut used = 0;
        if count != 0 {
            list.write(start.add(names).cast());
            for at in names..total {
                if start.add(at).read() == 0 {
                    if used == count {
                        return Err(EIO);
                    }
                    used += 1;
                    list.add(used).write(start.add(at + 1).cast());
                }
            }
        }
        if used != count {
            return Err(EIO);
        }
        list.add(used).write(ptr::null_mut());
        if start.add(length(name) - 1).read() != 0 || start.add(names - 1).read() != 0 {
            return Err(EIO);
        }
        if !q.matches(CStr::from_ptr(start.cast()).to_bytes(), gid as u32) {
            return Err(EIO);
        }
    }
    let p: Ch = line.take().cast();
    Ok(Some((
        Gr {
            name: p,
            // SAFETY: inside the allocation.
            password: unsafe { p.add(length(name)) },
            gid: gid as u32,
            members: slots.take().cast(),
        },
        total,
        total,
        members.max(count + 1),
    )))
}

/// The supplementary groups of one user according to the daemon.
pub(super) struct Initial {
    list: Owned,
    count: usize,
}
impl Initial {
    pub(super) fn query(user: &CStr) -> Result<Self, i32> {
        let mut reply = query::<3>(15, user)?;
        if reply.field(1) == 0 {
            return Ok(Self {
                list: Owned(ptr::null_mut()),
                count: 0,
            });
        }
        let count = length(reply.field(2));
        // SAFETY: no requirement.
        let list = Owned(unsafe { calloc(count, 4) });
        let filled = if list.0.is_null() {
            Err(errno())
        } else if count != 0 {
            // SAFETY: the allocation has this size.
            unsafe { reply.read(list.0, 4 * count) }
        } else {
            Ok(())
        };
        if let Err(e) = filled {
            return Err(reply.abandon(e));
        }
        let mut initial = Self { list, count };
        for id in initial.ids() {
            *id = ordered(*id, reply.swap);
        }
        Ok(initial)
    }
    pub(super) fn ids(&mut self) -> &mut [u32] {
        if self.count == 0 {
            return &mut [];
        }
        // SAFETY: `calloc` made room for and initialized `count` words.
        unsafe { slice::from_raw_parts_mut(self.list.0.cast(), self.count) }
    }
}
