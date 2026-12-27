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
            // All of them were written, whatever was there before, and an array gets the same.
            let mut first = [0u32; 40];
            for i in 0..n {
                let at = list.cast::<u32>().add(i);
                if i < count as usize {
                    first[i] = at.read();
                }
                at.write(!first[i]);
            }
            ensure!(ask(user.as_ptr(), gid, list, n as i32, tracked()) == Ok(count));
            ensure!((0..n).all(|i| list.cast::<u32>().add(i).read() == if i < count as usize { first[i] } else { !0 }));
            let mut local = [!gid; 32];
            match ask_array(user.as_ptr(), gid, &mut local) {
                Ok(k) => ensure!(k == count && local[..k as usize] == first[..k as usize] && local[k as usize..].iter().all(|x| *x == !gid)),
                Err(k) => ensure!(k > 32 && count > 32),
            }
        }
        Err(count) => ensure!(d.kept(list, n * 4) && count >= 0),
    }
});
