//! hooks: strftime crates/velc-strftime/src/standalone.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn tzset();
    static tzname: [*const u8; 2];
}

check!(date_members, 10000, |d| {
    d.fill(0);
    let p = d.place(0, size_of::<Tm>(), 8).cast::<Tm>();
    let date = Date(p.cast(), PhantomData);
    ensure!(date.get(Field::Sec) == (*p).sec && date.get(Field::Min) == (*p).min && date.get(Field::Hour) == (*p).hour);
    ensure!(date.get(Field::Mday) == (*p).mday && date.get(Field::Mon) == (*p).mon && date.get(Field::Year) == (*p).yr);
    ensure!(date.get(Field::Wday) == (*p).wday && date.get(Field::Yday) == (*p).yday && date.get(Field::Dst) == (*p).dst);
    ensure!(date.offset() == (*p).off);
    // A foreign pointer is not read.
    (*p).zone = d.arena(0).wrapping_sub(1);
    ensure!(date.zone().slice().len() < 256);
    tzset();
    (*p).zone = tzname[0];
    ensure!(date.zone().place() == tzname[0]);
    too_wide();
    ensure!(errno_now() == 34);
});

check!(date_seconds, 20000, |d| {
    let tm = Tm {
        sec: d.size(0, 60) as i32, min: d.size(0, 59) as i32, hour: d.size(0, 23) as i32, mday: d.size(1, 31) as i32,
        mon: d.size(0, 11) as i32, yr: d.size(0, 6000) as i32 - 3000, wday: 0, yday: 0, dst: 0, off: 0, zone: core::ptr::null(),
    };
    // Days since 1970-03-01 in years that begin in March.
    let y = tm.yr as i64 + 1900 - (tm.mon < 2) as i64;
    let m = (tm.mon as i64 + 10) % 12;
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + tm.mday as i64 - 1 - 719468;
    ensure!(seconds_of(&tm) == 86400 * days + 3600 * tm.hour as i64 + 60 * tm.min as i64 + tm.sec as i64);
});

check!(date_words, 1000, |d| {
    // The program runs in the C locale, which has no other words.
    let here = Locale(core::ptr::null());
    let (day, month) = (d.size(0, 6), d.size(0, 11));
    let full = d.size(0, 1);
    let all: [(&Key, &[u8]); 3] = [
        (&DAYS[day][full], [[&b"Sun"[..], b"Sunday"], [b"Mon", b"Monday"], [b"Tue", b"Tuesday"], [b"Wed", b"Wednesday"],
            [b"Thu", b"Thursday"], [b"Fri", b"Friday"], [b"Sat", b"Saturday"]][day][full]),
        (&MONTHS[month][0], [&b"Jan"[..], b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec"][month]),
        (&HALVES[full][0], [&b"AM"[..], b"PM"][full]),
    ];
    let (key, wanted) = all[d.size(0, 2)];
    ensure!(words(Key(key.0), here).slice() == wanted);
    ensure!(own_format(Key(FORMATS[d.size(0, 3)].0), Locale(core::ptr::null())).is_none());
});
