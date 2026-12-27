//! hooks: setxid crates/velc-setxid/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(group_list, 300, |d| {
    let n = d.size(1, 40);
    d.fill(0);
    let list = d.place(0, n * 4, 4);
    d.remember();
    let user = d.pick(&[c"no such user", c"root", c"daemon", c""]);
    let gid = d.raw() as u32;
    match ask(user.as_ptr(), gid, list, n as i32, tracked()) {
        Ok(count) => {
            ensure!((0..=n as i32).contains(&count));
            // What is behind the groups stays, and one of them is that of the call.
            ensure!(d.kept(list, count as usize * 4));
            ensure!((0..count as usize).any(|i| list.cast::<u32>().add(i).read() == gid));
        }
        Err(count) => ensure!(d.kept(list, n * 4) && count >= 0),
    }
    let mut local = [7u32; 32];
    let (at, _) = unsafe { whole(&mut local) };
    at.cast::<u32>().add(31).write(9);
    ensure!(local[31] == 9 && local[0] == 7);
});
