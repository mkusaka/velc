//! hooks: resolver crates/velc-resolver/src/name.rs
use super::*;
use crate::pbt::*;
use core::slice;

check!(name_length, 5000, |d| {
    let n = d.size(0, 255);
    let mut text = [0; 256];
    text[..n].fill(d.size(1, 127) as u8);
    ensure!(characters(&text) == n);
});

// Any bytes, a start at the end too, and labels and pointers more often than chance has them.
check!(expanded_name, 60000, |d| {
    let n = d.size(0, 60);
    d.fill(0);
    let p = d.place(0, n, 1);
    let plain = d.raw() % 4 != 3;
    let mut i = 0;
    while plain && i < n {
        let step = d.size(0, 5);
        if d.raw() % 6 == 5 && i + 1 < n {
            p.add(i).write(0xc0);
            p.add(i + 1).write(d.size(0, n) as u8);
            i += 2;
        } else {
            p.add(i).write(step as u8);
            for k in i + 1..(i + 1 + step).min(n) {
                p.add(k).write(b'a' + (k % 26) as u8);
            }
            i += 1 + step;
        }
    }
    let packet = slice::from_raw_parts(p, n);
    let at = d.size(0, n);
    let to = d.place(1, 256, 1);
    d.remember();
    let r = expand(packet, at, &mut *to.cast::<Canon>());
    ensure!(d.kept(to, 256) && (at < n || !r));
    // The name again, as dn_expand of musl 1.2.6 reads it. Its guard against loops allows one step,
    // a label, a pointer or the end, for two bytes of the packet, so that it also refuses a few names
    // without a loop: c0 01 00 00 is one, whose pointer leads to a label inside the pointer.
    let (mut j, mut out, mut k, mut good) = (at, [0u8; 254], 0, false);
    for _ in 0..n.div_ceil(2) {
        if j >= n {
            break;
        }
        let b = packet[j] as usize;
        if b >= 64 {
            if j + 1 == n {
                break;
            }
            j = (b & 63) << 8 | packet[j + 1] as usize;
        } else if b == 0 {
            good = true;
            break;
        } else {
            if k > 0 {
                out[k] = b'.';
                k += 1;
            }
            if b >= n - j - 1 || b >= 254 - k {
                break;
            }
            out[k..k + b].copy_from_slice(&packet[j + 1..j + 1 + b]);
            k += b;
            j += 1 + b;
        }
    }
    ensure!(r == good && (!r || (0..k).all(|i| *to.add(i) == out[i]) && *to.add(k) == 0));
});
